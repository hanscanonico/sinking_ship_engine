//! A skirt hung from her hips as cloth hangs, its bones from tools/figures/dress.py.

use glam::{Quat, Vec3};

/// skirt_00 at her front, round her to skirt_07.
pub const PREFIX: &str = "skirt_";

/// The bone at each one's hem, where its rest is read from.
pub const HEM: &str = "_hem";

/// Metres past a leg: its half-width and the cloth's ease.
pub const CLEAR: f32 = 0.07;

/// Metres the hem's middle goes from under her hips after her legs.
pub(crate) const MOVE: f32 = 0.35;

/// Metres further out than at rest a leg can push its hem: a narrow skirt is no bell.
pub const SPREAD: f32 = 0.25;

/// In the sea, the cloth lifted off her legs.
pub(crate) const WIDER: f32 = 1.3;

/// At rest under her posed legs, world space.
pub struct Posed<'a> {
    /// The first skirt bone: the middle of her hips the skirt turns about.
    pub origin: Vec3,
    pub hems: &'a [Vec3],
    /// The left's thigh, calf and foot, then the right's.
    pub legs: [Vec3; 6],
    /// The first bone's world scale up it.
    pub scale: f32,
}

/// World-space turns to put before each bone's world rotation: down her legs afloat.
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

/// Unity's Quaternion.FromToRotation, none for a zero.
fn turn(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => Quat::from_rotation_arc(from, to),
        _ => Quat::IDENTITY,
    }
}

/// Where the leg crosses the hem's height, else its lowest point: an offset across from the hips.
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
