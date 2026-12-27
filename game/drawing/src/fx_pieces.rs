//! The piece of her an effect is on once her hull has parted, drawn as that piece stands.

use crate::fx_cue::FxCue;
use sim::match_state::MatchState;
use sim::rect2::Rect2;
use sim::ship_pose::ShipPose;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A piece's own once she has parted, until then hers.
pub(crate) fn own_pose(pose: &Arc<ShipPose>, piece: i32) -> Arc<ShipPose> {
    if whole(pose) {
        Arc::clone(pose)
    } else {
        pose.of_piece(piece)
    }
}

pub fn along(standing: &[i32], schedule: &SinkSchedule, x: f64) -> i32 {
    for at in (1..standing.len()).rev() {
        if x >= schedule.span_of(standing[at]).x {
            return standing[at];
        }
    }

    standing[0]
}

pub fn at(schedule: &SinkSchedule, pose: &Arc<ShipPose>, point: Vec3) -> Arc<ShipPose> {
    if whole(pose) {
        Arc::clone(pose)
    } else {
        pose.of_piece(along(&pose.standing, schedule, point.x))
    }
}

/// The x span (from, to) `along` hands to the piece at a place; open-ended at either end.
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

pub fn cut(area: Rect2, stretch: Vec2) -> Option<Rect2> {
    let from = area.position.x.max(stretch.x);
    let to = (area.position.x + area.size.x).min(stretch.y);
    (to > from).then(|| Rect2::from_xywh(from, area.position.y, (to - from).max(0.0), area.size.y))
}

pub(crate) fn everywhere() -> Vec2 {
    Vec2::new(f64::NEG_INFINITY, f64::INFINITY)
}

/// The piece it names (`FxCue::on`), else its seat's, else the one its point lies on.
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

/// The Godot game's PieceViews.whole: one that can break stands as its first piece till it parts.
pub fn whole(pose: &ShipPose) -> bool {
    pose.pieces.is_empty() || pose.is_whole()
}
