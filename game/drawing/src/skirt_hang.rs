//! A woman's skirt hung from her hips as cloth hangs, not swung with them as one piece (#229;
//! Unity's `SkirtHang`). Under her hips it is carried by bones of its own round her
//! (tools/figures/dress.py, skirt_00 to skirt_07, each with a bone at its hem), which no clip
//! moves: after each pose every one is swung, about the middle of her hips, so its hem lies down
//! from them — down the world on her feet, down her legs in the sea —, as far down as it hangs at
//! rest, round where her two legs cross that height, and out past the leg further that way. So
//! she can lean and the skirt still hangs, a stride draws it after both legs, and the shin of a
//! leg thrown back stays under its hem. Read off the pose and nothing else; a figure with no such
//! bones has none.
//!
//! Unity's walked a figure's `Transform`s: finding the bones by name (`PREFIX`, `HEM`), putting
//! each back to its rest and turning it. That is the client's skeleton's work; here is the
//! reckoning between, from world positions after the bones are back at rest: `hang` gives each
//! bone the turn (world space) to put before its world rotation.

use glam::{Quat, Vec3};

/// What a skirt's bones are named, by their place round her: skirt_00 at her front.
pub const PREFIX: &str = "skirt_";

/// The bone at the end of each, at its hem: where its rest is read from.
pub const HEM: &str = "_hem";

/// How far past a leg its hem stands: the leg's own half-width and the cloth's ease, in metres.
pub const CLEAR: f32 = 0.07;

/// How far the middle of its hem goes from under her hips after her legs, in metres.
pub(crate) const MOVE: f32 = 0.35;

/// How much further out than at rest a leg can push its hem, in metres: a narrow skirt is no bell.
pub const SPREAD: f32 = 0.25;

/// How much wider its hem stands in the sea than on her feet, the cloth lifted off her legs.
pub(crate) const WIDER: f32 = 1.3;

/// A skirt's pose as its bones stand at rest under her posed legs, world space.
pub struct Posed<'a> {
    /// Where the first skirt bone stands: the middle of her hips the skirt turns about.
    pub origin: Vec3,
    /// Where each bone's hem stands.
    pub hems: &'a [Vec3],
    /// Her legs, the left's thigh, calf and foot, then the right's.
    pub legs: [Vec3; 6],
    /// The first bone's world scale up it.
    pub scale: f32,
}

/// Each bone's turn, world space, that hangs its hem as cloth hangs: down the world on her feet,
/// down her legs afloat.
pub fn hang(posed: &Posed, afloat: bool) -> Vec<Quat> {
    let legs = &posed.legs;
    let hips = (legs[0] + legs[3]) * 0.5;
    let mut down = Vec3::NEG_Y;
    if afloat {
        let feet = ((legs[2] + legs[5]) * 0.5) - hips;
        if feet.length_squared() > 1e-6 {
            down = feet.normalize();
        }
    }

    // Its own axis as the hips hold it, and the turn that stands that axis down.
    let origin = posed.origin;
    let from: Vec<Vec3> = posed.hems.iter().map(|&hem| hem - origin).collect();
    let mut axis: Vec3 = from.iter().copied().sum();
    axis = if axis.length_squared() > 1e-8 {
        axis.normalize()
    } else {
        down
    };
    let level = Quat::from_rotation_arc(axis, down);
    let count = from.len().max(1) as f32;
    let length: f32 = from.iter().map(|f| f.dot(axis)).sum();
    let scale = posed.scale;
    let length = (length / count).max(0.3 * scale);
    let left = at_hem(legs, 0, origin, down, length);
    let right = at_hem(legs, 3, origin, down, length);
    let middle = ((left + right) * 0.5).clamp_length_max(MOVE * scale);
    from.iter()
        .map(|&from| {
            let round = level * (from - (axis * from.dot(axis)));
            let outward = round.normalize_or_zero();
            let radius = round.length() * if afloat { WIDER } else { 1.0 };
            let mut reach = radius;
            for leg in [left, right] {
                let past = (leg - middle).dot(outward) + (CLEAR * scale);
                reach = reach.max(past.min(radius + (SPREAD * scale)));
            }

            let flat = (down * length) + middle + (outward * reach);
            turn(from, flat)
        })
        .collect()
}

/// Unity's Quaternion.FromToRotation: the least turn from one way to another, none for a zero.
fn turn(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    }
}

/// Where a leg (its thigh, calf and foot from first) crosses the height of the hem down from the
/// hips, else its point furthest down, as an offset across from the hips.
fn at_hem(legs: &[Vec3; 6], first: usize, origin: Vec3, down: Vec3, length: f32) -> Vec3 {
    let mut found = None;
    let mut lowest = legs[first];
    let mut deepest = f32::MIN;
    for joint in first..first + 3 {
        let point = legs[joint];
        let along = (point - origin).dot(down);
        if along > deepest {
            deepest = along;
            lowest = point;
        }

        if joint == first {
            continue;
        }

        let before = legs[joint - 1];
        let was = (before - origin).dot(down);
        if (was - length) * (along - length) <= 0.0 && (along - was).abs() > 1e-6 {
            found = Some(before.lerp(point, (length - was) / (along - was)));
        }
    }

    let offset = found.unwrap_or(lowest) - origin;
    offset - (down * offset.dot(down))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A skirt standing straight down from still hips, her legs straight under them, hangs as it
    /// stands: no bone turned.
    #[test]
    fn a_skirt_at_rest_under_still_legs_is_not_turned() {
        let hems: Vec<Vec3> = (0..8)
            .map(|at| {
                let angle = at as f32 * std::f32::consts::TAU / 8.0;
                Vec3::new(angle.cos() * 0.3, -0.5, angle.sin() * 0.3)
            })
            .collect();
        let legs = [
            Vec3::new(0.0, 0.0, -0.1),
            Vec3::new(0.0, -0.45, -0.1),
            Vec3::new(0.0, -0.9, -0.1),
            Vec3::new(0.0, 0.0, 0.1),
            Vec3::new(0.0, -0.45, 0.1),
            Vec3::new(0.0, -0.9, 0.1),
        ];
        let turns = hang(
            &Posed {
                origin: Vec3::ZERO,
                hems: &hems,
                legs,
                scale: 1.0,
            },
            false,
        );
        assert_eq!(turns.len(), 8);
        for turn in turns {
            assert!(turn.angle_between(Quat::IDENTITY) < 1e-3, "{turn:?}");
        }
    }
}
