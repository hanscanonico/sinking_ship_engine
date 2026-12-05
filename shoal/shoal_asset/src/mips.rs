//! Mip chains for baked textures, made offline so loading never filters.

/// How a texture's channels are averaged down the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MipKind {
    /// RGB averaged in linear light, alpha as is (base colour).
    Srgb,
    /// Plain averages (ORM and other data).
    Linear,
    /// Tangent-space normals: vectors averaged then renormalised.
    Normal,
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

use crate::Image;

/// Box-filtered chain from `base` down to 1x1 (level 0 is `base` itself).
pub fn mip_chain(base: Image, kind: MipKind) -> Vec<Image> {
    let lut: Vec<f32> = (0..=255u8).map(srgb_to_linear).collect();
    // Linear value halfway between sRGB codes i and i+1: encoding is a search, exact to the code.
    let mid: Vec<f32> = (0..255).map(|i| 0.5 * (lut[i] + lut[i + 1])).collect();
    let to_srgb = |v: f32| mid.partition_point(|&m| m < v) as u8;
    let mut out = vec![base];
    loop {
        let prev = out.last().unwrap();
        let (w, h) = (prev.width, prev.height);
        if w == 1 && h == 1 {
            break;
        }
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        let px = |x: u32, y: u32| -> &[u8] {
            let i = ((y.min(h - 1) * w + x.min(w - 1)) * 4) as usize;
            &prev.rgba[i..i + 4]
        };
        for y in 0..nh {
            for x in 0..nw {
                let s = [
                    px(2 * x, 2 * y),
                    px(2 * x + 1, 2 * y),
                    px(2 * x, 2 * y + 1),
                    px(2 * x + 1, 2 * y + 1),
                ];
                let o = &mut next[((y * nw + x) * 4) as usize..][..4];
                match kind {
                    MipKind::Srgb => {
                        for c in 0..3 {
                            let v = s.iter().map(|p| lut[p[c] as usize]).sum::<f32>() * 0.25;
                            o[c] = to_srgb(v);
                        }
                        o[3] = avg_u8(s.map(|p| p[3]));
                    }
                    MipKind::Linear => {
                        for c in 0..4 {
                            o[c] = avg_u8(s.map(|p| p[c]));
                        }
                    }
                    MipKind::Normal => {
                        let mut n = [0.0f32; 3];
                        for p in s {
                            for c in 0..3 {
                                n[c] += p[c] as f32 / 127.5 - 1.0;
                            }
                        }
                        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        let n = if len > 1e-6 {
                            n.map(|v| v / len)
                        } else {
                            [0.0, 0.0, 1.0]
                        };
                        for c in 0..3 {
                            o[c] = ((n[c] + 1.0) * 127.5 + 0.5).clamp(0.0, 255.0) as u8;
                        }
                        o[3] = avg_u8(s.map(|p| p[3]));
                    }
                }
            }
        }
        out.push(Image {
            width: nw,
            height: nh,
            rgba: next,
        });
    }
    out
}

fn avg_u8(v: [u8; 4]) -> u8 {
    ((v.iter().map(|&x| x as u32).sum::<u32>() + 2) / 4) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_reaches_one_pixel_and_keeps_flat_colours() {
        for kind in [MipKind::Srgb, MipKind::Linear] {
            let m = mip_chain(
                Image {
                    width: 8,
                    height: 2,
                    rgba: [200, 100, 30, 255].repeat(16),
                },
                kind,
            );
            assert_eq!(m.len(), 4);
            assert_eq!((m[3].width, m[3].height), (1, 1));
            assert!(m
                .iter()
                .all(|l| l.rgba.chunks(4).all(|p| p == [200, 100, 30, 255])));
        }
    }

    #[test]
    fn srgb_averages_in_linear_light() {
        // Black and white average to linear 0.5, which is sRGB code 188, not 128.
        let m = mip_chain(
            Image {
                width: 2,
                height: 1,
                rgba: vec![0, 0, 0, 255, 255, 255, 255, 255],
            },
            MipKind::Srgb,
        );
        assert_eq!(m[1].rgba, vec![188, 188, 188, 255]);
    }

    #[test]
    fn normals_stay_unit_length() {
        let m = mip_chain(
            Image {
                width: 2,
                height: 1,
                rgba: vec![255, 128, 128, 255, 128, 128, 255, 255],
            },
            MipKind::Normal,
        );
        // +X and +Z average to the unit diagonal, not to a vector of length 0.7.
        let n: Vec<f32> = m[1].rgba[..3]
            .iter()
            .map(|&c| c as f32 / 127.5 - 1.0)
            .collect();
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((len - 1.0).abs() < 0.02, "{n:?}");
        assert!((n[0] - n[2]).abs() < 0.02, "{n:?}");
    }
}
