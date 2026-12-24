//! Lights too bright to look at (ADR 0369): glow over glow, each wider and fainter than the last.

use drawing::sprites::{Sprite, SpriteLook};
use glam::Vec3;

/// Times its own width, how bright of its own light, and how much of what is behind it each hides.
const GLOWS: [(f32, f32, f32); 4] = [
    (1.0, 1.0, 0.9),
    (3.2, 0.17, 0.4),
    (8.0, 0.030, 0.25),
    (20.0, 0.0050, 0.20),
];

/// A light `size` metres across, `colour` times white in its middle; a stretched one is a streak.
pub fn glow(at: Vec3, size: f32, colour: Vec3, covers: f32, stretch: Option<Vec3>) -> Sprite {
    // Longer than it is wide, whatever its pace, or it is drawn edge on.
    let stretch = stretch.map(|way| way.normalize_or(Vec3::Y) * way.length().max(size * 1.5));
    Sprite {
        at,
        size,
        rotation: 0.0,
        colour: (colour / covers.max(1e-3)).extend(covers),
        fade: 1.0,
        look: SpriteLook::Glow,
        stretch,
        lying: None,
        frame: None,
        inside: false,
    }
}

pub fn glare(at: Vec3, size: f32, colour: Vec3, out: &mut Vec<Sprite>) {
    let glows = GLOWS.into_iter();
    out.extend(
        glows.map(|(wide, bright, covers)| glow(at, size * wide, colour * bright, covers, None)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glare_is_brightest_in_its_middle_and_hides_least_at_its_widest() {
        let mut out = Vec::new();
        glare(Vec3::ZERO, 2.0, Vec3::splat(10.0), &mut out);
        let light = |of: &Sprite| of.colour.x * of.colour.w;
        assert!((light(&out[0]) - 10.0).abs() < 1e-3);
        for pair in out.windows(2) {
            assert!(pair[1].size > pair[0].size * 2.0);
            assert!(light(&pair[1]) < light(&pair[0]) * 0.3);
            assert!(pair[1].colour.w < pair[0].colour.w);
        }
    }
}
