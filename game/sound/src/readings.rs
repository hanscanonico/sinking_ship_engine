//! What the sound reads off a snapshot, her layout and her poses; nothing here reaches the sim.

use std::sync::Arc;

use drawing::sound_cue::SoundCue;
use sim::bonus_rules::BonusRules;
use sim::bonus_state::BonusState;
use sim::brawl_rules::BrawlRules;
use sim::faces::{Faces, Up};
use sim::match_state::MatchPhase;
use sim::seat_rules::SeatRules;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::vec3::Vec3;

use crate::ambience::Surroundings;
use crate::events::Cue;
use crate::kept::Body;
use crate::kit::{CueKind, Ground};
use crate::player::voice_of;
use crate::score::Stakes;

/// MatchView.EyeHeight: the sim's (ADR 0054).
pub const EYE_HEIGHT: f64 = sim::eye_clearance::EYE_HEIGHT;

fn records<'a>(snapshot: &'a Snapshot, key: &str) -> &'a [Arc<Snapshot>] {
    match snapshot.get(key) {
        Some(SnapValue::Records(records)) => records,
        _ => &[],
    }
}

/// None for no seat (-1), one past the seats, or one out.
fn seat_in(snapshot: &Snapshot, seat: i32) -> Option<&Snapshot> {
    let seats = records(snapshot, "seats");
    if seat < 0 || seat as usize >= seats.len() {
        return None;
    }
    let entry = &seats[seat as usize];
    (!field(entry, "out").as_bool()).then_some(&**entry)
}

/// MatchAudio.EyePiece: 0 while she is whole, for a seat that is out, or for no seat's ears.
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

/// None for no seat's ears, or one out.
pub fn body(
    snapshot: &Snapshot,
    seat: i32,
    rules: &BrawlRules,
    bonus_rules: Option<&Arc<BonusRules>>,
    under: bool,
) -> Option<Body> {
    let entry = seat_in(snapshot, seat)?;
    let warmth = field(entry, "cold").as_f64() / rules.cold_meter;
    Some(Body {
        stamina: SeatRules::stamina_share(entry, rules, bonus_rules) as f32,
        warmth: warmth.clamp(0.0, 1.0) as f32,
        under,
        voice: voice_of(usize::try_from(seat).ok()?),
    })
}

/// None before the match is live and once it has ended.
pub fn stakes(
    snapshot: &Snapshot,
    sinking: bool,
    around: &Surroundings,
    heat: f32,
    body: Option<Body>,
) -> Option<Stakes> {
    if field(snapshot, "phase").as_i32() != MatchPhase::Live as i32 {
        return None;
    }
    let seats = records(snapshot, "seats");
    Some(Stakes {
        sinking,
        left: seats
            .iter()
            .filter(|seat| !field(seat, "out").as_bool())
            .count(),
        seats: seats.len(),
        over_sea: around.above_sea,
        under: around.under,
        heat,
        warmth: body.map_or(1.0, |body| body.warmth),
    })
}

/// False for no seat of the match.
pub fn is_out(snapshot: &Snapshot, seat: i32) -> bool {
    let seats = records(snapshot, "seats");
    usize::try_from(seat)
        .ok()
        .and_then(|seat| seats.get(seat))
        .is_some_and(|seat| field(seat, "out").as_bool())
}

pub fn in_ship(piece_pose: &ShipPose, world: Vec3) -> Vec3 {
    piece_pose.transform.affine_inverse() * world
}

/// Under the water they are in: their cell's, or the sea's.
pub fn ears_under(piece_pose: &ShipPose, eye: Vec3) -> bool {
    piece_pose.water_level(in_ship(piece_pose, eye)) > eye.y
}

/// MatchAudio.ReadSinking, once a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sinking {
    /// How far she settled in the last second, m/s.
    pub sink_rate: f64,
    /// The listener's own cell, m/s; 0 in none or a dry one.
    pub cell_rise: f64,
    /// Over the listener's cell's floor, m; `-inf` in none.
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

/// Once she has parted, the ears' cell is the cell of their piece, in its own cells.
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

/// AmbienceMix.CellRise, at its middle: 0 while it stands no higher than its lowest corner.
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

pub fn surroundings(eye_y: f64, under: bool, shelter: f32, sinking: Sinking) -> Surroundings {
    Surroundings {
        above_sea: (eye_y - EYE_HEIGHT) as f32,
        shelter,
        under,
        stunned: 0.0,
        sink_rate: sinking.sink_rate as f32,
        cell_rise: sinking.cell_rise as f32,
        cell_depth: sinking.cell_depth as f32,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aboard {
    /// Among her bonus spots; one loose or afloat is past them all by its id (ADR 0105).
    pub spot: usize,
    /// Her space.
    pub at: Vec3,
}

/// CuePlanner.Hums.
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

/// Faces.Up of a seat's piece, as her own axis; her deck's for a snapshot that says none.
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

/// BonusSeeker.Sought: of ties, the last wins, as C#'s `<=`.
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

/// `world`: its position set in the world by its piece's pose.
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
        hz: None,
    })
}
