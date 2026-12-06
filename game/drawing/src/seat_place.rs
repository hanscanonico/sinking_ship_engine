//! Where a seat stands as drawn between two snapshots (Unity's `MatchView.ShowSeats` and
//! `MatchView.Place`, the part of them that is reckoning): its piece of her placed between her
//! two poses, its feet and facing drawn between its two entries — snapped where it changed piece
//! or frame —, and the turn it stands at, up its frame (`Faces`) on its piece. What the figure
//! (`SeatFigures::show`), the capsule and the eye (`eye::look`) are stood by.
//!
//! The sim's axes are the drawing's (`axes`), so a ship-space point is the world's under the
//! piece's place: `piece.turn * feet + piece.at`.

use crate::axes;
use glam::{Quat, Vec3};
use sim::basis::Basis;
use sim::faces::{Faces, Up};
use sim::match_state::MatchState;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, Snapshot};
use sim::vec3::Vec3 as SimVec3;

/// Where a piece of her stands in the world between two poses of it, a share of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PiecePlace {
    pub at: Vec3,
    pub turn: Quat,
}

impl PiecePlace {
    /// The place of a piece between its pose then and now (`ShipPose::of_piece`).
    pub fn between(then: &ShipPose, now: &ShipPose, alpha: f32) -> PiecePlace {
        PiecePlace {
            at: axes::point(then.transform.origin).lerp(axes::point(now.transform.origin), alpha),
            turn: axes::rotation(&then.transform.basis)
                .slerp(axes::rotation(&now.transform.basis), alpha.clamp(0.0, 1.0)),
        }
    }

    /// A point of the piece's space in the world.
    pub fn world(&self, ship: Vec3) -> Vec3 {
        self.at + (self.turn * ship)
    }
}

/// A seat as drawn this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeatPlace {
    /// The piece of her it stands on, and the frame it stands in there (`Faces::Up`).
    pub piece: i32,
    pub up: i32,

    /// Its feet in its piece's space, and its facing (radians from her bow toward starboard,
    /// in its frame's plane), each between its two entries.
    pub feet: SimVec3,
    pub facing: f64,

    /// Whether it changed piece since the entry before, or frame: drawn where it is now.
    pub moved: bool,
    pub turned: bool,
}

impl SeatPlace {
    /// A seat between its entry in a snapshot and the next, a share of the way; `offset`
    /// moves its feet (a correction drawn away, `CorrectionSmoother::offset`).
    pub fn between(
        previous: &Snapshot,
        current: &Snapshot,
        then: &Snapshot,
        now: &Snapshot,
        alpha: f64,
        offset: SimVec3,
    ) -> SeatPlace {
        let piece = field(now, "piece").as_i32();
        let up = MatchState::up_of(current, now);
        let moved = piece != field(then, "piece").as_i32();
        let turned = moved || up != MatchState::up_of(previous, then);
        let feet = if moved {
            field(now, "pos").as_vec3()
        } else {
            field(then, "pos")
                .as_vec3()
                .lerp(field(now, "pos").as_vec3(), alpha)
        } + offset;
        let mut facing = field(now, "facing").as_f64();
        if !turned {
            let from = field(then, "facing").as_f64();
            facing = from + (SimMath::angle_difference(from, facing) * alpha);
        }

        SeatPlace {
            piece,
            up,
            feet,
            facing,
            moved,
            turned,
        }
    }

    /// The turn it stands at in its piece's space: its frame's up its own, its +X the way it
    /// faces.
    pub fn stands(&self) -> Quat {
        stands(self.up, self.facing)
    }

    /// Its feet in its frame (`Faces::to_frame`): what `BrawlRules::height_at` reads.
    pub fn in_frame(&self) -> SimVec3 {
        Faces::to_frame(self.up) * self.feet
    }
}

/// The turn a body facing so (radians from her bow toward starboard) stands at in a frame of
/// her (`Faces::Up`), in her space.
pub fn stands(up: i32, facing: f64) -> Quat {
    axes::rotation(&(Faces::to_ship(up) * Basis::from_axis_angle(SimVec3::UP, -facing)))
}

/// How deep the sea stands over a swimmer's feet, as a figure rides it: the water's face over
/// them on her decks' frame, else the rules' swim depth, held between 0.6 m and a body's height.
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

    #[test]
    fn a_body_facing_starboard_stands_turned_a_quarter() {
        let turn = stands(Up::Deck as i32, std::f64::consts::FRAC_PI_2);
        let ahead = turn * Vec3::X;
        assert!((ahead - Vec3::Z).length() < 1e-5, "{ahead}");
        assert!(((turn * Vec3::Y) - Vec3::Y).length() < 1e-5);
    }
}
