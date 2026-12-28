//! What the window sees of a match, tick by tick.

use crate::wish::Wish;
use drawing::seat_marks;
use shell::knockout_feed::FeedLine;
use shell::logbook::Entry;
use shell::match_hud::HudModel;
use shell::match_results::{OutModel, ResultsModel, WinModel};
use sim::faces::Faces;
use sim::player_state::PlayerBody;
use sim::replay_file::ReplayFile;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::snapshot_field::field;
use sim::Vec3;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy)]
pub struct SeatSeen {
    pub piece: i32,
    /// Faces.Up: its look turns with it.
    pub up: i32,
    /// In her piece's ship space.
    pub feet: Vec3,
    pub facing: f64,
    pub body: PlayerBody,
    /// It stands on a ramp: its feet rise as it walks, by no step (ADR 0269).
    pub sloped: bool,
    /// In her piece's ship space, a second.
    pub vel: Vec3,
    /// Moved by no speed of its own: a scramble's script, a hit-stop's hold.
    pub carried: bool,
}

/// `alpha` of the way from `then` to `now`.
#[derive(Clone, Copy)]
pub struct Between<'s> {
    pub then: &'s Seen,
    pub now: &'s Seen,
    pub alpha: f64,
}

#[derive(Clone)]
pub struct Seen {
    pub tick: i32,
    /// -1 for none; the dusk's sun goes down by it.
    pub end_tick: i32,
    pub pose: Arc<ShipPose>,
    pub seats: Vec<SeatSeen>,
    pub snapshot: Arc<sim::snapshot_field::Snapshot>,
    pub hud: Option<Arc<HudModel>>,
    pub feed: Arc<Vec<FeedLine>>,
    /// Empty for nothing, and while the eyes are not the local seat's.
    pub prompt: Arc<str>,
    /// How far a shove reaches, for the HUD's warnings (`seat_marks::wedges`).
    pub rules: Arc<sim::brawl_rules::BrawlRules>,
    /// The colours of the bands round the chests of those holding one.
    pub bonuses: Option<Arc<sim::bonus_rules::BonusRules>>,
    /// What the people's copy of her surfaces is made from; none in a scene staged without one.
    pub config: Option<Arc<sim::match_config::MatchConfig>>,
    pub ending: Ending,
    /// The local seat's while dry, then the best-placed dry seat's or the one cycled to; -1 none.
    pub eyes: i32,
    /// The share of its lean the eye may take: 1 where nothing is near, less by a wall.
    pub eye_hold: f64,
    /// `EYE_HEIGHT`, or less under what is low over it (ADR 0079).
    pub eye_room: f64,
    /// Lower yet for what it is going under, or where it crawls.
    pub eye_wanted: f64,
    /// The shoves and her sinking's events the view kick feels.
    pub events: Arc<[SimEvent]>,
}

/// Made on the match thread from its `MatchStats` (ADR 0007); cheap to copy, the models shared.
#[derive(Clone, Debug, Default)]
pub struct Ending {
    /// Nothing more is stepped here (ADR 0107: the epilogue over, or left).
    pub over: bool,
    /// Won, or all out (`MatchStats::ended`).
    pub decided: bool,
    /// The seat played plays on until the results are asked for or the epilogue ends (0107).
    pub won: bool,
    pub win: Option<Arc<WinModel>>,
    pub out_due: bool,
    pub out: Option<Arc<OutModel>>,
    /// Made once as the match was decided, its session counted first.
    pub results: Option<Arc<ResultsModel>>,
    /// None where it was never recorded or its choices no longer make it, and for a replay.
    pub replay: Option<Arc<ReplayFile>>,
    /// For the logbook, once the seat played has its place; none for a replay or a match watched.
    pub entry: Option<Arc<Entry>>,
}

/// Faces.ToShip of Axes.Ahead: flat on her decks; across her on a wall she has rolled onto.
pub fn ahead(up: i32, yaw: f64) -> Vec3 {
    Faces::to_ship(up) * Vec3::new(yaw.cos(), 0.0, yaw.sin())
}

/// What the window draws a frame from (ADR 0007).
pub struct Shown {
    pub then: Seen,
    pub now: Seen,
    /// -1 where the match is watched.
    pub local_seat: i32,
    pub alpha: f64,
    pub(crate) wish: Arc<Mutex<Wish>>,
}

impl Shown {
    /// Unity's `SeatMarks.Wedges`: shoves coming from outside the view, while the eyes are dry.
    pub fn wedges(&self, fov_deg: f32) -> Vec<drawing::seat_marks::Wedge> {
        let wish = *self.wish();
        let eyes = self.now.eyes;
        let seats = field(&self.now.snapshot, "seats").as_records();
        let Some(me) = usize::try_from(eyes).ok().and_then(|seat| seats.get(seat)) else {
            return Vec::new();
        };
        if wish.free || wish.ghost || field(me, "out").as_bool() {
            return Vec::new();
        }
        let yaw = if eyes == self.local_seat {
            wish.yaw
        } else {
            field(me, "facing").as_f64()
        };
        seat_marks::wedges(&self.now.rules, seats, eyes, yaw, fov_deg as f64)
    }

    pub fn wish(&self) -> std::sync::MutexGuard<'_, Wish> {
        self.wish.lock().unwrap_or_else(|e| e.into_inner())
    }
}
