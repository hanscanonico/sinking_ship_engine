//! The eye a match is drawn from (Unity's `MatchView.Look` and the eye's share of
//! `MatchView.ShowSeats`): a seat's, over its feet on its piece of her, along its look's yaw in
//! the plane of its frame's floors and its pitch above the horizon — the eye standing over the
//! feet along the world's up, the horizon level while her deck tilts round it, held this side of
//! a wall its lean on a listing ship would stand it in (`eye_hold`) —, kicked by a hit
//! (`view_kick`); or a detached view's (`view_cameras`). Plain data: where it is in the world,
//! the way it looks, its up and its field of view, which the client makes a `Camera` of.

use crate::eye_hold;
use crate::seat_place::PiecePlace;
use glam::{Mat3, Quat, Vec3};
use sim::faces::Faces;
use sim::ship_pose::ShipPose;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3 as SimVec3;

/// How high over its feet a seat's eye stands, in metres: the sim's (ADR 0051).
pub const EYE_HEIGHT: f32 = sim::eye_clearance::EYE_HEIGHT as f32;

/// The field of view a station's picture is taken through, horizontally, in degrees.
pub const HORIZONTAL_FOV: f32 = 90.0;

/// The eye's near plane, in metres: the sim's, which its eye check reckons with (ADR 0051).
pub const NEAR: f32 = sim::eye_clearance::NEAR as f32;

/// An eye in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub position: Vec3,
    /// The way it looks, and its up: unit, square to each other.
    pub forward: Vec3,
    pub up: Vec3,
    /// Its vertical field of view, in radians.
    pub fov_y: f32,
}

/// Unity's `Camera.HorizontalToVerticalFieldOfView`: radians from degrees across a window of so
/// wide over high.
pub fn vertical_fov(horizontal_deg: f32, aspect: f32) -> f32 {
    2.0 * ((horizontal_deg.to_radians() * 0.5).tan() / aspect).atan()
}

impl Eye {
    /// An eye at a place looking along a yaw (radians from her bow toward starboard, about the
    /// world's up) and a pitch above the horizon.
    pub fn level(position: Vec3, yaw: f32, pitch: f32, fov_y: f32) -> Eye {
        let level = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        Eye {
            position,
            forward: level * pitch.cos() + Vec3::Y * pitch.sin(),
            up: -level * pitch.sin() + Vec3::Y * pitch.cos(),
            fov_y,
        }
    }

    /// Its right, in the world.
    pub fn right(&self) -> Vec3 {
        self.forward.cross(self.up)
    }

    /// The eye's own axes in the world, as Unity's camera had them (x right, y up, z ahead):
    /// columns its right, its up and its forward. What `first_person_arms` rides on and what a
    /// point of `arm_pose` is in.
    pub fn view_axes(&self) -> Mat3 {
        Mat3::from_cols(self.right(), self.up, self.forward)
    }

    /// A point of the eye's own axes (x right, y up, z ahead) in the world.
    pub fn from_view(&self, point: Vec3) -> Vec3 {
        self.position + self.view_axes() * point
    }

    /// The eye turned by a kick (`ViewKick::offset`: pitch, yaw and roll in radians, turned as
    /// the Godot game's camera is, about its own right, up and back, yaw first).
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

    /// Shoal's camera's yaw (radians round +Y, 0 looking down -Z) and pitch (radians above
    /// the horizon) for the way it looks; its roll, from a kick, is not in them.
    pub fn yaw_pitch(&self) -> (f32, f32) {
        (
            (-self.forward.x).atan2(-self.forward.z),
            self.forward.y.clamp(-1.0, 1.0).asin(),
        )
    }
}

/// Where a seat's eye stands: over its feet (in the space of its piece of her, placed in the
/// world) in a frame of hers (`Faces::Up`), along a yaw in that frame's floors' plane and a
/// pitch above the horizon. Held off a wall where its piece's surfaces in that frame and its
/// pose are given (`eye_hold`). The eye in the world, and in its piece's space.
#[allow(clippy::too_many_arguments)]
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
        // In the frame the seat stands in: its feet, and the eye it would have.
        let to_frame = Faces::to_frame(up);
        let wanted = to_frame * crate::axes::to_sim(piece.turn.inverse() * (eye - piece.at));
        let held = eye_hold::held(surfaces, pose, to_frame * feet, wanted);
        eye = piece.world(crate::axes::point(to_ship * held));
    }

    let in_piece = crate::axes::to_sim(piece.turn.inverse() * (eye - piece.at));
    (Eye::level(eye, heading, pitch as f32, fov_y), in_piece)
}

/// Whether an eye stands inside a body standing at a place along an up — so near its axis and
/// within its height — that it would fill the view with its inside: a body not drawn.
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
