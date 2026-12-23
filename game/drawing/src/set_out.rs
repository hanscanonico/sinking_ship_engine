//! How a room's panels, tiles and plaster are set out: whole between its walls, on its floor.

use crate::axes::{BOW, STARBOARD};
use glam::{Vec2, Vec3};

/// Metres along a wall one bay of a panelled paint's picture takes.
pub const BAY: f64 = 0.8;

/// Where a paint's picture starts in her, and how far it is stretched along each of her axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetOut {
    pub from: Vec3,
    pub scale: Vec3,
}

impl SetOut {
    /// By the ship's own metres: a paint with no figure to start or end.
    pub const HERS: SetOut = SetOut {
        from: Vec3::ZERO,
        scale: Vec3::ONE,
    };

    fn place(&self, point: Vec3) -> Vec3 {
        (point - self.from) * self.scale
    }

    /// Metres of its picture: a floor's along her and across, a wall's along it and up.
    pub fn uv(&self, normal: Vec3, point: Vec3) -> Vec2 {
        let (along, up) = axes_of(normal);
        let place = self.place(point);
        Vec2::new(place.dot(along), place.dot(up))
    }
}

fn axes_of(normal: Vec3) -> (Vec3, Vec3) {
    // Unity's x was starboard (the sim's z), its z her bow (the sim's x).
    let starboard = normal.z.abs();
    let upright = normal.y.abs();
    let bow = normal.x.abs();
    let mut along = BOW;
    let mut up = Vec3::Y;
    if upright >= starboard && upright >= bow {
        up = STARBOARD;
    } else if bow > starboard {
        along = STARBOARD;
    }
    (along, up)
}

/// The whole bays a wall takes, never none.
pub fn bays(length: f64) -> usize {
    (length / BAY).round().max(1.0) as usize
}

/// The metres of its picture a wall's metre takes, so its bays come out whole.
pub fn stretch(length: f64) -> f32 {
    if length <= 0.0 {
        return 1.0;
    }
    (bays(length) as f64 * BAY / length) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_takes_whole_bays_from_corner_to_corner() {
        for length in [0.3, 0.8, 2.1, 7.7, 11.0625] {
            let laid = SetOut {
                from: Vec3::new(-3.0, 5.5, 0.0),
                scale: Vec3::new(stretch(length), 1.0, 1.0),
            };
            let corner = laid.uv(Vec3::Z, Vec3::new(-3.0 + length as f32, 6.5, 0.0));
            let whole = corner.x as f64 / BAY;
            assert!((whole - whole.round()).abs() < 1e-3, "{length}: {whole}");
            assert!(whole > 0.5, "{length}: a bay at least");
            assert_eq!(corner.y, 1.0, "measured off its floor");
        }
    }
}
