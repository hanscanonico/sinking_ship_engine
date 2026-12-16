//! A ship-space point is the world's at `piece.turn * feet + piece.at`.

use crate::axes;
use glam::Quat;
use sim::basis::Basis;
use sim::faces::{Faces, Up};
use sim::ship_pose::ShipPose;
use sim::vec3::Vec3 as SimVec3;

/// `facing` in radians from her bow toward starboard; `up` a `Faces::Up`.
pub fn stands(up: i32, facing: f64) -> Quat {
    axes::rotation(&(Faces::to_ship(up) * Basis::from_axis_angle(SimVec3::UP, -facing)))
}

/// The water's face over her deck frame, else the swim depth; held in 0.6 m..body height.
pub fn sea_over(pose: &ShipPose, up: i32, feet: SimVec3, swim_depth: f64, body_height: f64) -> f32 {
    let sea = if up == Up::Deck as i32 {
        pose.water_height(feet) - feet.y
    } else {
        swim_depth
    };
    (sea as f32).clamp(0.6, body_height as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn a_body_facing_starboard_stands_turned_a_quarter() {
        let turn = stands(Up::Deck as i32, std::f64::consts::FRAC_PI_2);
        let ahead = turn * Vec3::X;
        assert!((ahead - Vec3::Z).length() < 1e-5, "{ahead}");
        assert!(((turn * Vec3::Y) - Vec3::Y).length() < 1e-5);
    }
}
