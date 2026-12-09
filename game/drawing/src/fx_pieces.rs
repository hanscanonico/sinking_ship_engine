//! The piece of her a sinking's effect is on once her hull has parted (Unity's `FxPieces`;
//! SH33, the Godot game's FxPieces and PieceViews): a point is on the piece standing whose
//! stretch it lies along — of the pieces she is in, aft to fore, the last that begins at or
//! aft of it, so a point between two torn ends goes with the fore one and none is ever on no
//! piece —, a seat's cue on the piece its seat is on; and each is read and drawn as that piece
//! stands (`ShipPose::of_piece`), never as the whole ship's pose, which follows only her first
//! piece. While she is whole, or for a hull that never breaks, the one piece is the whole ship
//! and its pose the pose itself. Presentation only.

use crate::fx_cue::FxCue;
use crate::sinking_fx::whole;
use sim::match_state::MatchState;
use sim::rect2::Rect2;
use sim::ship_pose::ShipPose;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Of the pieces of her standing, aft to fore, the one an x along her lies on.
pub fn along(standing: &[i32], schedule: &SinkSchedule, x: f64) -> i32 {
    for at in (1..standing.len()).rev() {
        if x >= schedule.span_of(standing[at]).x {
            return standing[at];
        }
    }

    standing[0]
}

/// The pose of the piece a ship point lies on: the pose itself while she is whole.
pub fn at(schedule: &SinkSchedule, pose: &Arc<ShipPose>, point: Vec3) -> Arc<ShipPose> {
    if whole(pose) {
        Arc::clone(pose)
    } else {
        pose.of_piece(along(&pose.standing, schedule, point.x))
    }
}

/// The stretch along her (x, from and to) whose points are on the piece standing at a place
/// among those standing, as `along` hands them out: from where it begins — from her far aft
/// for the first — to where the next begins, or her far fore for the last.
pub fn stretch(standing: &[i32], schedule: &SinkSchedule, place: usize) -> Vec2 {
    let from = if place == 0 {
        f64::NEG_INFINITY
    } else {
        schedule.span_of(standing[place]).x
    };
    let to = if place == standing.len() - 1 {
        f64::INFINITY
    } else {
        schedule.span_of(standing[place + 1]).x
    };
    Vec2::new(from, to)
}

/// An area of her plane (x along her) cut to a stretch along her: `None` where none of it lies
/// in the stretch.
pub fn cut(area: Rect2, stretch: Vec2) -> Option<Rect2> {
    let from = area.position.x.max(stretch.x);
    let to = (area.position.x + area.size.x).min(stretch.y);
    (to > from).then(|| Rect2::from_xywh(from, area.position.y, (to - from).max(0.0), area.size.y))
}

/// The whole of her plane, for a pose that has her whole.
pub(crate) fn everywhere() -> Vec2 {
    Vec2::new(f64::NEG_INFINITY, f64::INFINITY)
}

/// The piece a cue plays on under a pose: the one it names (`FxCue::on`); else its seat's, as
/// the snapshot's seats have it; else the one its point lies on. The whole ship while she is
/// whole.
pub fn of(
    cue: &FxCue,
    pose: &ShipPose,
    schedule: &SinkSchedule,
    seats: Option<&[Arc<Snapshot>]>,
) -> i32 {
    if whole(pose) {
        return pose.standing[0];
    }

    if cue.on >= 0 {
        return cue.on;
    }

    if cue.seat() >= 0 {
        if let Some(entry) = seats.and_then(|seats| MatchState::entry_of(seats, cue.seat())) {
            if let Some(SnapValue::Int(piece)) = entry.get("piece") {
                return *piece;
            }
        }
    }

    along(&pose.standing, schedule, cue.position.x)
}
