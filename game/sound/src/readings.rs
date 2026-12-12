//! What the sound reads off the match each frame, as pure functions of a snapshot, her layout
//! and her poses (nothing here reaches the sim). Points are `sim` vectors in her space or the
//! world's (y up, the sea at 0); [`cue_of`] takes the cue's world point as the client placed it.

use std::sync::Arc;

use drawing::sound_cue::SoundCue;
use sim::bonus_state::BonusState;
use sim::faces::{Faces, Up};
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::vec3::Vec3;

use crate::ambience::Surroundings;
use crate::events::Cue;
use crate::kit::{CueKind, Ground};

/// How high a seat's eyes are over its feet (MatchView.EyeHeight): the sim's (ADR 0054).
pub const EYE_HEIGHT: f64 = sim::eye_clearance::EYE_HEIGHT;

/// A snapshot's records under a key; none where it has none.
fn records<'a>(snapshot: &'a Snapshot, key: &str) -> &'a [Arc<Snapshot>] {
    match snapshot.get(key) {
        Some(SnapValue::Records(records)) => records,
        _ => &[],
    }
}

/// The entry of a seat still in the match: none for no seat (-1), one past the seats, or one out.
fn seat_in(snapshot: &Snapshot, seat: i32) -> Option<&Snapshot> {
    let seats = records(snapshot, "seats");
    if seat < 0 || seat as usize >= seats.len() {
        return None;
    }
    let entry = &seats[seat as usize];
    (!field(entry, "out").as_bool()).then_some(&**entry)
}

/// The piece of her the listening seat stands on (MatchAudio.EyePiece): 0 while she is whole,
/// for a seat that is out, or for no seat's ears.
pub fn eye_piece(snapshot: &Snapshot, seat: i32, pose: &ShipPose) -> i32 {
    let Some(entry) = seat_in(snapshot, seat) else {
        return 0;
    };
    let piece = field(entry, "piece").as_i32();
    if piece >= 0 && (piece as usize) < pose.pieces.len().max(1) {
        piece
    } else {
        0
    }
}

/// Whether the listening seat's feet stand in one of her rooms (MatchAudio.Enclosed): never
/// for a seat that is out, or for no seat's ears.
pub fn enclosed(rooms: &RoomIndex, snapshot: &Snapshot, seat: i32, step_height: f64) -> bool {
    seat_in(snapshot, seat)
        .is_some_and(|entry| rooms.room_at(field(entry, "pos").as_vec3(), step_height) != -1)
}

/// A world point in the space of the piece of her a pose is.
pub fn in_ship(piece_pose: &ShipPose, world: Vec3) -> Vec3 {
    piece_pose.transform.affine_inverse() * world
}

/// Whether ears at a world point are under the water they are in: their cell's, or the sea's.
pub fn ears_under(piece_pose: &ShipPose, eye: Vec3) -> bool {
    piece_pose.water_level(in_ship(piece_pose, eye)) > eye.y
}

/// How the water stands round the ears, read once a tick (MatchAudio.ReadSinking).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sinking {
    /// How far she settled in the last second, m/s.
    pub sink_rate: f64,
    /// How fast the water climbs the listener's own cell, m/s; 0 in none or a dry one.
    pub cell_rise: f64,
    /// How deep the water stands over the listener's cell's floor, m; `-inf` in none.
    pub cell_depth: f64,
}

impl Default for Sinking {
    fn default() -> Self {
        Sinking {
            sink_rate: 0.0,
            cell_rise: 0.0,
            cell_depth: f64::NEG_INFINITY,
        }
    }
}

/// Her pace, and the listener's own cell — the water climbing it and how deep it stands —
/// from her whole pose now and a second ago, the piece of her the ears are on and where they
/// are in that piece's space: once she has parted, the cell of that piece, in its own cells.
pub fn read_sinking(
    whole: &Arc<ShipPose>,
    whole_before: &Arc<ShipPose>,
    piece: i32,
    in_ship: Vec3,
) -> Sinking {
    let mut out = Sinking {
        sink_rate: whole.sink - whole_before.sink,
        ..Sinking::default()
    };
    let pose = whole.of_piece(piece);
    let before = if whole_before.pieces.len() == whole.pieces.len() {
        whole_before.of_piece(piece)
    } else {
        Arc::clone(&pose)
    };
    let Some(cells) = pose.cells.as_ref() else {
        return out;
    };
    let cell = pose.cell_at(in_ship);
    if cell == CellMap::NONE || cell as usize >= pose.levels.len() {
        return out;
    }
    if before.levels.len() == pose.levels.len() {
        out.cell_rise = cell_rise(&pose, &before, cell);
    }
    let floor = Vec3::new(in_ship.x, cells.floor_of(cell), in_ship.z);
    out.cell_depth = pose.levels[cell as usize] - pose.world_height(floor);
    out
}

/// How far the water climbed a cell between two poses, as it stands at its middle
/// (AmbienceMix.CellRise): 0 while it stands no higher than the cell's lowest corner.
pub fn cell_rise(pose: &ShipPose, before: &ShipPose, cell: i32) -> f64 {
    let Some(cells) = pose.cells.as_ref() else {
        return 0.0;
    };
    let cell_box = cells.box_of(cell);
    let mut lowest = f64::MAX;
    for corner in 0..8 {
        let at = Vec3::new(
            cell_box.position.x
                + if corner & 1 == 0 {
                    0.0
                } else {
                    cell_box.size.x
                },
            cell_box.position.y
                + if corner & 2 == 0 {
                    0.0
                } else {
                    cell_box.size.y
                },
            cell_box.position.z
                + if corner & 4 == 0 {
                    0.0
                } else {
                    cell_box.size.z
                },
        );
        lowest = lowest.min(pose.world_height(at));
    }
    let index = cell as usize;
    if pose.levels[index] <= lowest + CellMap::DRY {
        return 0.0;
    }
    let middle = cell_box.get_center();
    let climbed = pose.levels[index] - pose.world_height(middle);
    climbed - (before.levels[index] - before.world_height(middle))
}

/// What the beds follow, from the ears' world height, whether they are under and enclosed,
/// and the water's reading.
pub fn surroundings(eye_y: f64, under: bool, enclosed: bool, sinking: Sinking) -> Surroundings {
    Surroundings {
        above_sea: (eye_y - EYE_HEIGHT) as f32,
        enclosed,
        under,
        sink_rate: sinking.sink_rate as f32,
        cell_rise: sinking.cell_rise as f32,
        cell_depth: sinking.cell_depth as f32,
    }
}

/// A bonus lying aboard: its spot and where it lies in her space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aboard {
    /// Its spot's index among her bonus spots; for one loose or afloat, past them all by its
    /// id (ADR 0105): what keys its hum.
    pub spot: usize,
    /// Where it lies, her space.
    pub at: Vec3,
}

/// Every bonus aboard a snapshot, where it lies (CuePlanner.Hums).
pub fn aboard(snapshot: &Snapshot, layout: &ShipLayout) -> Vec<Aboard> {
    records(snapshot, "bonuses")
        .iter()
        .filter_map(|entry| {
            let spot = field(entry, "spot").as_i32();
            let at = BonusState::point_of(entry, layout)?;
            let key = if spot >= 0 {
                usize::try_from(spot).ok()?
            } else {
                layout.bonus_spots.len() + usize::try_from(field(entry, "id").as_i32()).ok()?
            };
            Some(Aboard { spot: key, at })
        })
        .collect()
}

/// The up the match takes on a seat's piece of her, as her own axis (Faces.Up); her deck's
/// up for a snapshot that says none.
fn up_of(snapshot: &Snapshot, entry: &Snapshot) -> Vec3 {
    let up = match snapshot.get("up") {
        Some(SnapValue::Ints(ups)) => ups
            .get(usize::try_from(field(entry, "piece").as_i32()).unwrap_or(0))
            .copied()
            .unwrap_or(Up::Deck as i32),
        _ => Up::Deck as i32,
    };
    Faces::axis(up)
}

/// The bonus the finder seeks (BonusSeeker.Sought): the one aboard nearest the listening
/// seat's feet within `bonus::RANGE` on the floor they stand on (`bonus::LEVEL`), and how far
/// it is; none for no seat or one that is out. The last as near as the nearest, as C#'s `<=`.
pub fn sought(snapshot: &Snapshot, layout: &ShipLayout, seat: i32) -> Option<(Aboard, f64)> {
    let entry = seat_in(snapshot, seat)?;
    let feet = field(entry, "pos").as_vec3();
    let up = up_of(snapshot, entry);
    let mut best = None;
    let mut nearest = crate::bonus::RANGE;
    for bonus in aboard(snapshot, layout) {
        if (bonus.at - feet).dot(up).abs() > crate::bonus::LEVEL {
            continue;
        }
        let gap = feet.distance_to(bonus.at);
        if gap <= nearest {
            best = Some((bonus, gap));
            nearest = gap;
        }
    }
    best
}

/// A cue of CuePlanner's as one of this crate's, sounding from `world` — its position set in
/// the world by its piece's pose — where it is positional. `None` for a kind or a ground the
/// kit does not know by that name (none: the two crates' names are the same).
pub fn cue_of(cue: &SoundCue, world: glam::Vec3) -> Option<Cue> {
    Some(Cue {
        kind: CueKind::from_name(cue.kind.name())?,
        seat: usize::try_from(cue.seat).ok(),
        at: if cue.positional {
            world
        } else {
            glam::Vec3::ZERO
        },
        positional: cue.positional,
        gain: cue.gain as f32,
        on: Ground::from_name(cue.on.name())?,
        heavy: cue.heavy,
    })
}
