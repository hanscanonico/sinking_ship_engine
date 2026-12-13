//! The eye a match is drawn from, its horizon level as her deck tilts; plain data for a `Camera`.

use crate::eye_hold;
use crate::seat_place::PiecePlace;
use glam::{Mat3, Quat, Vec3};
use sim::faces::Faces;
use sim::ship_pose::ShipPose;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3 as SimVec3;

/// Metres over its feet: the sim's (ADR 0054).
pub const EYE_HEIGHT: f32 = sim::eye_clearance::EYE_HEIGHT as f32;

/// Horizontal, in degrees.
pub const HORIZONTAL_FOV: f32 = 90.0;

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

/// Unity's `Camera.HorizontalToVerticalFieldOfView`: radians from degrees.
pub fn vertical_fov(horizontal_deg: f32, aspect: f32) -> f32 {
    2.0 * ((horizontal_deg.to_radians() * 0.5).tan() / aspect).atan()
}

impl Eye {
    /// `yaw` in radians from her bow toward starboard about the world's up; `pitch` over level.
    pub fn level(position: Vec3, yaw: f32, pitch: f32, fov_y: f32) -> Eye {
        let level = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        Eye {
            position,
            forward: level * pitch.cos() + Vec3::Y * pitch.sin(),
            up: -level * pitch.sin() + Vec3::Y * pitch.cos(),
            fov_y,
        }
    }

    pub fn right(&self) -> Vec3 {
        self.forward.cross(self.up)
    }

    /// As Unity's camera had them (x right, y up, z ahead): what `arm_pose` points are in.
    pub fn view_axes(&self) -> Mat3 {
        Mat3::from_cols(self.right(), self.up, self.forward)
    }

    pub fn from_view(&self, point: Vec3) -> Vec3 {
        self.position + self.view_axes() * point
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

/// Held off a wall when `here` is given (`eye_hold`); the eye in the world and in piece space.
pub fn look(
    piece: &PiecePlace,
    up: i32,
    feet: SimVec3,
    yaw: f64,
    pitch: f64,
    here: Option<(&Surfaces, &ShipPose)>,
    fov_y: f32,
) -> (Eye, SimVec3) {
    let to_ship = Faces::to_ship(up);
    let ahead = piece.turn * crate::axes::point(to_ship * crate::axes::ahead(yaw));
    let heading = ahead.z.atan2(ahead.x);
    let mut eye = piece.world(crate::axes::point(feet)) + (Vec3::Y * EYE_HEIGHT);
    if let Some((surfaces, pose)) = here {
        let to_frame = Faces::to_frame(up);
        let wanted = to_frame * crate::axes::to_sim(piece.turn.inverse() * (eye - piece.at));
        let held = eye_hold::held(surfaces, pose, to_frame * feet, wanted);
        eye = piece.world(crate::axes::point(to_ship * held));
    }

    let in_piece = crate::axes::to_sim(piece.turn.inverse() * (eye - piece.at));
    (Eye::level(eye, heading, pitch as f32, fov_y), in_piece)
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

    #[test]
    fn an_eye_looks_along_its_yaw_and_up_by_its_pitch() {
        let eye = Eye::level(Vec3::ZERO, std::f32::consts::FRAC_PI_2, 0.3, 1.0);
        assert!((eye.forward - Vec3::new(0.0, 0.3f32.sin(), 0.3f32.cos())).length() < 1e-6);
        assert!(eye.forward.dot(eye.up).abs() < 1e-6);
        assert!(
            (eye.right() - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-5,
            "looking to starboard, her stern is to its right"
        );
        let (yaw, pitch) = Eye::level(Vec3::ZERO, 0.0, 0.0, 1.0).yaw_pitch();
        assert!(
            (yaw + std::f32::consts::FRAC_PI_2).abs() < 1e-6,
            "Shoal's -Z turned to +X"
        );
        assert!(pitch.abs() < 1e-6);
        assert!(
            (Eye::level(Vec3::ZERO, 0.0, 0.0, 1.0).from_view(Vec3::new(1.0, 0.0, 2.0))
                - Vec3::new(2.0, 0.0, 1.0))
            .length()
                < 1e-6
        );
    }

    #[test]
    fn a_kick_nods_the_eye_and_a_roll_tips_its_up() {
        let eye = Eye::level(Vec3::ZERO, 0.0, 0.0, 1.0);
        let nodded = eye.kicked(Vec3::new(-0.1, 0.0, 0.0));
        assert!(nodded.forward.y < 0.0, "nodded down");
        let rolled = eye.kicked(Vec3::new(0.0, 0.0, -0.1));
        assert!(
            rolled.up.dot(eye.right()) > 0.0,
            "a roll right tips its up to its right"
        );
    }

    #[test]
    fn a_seats_eye_stands_over_its_feet_on_its_piece() {
        let piece = PiecePlace {
            at: Vec3::new(0.0, -2.0, 0.0),
            turn: Quat::IDENTITY,
        };
        let (eye, in_piece) = look(&piece, 0, SimVec3::new(3.0, 1.0, 0.0), 0.0, 0.0, None, 1.0);
        assert!((eye.position - Vec3::new(3.0, 0.6, 0.0)).length() < 1e-6);
        assert!((in_piece.y - 2.6).abs() < 1e-6);
        assert!((eye.forward - Vec3::X).length() < 1e-6);
        assert!(inside_body(
            eye.position,
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::Y,
            0.4,
            1.7
        ));
        assert!(!inside_body(
            eye.position,
            Vec3::new(5.0, 0.0, 0.0),
            Vec3::Y,
            0.4,
            1.7
        ));
        assert!((vertical_fov(90.0, 1.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }
}
