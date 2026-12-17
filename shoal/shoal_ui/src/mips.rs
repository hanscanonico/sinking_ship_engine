//! A picture's smaller copies, so one drawn far under its size neither sparkles nor loses lines.

use crate::geom::{linear_to_srgb, srgb_to_linear};

/// Straight-alpha RGBA, each half the last down to 1×1, averaged premultiplied and in light.
pub fn smaller(width: u32, height: u32, rgba: &[u8], srgb: bool) -> Vec<([u32; 2], Vec<u8>)> {
    let mut made: Vec<([u32; 2], Vec<u8>)> = Vec::new();
    let mut size = [width, height];
    while size != [1, 1] {
        let half = [(size[0] / 2).max(1), (size[1] / 2).max(1)];
        let from = made.last().map_or(rgba, |(_, last)| last.as_slice());
        made.push((half, halved(size, half, from, srgb)));
        size = half;
    }
    made
}

fn halved(size: [u32; 2], half: [u32; 2], rgba: &[u8], srgb: bool) -> Vec<u8> {
    let lit = |c: u8| {
        if srgb {
            srgb_to_linear(c)
        } else {
            c as f32 / 255.0
        }
    };
    let unlit = |v: f32| {
        if srgb {
            linear_to_srgb(v)
        } else {
            (v.clamp(0.0, 1.0) * 255.0).round() as u8
        }
    };
    let mut out = Vec::with_capacity((half[0] * half[1] * 4) as usize);
    for y in 0..half[1] {
        for x in 0..half[0] {
            let mut sum = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = [(x * 2 + dx).min(size[0] - 1), (y * 2 + dy).min(size[1] - 1)];
                let i = ((at[1] * size[0] + at[0]) * 4) as usize;
                let a = rgba[i + 3] as f32 / 255.0;
                for c in 0..3 {
                    sum[c] += lit(rgba[i + c]) * a;
                }
                sum[3] += a;
            }
            let over = sum[3].max(1e-6);
            out.extend([0, 1, 2].map(|c| unlit(sum[c] / over)));
            out.push((sum[3] * 0.25 * 255.0).round() as u8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_half_the_last_down_to_one() {
        let made = smaller(8, 2, &[255; 8 * 2 * 4], true);
        let sizes: Vec<_> = made.iter().map(|(size, _)| *size).collect();
        assert_eq!(sizes, [[4, 1], [2, 1], [1, 1]]);
        for (size, rgba) in &made {
            assert_eq!(rgba.len(), (size[0] * size[1] * 4) as usize);
            assert!(rgba.iter().all(|&v| v == 255));
        }
        assert!(smaller(1, 1, &[0; 4], true).is_empty());
    }

    #[test]
    fn what_is_seen_through_lends_no_colour() {
        // A red texel beside three clear black ones: a quarter there, and still red.
        let mut rgba = [0u8; 16];
        rgba[..4].copy_from_slice(&[200, 0, 0, 255]);
        let (_, one) = &smaller(2, 2, &rgba, true)[0];
        assert_eq!(one[..], [200, 0, 0, 64]);
    }
}
