//! A clot of thrown water tearing apart as it flies up the picture: a sheet, strands, drops.

use crate::billows::billowed;
use crate::maths::{lerp, smoothstep};
use glam::Vec2;

/// Frames along a side, played once over a clot's life, and pixels along the whole.
pub const FRAMES: u32 = 4;
pub const PICTURE_SIZE: usize = 768;

const DROPS: i64 = 60;

/// Linear: its normal across and up, how thick it is, and its cover.
pub fn picture() -> Vec<[u8; 4]> {
    let drops: Vec<Drop> = (0..DROPS).map(Drop::of).collect();
    let deep = |p: Vec2, age: f32| {
        let edge = ((1.0 - p.length()) / 0.08).clamp(0.0, 1.0);
        let thick = drops
            .iter()
            .fold(torn(p, age), |most, drop| most.max(drop.at(p, age)));
        thick * edge
    };
    framed(PICTURE_SIZE, FRAMES as usize, 3.0, deep, |lean, here| {
        wet(lean, here, smoothstep(0.0, 0.2, here))
    })
}

/// Frames in order of age: `deep` at -1 to 1 of a tile, and a `pixel` of its lean and depth.
pub(crate) fn framed(
    size: usize,
    across: usize,
    steep: f32,
    deep: impl Fn(Vec2, f32) -> f32,
    pixel: impl Fn(Vec2, f32) -> [u8; 4],
) -> Vec<[u8; 4]> {
    let tile = size / across;
    let last = (across * across - 1) as f32;
    let depths: Vec<f32> = (0..size * size)
        .map(|at| {
            let (x, y) = (at % size, at / size);
            let age = (y / tile * across + x / tile) as f32 / last;
            let within = Vec2::new((x % tile) as f32 + 0.5, (y % tile) as f32 + 0.5);
            deep(within / tile as f32 * 2.0 - 1.0, age)
        })
        .collect();
    let at = |x: usize, y: usize| depths[y.min(size - 1) * size + x.min(size - 1)];
    let places = (0..size).flat_map(|y| (0..size).map(move |x| (x, y)));
    places
        .map(|(x, y)| pixel(leaning(&at, (x, y), steep), at(x, y)))
        .collect()
}

/// One drop, as `picture`.
pub const DROP_SIZE: usize = 64;
pub fn drop() -> Vec<[u8; 4]> {
    let half = DROP_SIZE as f32 * 0.5;
    let pixel = |at: usize| {
        let (x, y) = ((at % DROP_SIZE) as f32, (at / DROP_SIZE) as f32);
        let p = Vec2::new(x + 0.5 - half, half - y - 0.5) / (half - 2.0);
        let far = p.length();
        let thick = (1.0 - far * far).max(0.0).sqrt();
        wet(p, 0.25 * thick, ((1.0 - far) * half * 0.5).clamp(0.0, 1.0))
    };
    (0..DROP_SIZE * DROP_SIZE).map(pixel).collect()
}

/// Which way a picture's height falls at a pixel, `steep` times over; under 1 long.
pub(crate) fn leaning(
    at: &dyn Fn(usize, usize) -> f32,
    (x, y): (usize, usize),
    steep: f32,
) -> Vec2 {
    let rise = Vec2::new(
        at(x + 1, y) - at(x.saturating_sub(1), y),
        at(x, y + 1) - at(x, y.saturating_sub(1)),
    );
    let lean = Vec2::new(-rise.x, rise.y) * steep;
    lean / (1.0 + lean.length())
}

pub(crate) fn wet(lean: Vec2, thick: f32, cover: f32) -> [u8; 4] {
    [lean.x * 0.5 + 0.5, lean.y * 0.5 + 0.5, thick, cover]
        .map(|of| (255.0 * of.clamp(0.0, 1.0)).round() as u8)
}

/// Holes open in the sheet as it ages, till its strands alone hold.
fn torn(p: Vec2, age: f32) -> f32 {
    let p = p / lerp(0.72, 1.0, age);
    // Fingers along its flight: bent much aside, they curl as a scribble.
    let drawn = p * Vec2::new(2.3, 0.5);
    let bent = drawn + 0.09 * Vec2::new(billowed(p * 2.3, 61), billowed(p * 2.3, 63));
    let ridge = 1.0 - (2.4 * billowed(bent * 1.7, 65)).abs().min(1.0);
    let fine = 1.0 - (2.4 * billowed(bent * 4.2, 67)).abs().min(1.0);
    // Wide at its head, drawn to a tail.
    let narrow = lerp(1.9, 1.15, smoothstep(0.7, -0.6, p.y));
    let off = (p * Vec2::new(narrow, 1.0)).length() + 0.75 * billowed(p * 2.6, 69);
    let held = 0.78 * ridge + 0.22 * fine - lerp(0.18, 1.0, age.powf(0.6));
    // A strand draws itself into beads: cut all along it, and the lengths left shrink.
    let beaded =
        smoothstep(0.25, 0.75, age) * (1.7 * billowed(p * 14.0, 71) - lerp(0.15, 0.62, age));
    let thick = (held + beaded).min((0.82 - off) * 0.9);
    smoothstep(0.0, 0.34, thick) * lerp(1.0, 0.55, age)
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
            size: lerp(0.01, 0.028, share(73) * share(73)),
            born: 0.7 * share(74),
        }
    }

    fn at(&self, p: Vec2, age: f32) -> f32 {
        if age < self.born {
            return 0.0;
        }
        let off = p.distance(self.way * self.from * lerp(0.8, 1.2, age)) / self.size;
        // Thin beside the sheet: a bead is clear.
        0.3 * (1.0 - off * off).max(0.0).sqrt()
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
