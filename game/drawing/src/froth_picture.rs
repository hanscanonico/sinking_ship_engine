//! A lump of froth thrown off broken water, coming apart as it flies: `splash_picture`'s channels.

use crate::maths::{lerp, smoothstep};
use crate::plumes::billowed;
use crate::splash_picture::wet;
use glam::Vec2;

/// Frames along a side, played once over a lump's life, and pixels along the whole.
pub const FRAMES: u32 = 4;
pub const PICTURE_SIZE: usize = 512;

/// Linear: its normal across and up, how thick it is, and its cover.
pub fn picture() -> Vec<[u8; 4]> {
    let across = FRAMES as usize;
    let tile = PICTURE_SIZE / across;
    let last = (across * across - 1) as f32;
    let high = |x: usize, y: usize| {
        let age = (y / tile * across + x / tile) as f32 / last;
        let within = Vec2::new((x % tile) as f32 + 0.5, (y % tile) as f32 + 0.5);
        stands(within / tile as f32 * 2.0 - 1.0, age)
    };
    let heights: Vec<f32> = (0..PICTURE_SIZE * PICTURE_SIZE)
        .map(|at| high(at % PICTURE_SIZE, at / PICTURE_SIZE))
        .collect();
    let at = |x: usize, y: usize| {
        heights[y.min(PICTURE_SIZE - 1) * PICTURE_SIZE + x.min(PICTURE_SIZE - 1)]
    };
    let mut pixels = Vec::with_capacity(heights.len());
    for y in 0..PICTURE_SIZE {
        for x in 0..PICTURE_SIZE {
            let here = at(x, y);
            let rise = Vec2::new(
                at(x + 1, y) - at(x.saturating_sub(1), y),
                at(x, y + 1) - at(x, y.saturating_sub(1)),
            );
            let lean = Vec2::new(-rise.x, rise.y) * 2.0;
            let lean = lean / (1.0 + lean.length());
            let thick = lerp(0.3, 0.95, smoothstep(0.1, 0.9, here));
            // Soft to its edge: white is many of them, not one cut out.
            pixels.push(wet(lean, thick, smoothstep(0.0, 1.5, here)));
        }
    }
    pixels
}

/// How high it stands at `p` of its tile, -1 to 1: heads on heads, torn round its edge.
fn stands(p: Vec2, age: f32) -> f32 {
    let from = p.length();
    // Its lumps part as it flies, so its edge draws in between them.
    let edge = lerp(0.72, 0.76, age) + lerp(0.5, 1.0, age) * billowed(p * 2.1, 81);
    let round = (1.0 - (from / edge.max(0.05)).powi(2)).max(0.0).sqrt();
    let heads = 1.0 + 0.9 * billowed(p * 4.0, 85) + 0.5 * billowed(p * 11.0, 89);
    let holes = smoothstep(0.02, 0.3, billowed(p * 5.0, 93) - lerp(0.42, -0.1, age));
    round * heads * (1.0 - holes) * ((0.96 - from) / 0.08).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lump_begins_whole_comes_apart_and_never_touches_its_tiles_edge() {
        let pixels = picture();
        let tile = PICTURE_SIZE / FRAMES as usize;
        let covered = |frame: usize| {
            let (left, top) = (frame % 4 * tile, frame / 4 * tile);
            let alpha = |x: usize, y: usize| pixels[(top + y) * PICTURE_SIZE + left + x][3];
            assert!((0..tile).all(|k| alpha(k, 0) == 0 && alpha(0, k) == 0));
            let white = (0..tile * tile).filter(|k| alpha(k % tile, k / tile) > 128);
            white.count() as f32 / (tile * tile) as f32
        };
        let shares = [covered(0), covered(8), covered(15)];
        assert!(shares[0] > 0.15 && shares[0] > shares[2], "{shares:?}");
        assert!(shares[2] > 0.03, "{shares:?}");
    }
}
