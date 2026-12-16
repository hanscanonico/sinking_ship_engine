//! The eye a match is drawn from, its horizon level as her deck tilts; plain data for a `Camera`.

use glam::{Mat3, Quat, Vec3};

/// Metres over its feet: the sim's (ADR 0054).
pub const EYE_HEIGHT: f32 = sim::eye_clearance::EYE_HEIGHT as f32;

/// Metres: the sim's, which its eye check reckons with (ADR 0054).
pub const NEAR: f32 = sim::eye_clearance::NEAR as f32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub position: Vec3,
    /// Unit, square to `up`.
    pub forward: Vec3,
    pub up: Vec3,
    /// Radians.
    pub fov_y: f32,
}

impl Eye {
    pub fn right(&self) -> Vec3 {
        self.forward.cross(self.up)
    }

    /// Turned as the Godot game's camera is, about its own right, up and back, yaw first.
    pub fn kicked(&self, offset: Vec3) -> Eye {
        if offset == Vec3::ZERO {
            return *self;
        }

        let own = Mat3::from_cols(self.right(), self.up, -self.forward);
        let turn = Quat::from_euler(glam::EulerRot::YXZ, offset.y, offset.x, offset.z);
        Eye {
            forward: (own * (turn * -Vec3::Z)).normalize(),
            up: (own * (turn * Vec3::Y)).normalize(),
            ..*self
        }
    }

    /// Shoal's camera's: yaw round +Y, 0 down -Z; a kick's roll is not in them.
    pub fn yaw_pitch(&self) -> (f32, f32) {
        (
            (-self.forward.x).atan2(-self.forward.z),
            self.forward.y.clamp(-1.0, 1.0).asin(),
        )
    }
}

/// So near its axis it would fill the view with its inside: a body not drawn.
pub fn inside_body(eye: Vec3, middle: Vec3, along: Vec3, radius: f32, height: f32) -> bool {
    let offset = eye - middle;
    let up = offset.dot(along);
    let across = offset - (along * up);
    across.length() < radius + NEAR + 0.1 && up.abs() < height
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `yaw` in radians from her bow toward starboard about the world's up; `pitch` over level.
    fn level(position: Vec3, yaw: f32, pitch: f32, fov_y: f32) -> Eye {
        let ahead = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        Eye {
            position,
            forward: ahead * pitch.cos() + Vec3::Y * pitch.sin(),
            up: -ahead * pitch.sin() + Vec3::Y * pitch.cos(),
            fov_y,
        }
    }

    #[test]
    fn an_eye_looks_along_its_yaw_and_up_by_its_pitch() {
        let eye = level(Vec3::ZERO, std::f32::consts::FRAC_PI_2, 0.3, 1.0);
        assert!((eye.forward - Vec3::new(0.0, 0.3f32.sin(), 0.3f32.cos())).length() < 1e-6);
        assert!(eye.forward.dot(eye.up).abs() < 1e-6);
        assert!(
            (eye.right() - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-5,
            "looking to starboard, her stern is to its right"
        );
        let (yaw, pitch) = level(Vec3::ZERO, 0.0, 0.0, 1.0).yaw_pitch();
        assert!(
            (yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-6,
            "Shoal's -Z turned to +X"
        );
        assert!(pitch.abs() < 1e-6);
    }

    #[test]
    fn a_kick_nods_the_eye_and_a_roll_tips_its_up() {
        let eye = level(Vec3::ZERO, 0.0, 0.0, 1.0);
        let nodded = eye.kicked(Vec3::new(-0.1, 0.0, 0.0));
        assert!(nodded.forward.y < 0.0, "nodded down");
        let rolled = eye.kicked(Vec3::new(0.0, 0.0, -0.1));
        assert!(
            rolled.up.dot(eye.right()) > 0.0,
            "a roll right tips its up to its right"
        );
    }
}
