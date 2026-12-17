//! A clot of thrown water tearing apart as it flies up the picture: a sheet, strands, drops.

use crate::maths::{lerp, smoothstep};
use crate::plumes::billowed;
use glam::Vec2;

/// Frames along a side, played once over a clot's life, and pixels along the whole.
pub const FRAMES: u32 = 4;
pub const PICTURE_SIZE: usize = 768;

const DROPS: i64 = 26;

/// Straight alpha, sRGB: bright where it is bent at its rims, seen through in its middle.
pub fn picture() -> Vec<[u8; 4]> {
    let across = FRAMES as usize;
    let tile = PICTURE_SIZE / across;
    let last = (across * across - 1) as f32;
    let drops: Vec<Drop> = (0..DROPS).map(Drop::of).collect();
    let mut pixels = Vec::with_capacity(PICTURE_SIZE * PICTURE_SIZE);
    for y in 0..PICTURE_SIZE {
        for x in 0..PICTURE_SIZE {
            let age = (y / tile * across + x / tile) as f32 / last;
            let within = Vec2::new((x % tile) as f32 + 0.5, (y % tile) as f32 + 0.5);
            let p = within / tile as f32 * 2.0 - 1.0;
            let mut water = torn(p, age);
            for drop in &drops {
                water = water.max(drop.at(p, age));
            }
            let edge = ((1.0 - p.length()) / 0.08).clamp(0.0, 1.0);
            let shade = (255.0 * lerp(0.72, 1.0, water)).round() as u8;
            pixels.push([shade, shade, shade, (255.0 * water * edge).round() as u8]);
        }
    }
    pixels
}

/// Holes open in the sheet as it ages, till its strands alone hold.
fn torn(p: Vec2, age: f32) -> f32 {
    let p = p / lerp(0.72, 1.0, age);
    let drawn = p * Vec2::new(1.5, 0.62);
    let bent = drawn + 0.22 * Vec2::new(billowed(p * 2.3, 61), billowed(p * 2.3, 63));
    let ridge = 1.0 - (2.4 * billowed(bent * 1.7, 65)).abs().min(1.0);
    let fine = 1.0 - (2.4 * billowed(bent * 4.2, 67)).abs().min(1.0);
    // Wide at its head, drawn to a tail.
    let narrow = lerp(1.9, 1.15, smoothstep(0.7, -0.6, p.y));
    let off = (p * Vec2::new(narrow, 1.0)).length() + 0.75 * billowed(p * 2.6, 69);
    let held = 0.78 * ridge + 0.22 * fine - lerp(0.22, 0.98, age.powf(0.75));
    let thick = held.min((0.82 - off) * 0.9);
    let film = smoothstep(0.0, 0.05, thick);
    let rim = 1.0 - smoothstep(0.03, 0.26, thick);
    film * lerp(0.16, 0.85, rim)
}

struct Drop {
    way: Vec2,
    from: f32,
    size: f32,
    born: f32,
}

impl Drop {
    fn of(index: i64) -> Drop {
        let share = |stream: u32| crate::maths::unit(stream, index) as f32;
        let round = share(71) * std::f32::consts::TAU;
        Drop {
            way: Vec2::new(round.cos(), round.sin()),
            from: lerp(0.15, 0.72, share(72).sqrt()),
            size: lerp(0.018, 0.06, share(73) * share(73)),
            born: 0.7 * share(74),
        }
    }

    fn at(&self, p: Vec2, age: f32) -> f32 {
        if age < self.born {
            return 0.0;
        }
        let off = p.distance(self.way * self.from * lerp(0.8, 1.2, age)) / self.size;
        (1.0 - smoothstep(0.75, 1.0, off)) * lerp(0.6, 1.0, smoothstep(0.2, 0.8, off))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clot_begins_whole_ends_in_drops_and_never_touches_its_tiles_edge() {
        let pixels = picture();
        let tile = PICTURE_SIZE / FRAMES as usize;
        let covered = |frame: usize| {
            let (left, top) = (frame % 4 * tile, frame / 4 * tile);
            let alpha = |x: usize, y: usize| pixels[(top + y) * PICTURE_SIZE + left + x][3];
            assert!((0..tile).all(|k| alpha(k, 0) == 0 && alpha(0, k) == 0));
            let wet = (0..tile * tile).filter(|k| alpha(k % tile, k / tile) > 40);
            wet.count() as f32 / (tile * tile) as f32
        };
        let shares = [covered(0), covered(7), covered(15)];
        assert!(
            shares[0] > 0.12 && shares[2] < 0.5 * shares[0],
            "{shares:?}"
        );
        assert!(shares[1] < shares[0] && shares[2] > 0.005, "{shares:?}");
    }
}
