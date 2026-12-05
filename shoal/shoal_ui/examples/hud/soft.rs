//! A CPU stand-in for `ui.wgsl`, slow and exact enough to look at a layout without a GPU:
//! the same rounded-box coverage, atlas and image sampling, clip, and premultiplied
//! blending in linear light, written out as sRGB.

use std::collections::HashMap;

use shoal_ui::draw::{MODE_GLYPH, MODE_IMAGE};
use shoal_ui::geom::{linear_to_srgb, srgb_to_linear};
use shoal_ui::*;

pub struct SoftImage {
    pub size: [u32; 2],
    /// sRGB, straight alpha.
    pub rgba: Vec<u8>,
}

fn sd_round_box(p: Vec2, h: Vec2, r: f32) -> f32 {
    let q = p.abs() - h + Vec2::splat(r);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0) - r
}

fn coverage(p: Vec2, s: [f32; 4]) -> f32 {
    let mut d = sd_round_box(p, Vec2::new(s[0], s[1]), s[2]);
    if s[3] > 0.0 {
        d = d.max(-(d + s[3]));
    }
    (0.5 - d).clamp(0.0, 1.0)
}

/// Bilinear, clamped, `get(x, y)` a texel.
fn bilinear(w: u32, h: u32, u: f32, v: f32, get: impl Fn(u32, u32) -> [f32; 4]) -> [f32; 4] {
    let x = u * w as f32 - 0.5;
    let y = v * h as f32 - 0.5;
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let c = |xi: f32, yi: f32| {
        get(
            xi.clamp(0.0, w as f32 - 1.0) as u32,
            yi.clamp(0.0, h as f32 - 1.0) as u32,
        )
    };
    let (a, b, cc, d) = (
        c(x0, y0),
        c(x0 + 1.0, y0),
        c(x0, y0 + 1.0),
        c(x0 + 1.0, y0 + 1.0),
    );
    let mut out = [0.0; 4];
    for i in 0..4 {
        let top = a[i] + (b[i] - a[i]) * fx;
        let bottom = cc[i] + (d[i] - cc[i]) * fx;
        out[i] = top + (bottom - top) * fy;
    }
    out
}

/// Draw `list` over `target` (linear, premultiplied RGBA floats, `list.size`).
pub fn render(
    list: &DrawList,
    atlas: (u32, &[u8]),
    images: &HashMap<ImageId, SoftImage>,
    target: &mut [[f32; 4]],
) {
    let (w, h) = (list.size[0] as usize, list.size[1] as usize);
    for cmd in &list.cmds {
        for quad in list.indices[cmd.indices.start as usize..cmd.indices.end as usize].chunks(6) {
            let v = [quad[0], quad[1], quad[2], quad[5]].map(|i| list.vertices[i as usize]);
            let p = v.map(|v| Vec2::from(v.pos));
            let (min, max) = (
                p.iter().fold(Vec2::splat(f32::MAX), |a, b| a.min(*b)),
                p.iter().fold(Vec2::splat(f32::MIN), |a, b| a.max(*b)),
            );
            let clip = v[0].clip;
            let x0 = min.x.max(clip[0]).max(0.0).floor() as usize;
            let y0 = min.y.max(clip[1]).max(0.0).floor() as usize;
            let x1 = (max.x.min(clip[2]).ceil() as usize).min(w);
            let y1 = (max.y.min(clip[3]).ceil() as usize).min(h);
            // p = p0 + s (p1 - p0) + t (p3 - p0): the quads are parallelograms.
            let (e1, e2) = (p[1] - p[0], p[3] - p[0]);
            let det = e1.x * e2.y - e1.y * e2.x;
            if det.abs() < 1e-9 {
                continue;
            }
            let lerp2 = |a: [f32; 2], b: [f32; 2], c: [f32; 2], s: f32, t: f32| {
                let (a, b, c) = (Vec2::from(a), Vec2::from(b), Vec2::from(c));
                a + (b - a) * s + (c - a) * t
            };
            let c = v[0].color;
            let lin = [
                srgb_to_linear(c[0]),
                srgb_to_linear(c[1]),
                srgb_to_linear(c[2]),
                c[3] as f32 / 255.0,
            ];
            let color = [lin[0] * lin[3], lin[1] * lin[3], lin[2] * lin[3], lin[3]];
            for y in y0..y1 {
                for x in x0..x1 {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    if q.x < clip[0] || q.y < clip[1] || q.x >= clip[2] || q.y >= clip[3] {
                        continue;
                    }
                    let d = q - p[0];
                    let s = (d.x * e2.y - d.y * e2.x) / det;
                    let t = (e1.x * d.y - e1.y * d.x) / det;
                    if !(0.0..=1.0).contains(&s) || !(0.0..=1.0).contains(&t) {
                        continue;
                    }
                    let uv = lerp2(v[0].uv, v[1].uv, v[3].uv, s, t);
                    let local = lerp2(v[0].local, v[1].local, v[3].local, s, t);
                    let src: [f32; 4] = match v[0].mode {
                        MODE_GLYPH => {
                            let (size, px) = atlas;
                            let a = bilinear(
                                size,
                                size,
                                uv.x / size as f32,
                                uv.y / size as f32,
                                |x, y| [px[(y * size + x) as usize] as f32 / 255.0; 4],
                            )[0];
                            color.map(|c| c * a)
                        }
                        MODE_IMAGE => {
                            let Some(img) = cmd.image.and_then(|id| images.get(&id)) else {
                                continue;
                            };
                            let [iw, ih] = img.size;
                            let t = bilinear(iw, ih, uv.x, uv.y, |x, y| {
                                let i = ((y * iw + x) * 4) as usize;
                                let a = img.rgba[i + 3] as f32 / 255.0;
                                [
                                    srgb_to_linear(img.rgba[i]) * a,
                                    srgb_to_linear(img.rgba[i + 1]) * a,
                                    srgb_to_linear(img.rgba[i + 2]) * a,
                                    a,
                                ]
                            });
                            let k = coverage(local, v[0].shape);
                            [0, 1, 2, 3].map(|i| t[i] * color[i] * k)
                        }
                        _ => {
                            let k = coverage(local, v[0].shape);
                            color.map(|c| c * k)
                        }
                    };
                    let dst = &mut target[y * w + x];
                    for i in 0..4 {
                        dst[i] = src[i] + dst[i] * (1.0 - src[3]);
                    }
                }
            }
        }
    }
}

/// The target as sRGB RGBA8, opaque.
pub fn to_srgb8(target: &[[f32; 4]]) -> Vec<u8> {
    target
        .iter()
        .flat_map(|c| {
            [
                linear_to_srgb(c[0]),
                linear_to_srgb(c[1]),
                linear_to_srgb(c[2]),
                255,
            ]
        })
        .collect()
}
