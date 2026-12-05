//! Glyph rasterization into the atlas, with the CPU-made variants text effects need:
//! blurred (soft shadows) and dilated (outlines).

use std::collections::HashMap;

use ab_glyph::{Font as _, GlyphId};

use crate::atlas::{Atlas, Slot};
use crate::font::{FontId, Fonts};

/// Horizontal sub-pixel positions a glyph is rasterized at.
pub const SUBPIXEL_STEPS: u8 = 4;

/// What is done to a glyph's coverage after rasterizing it. Radii in 1/4 physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    None,
    /// A Gaussian blur of CSS's blur radius (σ = radius / 2).
    Blur(u16),
    /// Grown by this distance, anti-aliased: an outline drawn under the glyph.
    Dilate(u16),
}

impl Effect {
    /// From a radius in physical pixels.
    pub fn blur(px: f32) -> Effect {
        match (px * 4.0).round() as u16 {
            0 => Effect::None,
            q => Effect::Blur(q),
        }
    }

    pub fn dilate(px: f32) -> Effect {
        match (px * 4.0).round() as u16 {
            0 => Effect::None,
            q => Effect::Dilate(q),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphKey {
    pub font: FontId,
    pub glyph: u16,
    /// Physical pixels per em, in 1/16 px.
    pub size: u32,
    pub subpixel: u8,
    pub effect: Effect,
}

/// A rasterized glyph: its slot in the atlas, and where its top-left corner sits relative to
/// the pen (whole physical pixels; x from the pen's whole pixel, y from the baseline).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CachedGlyph {
    pub slot: Option<Slot>,
    pub offset: (i32, i32),
}

pub struct GlyphCache {
    pub atlas: Atlas<GlyphKey>,
    map: HashMap<GlyphKey, CachedGlyph>,
}

impl GlyphCache {
    pub fn new(size: u32, max_size: u32) -> Self {
        Self {
            atlas: Atlas::new(size, max_size),
            map: HashMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// The glyph in the atlas, rasterized now if it was not; `None` when the atlas is full.
    pub fn get(&mut self, fonts: &Fonts, key: GlyphKey) -> Option<CachedGlyph> {
        if let Some(c) = self.map.get(&key) {
            if let Some(s) = c.slot {
                self.atlas.touch(s.shelf);
            }
            return Some(*c);
        }
        let (w, h, offset, data) = rasterize(fonts, &key);
        let cached = if w == 0 || h == 0 {
            CachedGlyph { slot: None, offset }
        } else {
            let (slot, evicted) = self.atlas.alloc(key, w, h)?;
            for k in evicted {
                self.map.remove(&k);
            }
            self.atlas.write(&slot, &data);
            CachedGlyph {
                slot: Some(slot),
                offset,
            }
        };
        self.map.insert(key, cached);
        Some(cached)
    }
}

/// Rasterize a glyph with its effect: (width, height, offset, coverage).
pub fn rasterize(fonts: &Fonts, key: &GlyphKey) -> (u32, u32, (i32, i32), Vec<u8>) {
    let face = fonts.face(key.font);
    let size = key.size as f32 / 16.0;
    let sub = key.subpixel as f32 / SUBPIXEL_STEPS as f32;
    let glyph =
        GlyphId(key.glyph).with_scale_and_position(face.px_scale(size), ab_glyph::point(sub, 0.0));
    let Some(outlined) = face.font.outline_glyph(glyph) else {
        return (0, 0, (0, 0), Vec::new());
    };
    let b = outlined.px_bounds();
    let (x0, y0) = (b.min.x.floor() as i32, b.min.y.floor() as i32);
    let (w, h) = (
        (b.max.x.ceil() as i32 - x0).max(0) as usize,
        (b.max.y.ceil() as i32 - y0).max(0) as usize,
    );
    let mut cov = vec![0f32; w * h];
    let (dx, dy) = (b.min.x - x0 as f32, b.min.y - y0 as f32);
    outlined.draw(|x, y, c| {
        // ab_glyph draws relative to px_bounds' min; place it in the whole-pixel box.
        let (px, py) = (x as f32 + dx, y as f32 + dy);
        let (px, py) = (px.round() as usize, py.round() as usize);
        if px < w && py < h {
            let v = &mut cov[py * w + px];
            *v = (*v + c).min(1.0);
        }
    });
    let (w, h, pad, cov) = match key.effect {
        Effect::None => (w, h, 0, cov),
        Effect::Blur(q) => {
            let sigma = q as f32 / 4.0 * 0.5;
            let pad = (sigma * 3.0).ceil() as usize + 1;
            let (pw, ph, img) = padded(&cov, w, h, pad);
            (pw, ph, pad, gaussian(&img, pw, ph, sigma))
        }
        Effect::Dilate(q) => {
            let r = q as f32 / 4.0;
            let pad = r.ceil() as usize + 1;
            let (pw, ph, img) = padded(&cov, w, h, pad);
            (pw, ph, pad, dilate(&img, pw, ph, r))
        }
    };
    let data = cov
        .iter()
        .map(|&c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
        .collect();
    (w as u32, h as u32, (x0 - pad as i32, y0 - pad as i32), data)
}

fn padded(src: &[f32], w: usize, h: usize, pad: usize) -> (usize, usize, Vec<f32>) {
    let (pw, ph) = (w + 2 * pad, h + 2 * pad);
    let mut out = vec![0f32; pw * ph];
    for y in 0..h {
        out[(y + pad) * pw + pad..(y + pad) * pw + pad + w]
            .copy_from_slice(&src[y * w..(y + 1) * w]);
    }
    (pw, ph, out)
}

/// Separable Gaussian blur.
pub fn gaussian(src: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    if sigma <= 0.0 {
        return src.to_vec();
    }
    let r = (sigma * 3.0).ceil() as i32;
    let mut k: Vec<f32> = (-r..=r)
        .map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    let pass = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0f32; w * h];
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let mut acc = 0.0;
                for (j, kv) in k.iter().enumerate() {
                    let o = j as i32 - r;
                    let (sx, sy) = if horizontal { (x + o, y) } else { (x, y + o) };
                    if sx >= 0 && sy >= 0 && sx < w as i32 && sy < h as i32 {
                        acc += src[sy as usize * w + sx as usize] * kv;
                    }
                }
                out[y as usize * w + x as usize] = acc;
            }
        }
        out
    };
    let tmp = pass(src, true);
    pass(&tmp, false)
}

/// Grow the shape by `r` pixels: each pixel takes the strongest coverage within `r`, fading
/// over the last pixel so the new edge stays anti-aliased.
pub fn dilate(src: &[f32], w: usize, h: usize, r: f32) -> Vec<f32> {
    let ri = r.ceil() as i32 + 1;
    let mut out = vec![0f32; w * h];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut best = 0f32;
            for oy in -ri..=ri {
                for ox in -ri..=ri {
                    let (sx, sy) = (x + ox, y + oy);
                    if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
                        continue;
                    }
                    let c = src[sy as usize * w + sx as usize];
                    if c <= best {
                        continue;
                    }
                    let d = ((ox * ox + oy * oy) as f32).sqrt();
                    let reach = (r + 1.0 - d).clamp(0.0, 1.0);
                    best = best.max(c * reach);
                }
            }
            out[y as usize * w + x as usize] = best;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_the_ink() {
        let (w, h) = (21, 21);
        let mut img = vec![0f32; w * h];
        img[10 * w + 10] = 1.0;
        let out = gaussian(&img, w, h, 1.5);
        let sum: f32 = out.iter().sum();
        assert!((sum - 1.0).abs() < 1e-3);
        assert!(out[10 * w + 10] < 0.2);
        assert!(out[10 * w + 11] > 0.0);
    }

    #[test]
    fn dilate_grows_a_dot_to_a_disc() {
        let (w, h) = (11, 11);
        let mut img = vec![0f32; w * h];
        img[5 * w + 5] = 1.0;
        let out = dilate(&img, w, h, 2.0);
        assert_eq!(out[5 * w + 5], 1.0);
        assert_eq!(out[5 * w + 7], 1.0);
        assert!(out[5 * w + 8] < 1.0);
        assert_eq!(out[5 * w + 9], 0.0);
        assert_eq!(out[7 * w + 7], 1.0 * (3.0 - 8f32.sqrt()).clamp(0.0, 1.0));
    }
}
