//! The match, as an engine-free fixed-tick simulation (D1, D2). Step() with one InputFrame per
//! seat is the only way anything happens (D3); Snapshot() is the whole truth and FromSnapshot()
//! continues it exactly (D5). Once she breaks (SH33) a tick runs piece by piece of her
//! (Pieces), aft to fore: the bodies on each move, shove and swim in that piece's space and
//! frame, under its pose; a body that leaves its piece in the air or the sea over another is
//! carried across through the world.
//!
//! Ported from the C# `MatchSim.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_plan::BonusPlan;
use crate::brawl_rules::BrawlRules;
use crate::faces::Faces;
use crate::grab_reach::GrabReach;
use crate::hazards::Hazards;
use crate::input_frame::InputFrame;
use crate::match_config::MatchConfig;
use crate::match_state::MatchState;
use crate::movement::Movement;
use crate::pieces::Pieces;
use crate::prop_kind::PropKind;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use crate::sink_schedule::SinkSchedule;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use indexmap::IndexMap;
use std::sync::Arc;

/// The match, as an engine-free fixed-tick simulation (D1, D2). Step() with one InputFrame per seat is the only way anything happens (D3); Snapshot() is the whole truth and FromSnapshot() continues it exactly (D5). Once she breaks (SH33) a tick runs piece by piece of her (Pieces), aft to fore: the bodies on each move, shove and swim in that piece's space and frame, under its pose; a body that leaves its piece in the air or the sea over another is carried across through the world.
pub struct MatchSim {
    pub config: Arc<MatchConfig>,
    pub schedule: Arc<SinkSchedule>,
    /// Her own Surfaces, the frame of her decks (D6): what presentation asks.
    pub surfaces: Shared<Surfaces>,
    /// Every face of her as a surface, frame by frame (SH32).
    pub faces: Shared<Faces>,
    /// Her pieces, the whole ship first (SH33).
    pub pieces: Shared<Pieces>,
    pub state: MatchState,
    /// For tests: every crate stepped every tick, none passed over at rest, on every piece of her — handed to each piece's hazards as the tick stands on it (Hazards.NeverRest), where the Godot game keeps one switch for all of them.
    pub never_rest: bool,
    rules: Arc<BrawlRules>,
    /// The hazards and the movement of the piece the tick stands on now, and per piece each, made the first time a tick stands on it.
    hazards: Shared<Hazards>,
    movement: Shared<Movement>,
    hazards_of: IndexMap<i32, Shared<Hazards>>,
    movements: IndexMap<i32, Shared<Movement>>,
    windup_ticks: i32,
    active_ticks: i32,
    recovery_ticks: i32,
    stagger_ticks: i32,
    stagger_guard_ticks: i32,
    charge_threshold_ticks: i32,
    charge_full_ticks: i32,
    regen_delay_ticks: i32,
    hitstop_ticks: i32,
    hitstop_charged_ticks: i32,
    hitstop_braced_ticks: i32,
    credit_window_ticks: i32,
    /// Per prop of the layout, its kind (#273); and what a Grab press does (GrabReach).
    kinds: Vec<Option<Arc<PropKind>>>,
    reach: GrabReach,
    /// Per seat, the prop it holds, or -1, and the rules as they stand for it with that in its hands and its bonuses (SeatRules): asked of the props and the seats as the tick starts and kept with them through it (PropState.Holder and PlayerState.Bonuses are the truth), the rules changed with either (Hold, Rerule).
    hands: Vec<i32>,
    rules_by_seat: Vec<Arc<SeatRules>>,
    /// The rules for a seat by what it has, made the first time a seat has it: keyed by the prop it holds (-1 for empty hands) and its bonuses' kinds, by their indices among the bonus rules' (Rerule).
    made_rules: IndexMap<String, Arc<SeatRules>>,
    /// The seats of the piece the tick stands on that pressed Grab, in seat order.
    grabbing: Vec<i32>,
    /// The bonuses the match plans to bring aboard (#307), drawn once from the config and the seed: none for a match without bonuses.
    plan: BonusPlan,
    /// Whether the last honour (Honour) stood every crate on the whole ship, piece 0, alone.
    whole: bool,
}

impl MatchSim {
    pub const SNAPSHOT_VERSION: i32 = 12;

    pub fn new(match_config: Arc<MatchConfig>) -> Self {
        todo!()
    }

    /// A new match: seats shuffled onto the layout's spawns by the match stream, each facing amidships.
    pub fn create(match_config: &Arc<MatchConfig>) -> MatchSim {
        todo!()
    }

    /// The match continued from a snapshot, which matchConfig started.
    pub fn from_snapshot(snapshot: &Snapshot, match_config: &Arc<MatchConfig>) -> MatchSim {
        todo!()
    }

    /// Resets this match to a snapshot, one of its own: what FromSnapshot continues from, without building the ship again — a client predicting does it every snapshot. A crate the snapshot has as this match has it is kept, not made again — and, while she is whole now and was at the last honour, stands where it stood: only the crates made anew are stood again. Every step stands them all first anyway (SinkingEvents).
    pub fn restore(&mut self, snapshot: &Snapshot) {
        todo!()
    }

    pub fn snapshot(&mut self) -> Arc<Snapshot> {
        todo!()
    }

    /// The ship's pose now, as SinkSchedule answers it for this match.
    pub fn pose(&self) -> Arc<ShipPose> {
        todo!()
    }

    pub fn is_over(&self) -> bool {
        todo!()
    }

    /// One tick, in the fixed order of §4. frames is indexed by seat; a missing (null) frame repeats that seat's last one.
    pub fn step(&mut self, frames: &[Option<InputFrame>]) -> Vec<SimEvent> {
        todo!()
    }
}
