//! A ship-space point is the world's at `piece.turn * feet + piece.at`.

use crate::axes;
use glam::{Quat, Vec3};
use sim::basis::Basis;
use sim::faces::{Faces, Up};
use sim::match_state::MatchState;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, Snapshot};
use sim::vec3::Vec3 as SimVec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PiecePlace {
    pub at: Vec3,
    pub turn: Quat,
}

impl PiecePlace {
    /// As `ShipPose::of_piece`, between two poses.
    pub fn between(then: &ShipPose, now: &ShipPose, alpha: f32) -> PiecePlace {
        PiecePlace {
            at: axes::point(then.transform.origin).lerp(axes::point(now.transform.origin), alpha),
            turn: axes::rotation(&then.transform.basis)
                .slerp(axes::rotation(&now.transform.basis), alpha.clamp(0.0, 1.0)),
        }
    }

    pub fn world(&self, ship: Vec3) -> Vec3 {
        self.at + (self.turn * ship)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeatPlace {
    /// `up` is its frame there (`Faces::Up`).
    pub piece: i32,
    pub up: i32,

    /// In its piece's space; facing in radians from her bow toward starboard.
    pub feet: SimVec3,
    pub facing: f64,

    /// Changed piece, or frame, since the entry before: snapped, not eased.
    pub moved: bool,
    pub turned: bool,
}

impl SeatPlace {
    /// `offset` is a correction drawn away (`CorrectionSmoother::offset`).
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

    /// Its frame's up its own, its +X the way it faces.
    pub fn stands(&self) -> Quat {
        stands(self.up, self.facing)
    }

    /// What `BrawlRules::height_at` reads.
    pub fn in_frame(&self) -> SimVec3 {
        Faces::to_frame(self.up) * self.feet
    }
}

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

    #[test]
    fn a_body_facing_starboard_stands_turned_a_quarter() {
        let turn = stands(Up::Deck as i32, std::f64::consts::FRAC_PI_2);
        let ahead = turn * Vec3::X;
        assert!((ahead - Vec3::Z).length() < 1e-5, "{ahead}");
        assert!(((turn * Vec3::Y) - Vec3::Y).length() < 1e-5);
    }
}
