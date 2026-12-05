//! Everything about a match that changes as it is played. MatchSim mutates it; ToDict() is the
//! snapshot's state (D5).
//!
//! Ported from the C# `MatchState.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_state::BonusState;
use crate::player_state::PlayerState;
use crate::prop_state::PropState;
use crate::sim_event::SimEvent;
use crate::sim_rng::SimRng;
use crate::snapshot_field;
use crate::snapshot_field::Snapshot;
use crate::snapshot_field::SnapshotField;
use std::sync::Arc;

/// C# `MatchState.MatchPhase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum MatchPhase {
    #[default]
    Countdown = 0,
    Live = 1,
    Ended = 2,
}

impl MatchPhase {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 3;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<MatchPhase> {
        match value {
            0 => Some(MatchPhase::Countdown),
            1 => Some(MatchPhase::Live),
            2 => Some(MatchPhase::Ended),
            _ => None,
        }
    }
}

/// Everything about a match that changes as it is played. MatchSim mutates it; ToDict() is the snapshot's state (D5).
#[derive(Clone, Debug)]
pub struct MatchState {
    /// The next tick to be stepped.
    pub tick: i32,
    pub phase: MatchPhase,
    pub match_seed: i64,
    /// The match stream (spawn shuffle). Its state is part of the snapshot.
    pub rng: SimRng,
    /// Indexed by seat id, ascending.
    pub seats: Vec<PlayerState>,
    /// The ship's loose cargo, indexed as ShipLayout.Props (SH10).
    pub props: Vec<PropState>,
    /// The bonuses aboard (#307), in the order they came.
    pub bonuses: Vec<BonusState>,
    /// Per railing of the layout, the hits it has left; a span at 0 is broken (SH10).
    pub railing_hp: Vec<f64>,
    /// Per piece of her (Pieces, SH33; the whole ship alone while she does not break), which of its axes the match stands on there as up (Faces.Up, SH32): whose faces are floors, and the frame the facing, look and move of every seat on it are in; -1 for a piece she has not broken into yet.
    pub up: Vec<i32>,
    /// The last stepped tick's events: hints for presentation, not state.
    pub events: Vec<SimEvent>,
    /// BrokenRailings()'s last answer, and the hits it was worked out from: RailingHp is written in place by whoever hits a span, so the cache is kept by the hits it read.
    broken: Vec<i32>,
    broken_from: Vec<f64>,
    /// The railings' hits as the last snapshot handed them out (ToDict): the next hands out the very same array while RailingHp is the same to the bit — a liner has more than a thousand railings, a snapshot is made every tick and a hit is rare. Never edited: a changed hit makes a new one, and nothing writes into a snapshot's.
    hp_shown: Option<Vec<f64>>,
}

impl MatchState {
    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        todo!()
    }

    pub fn remaining(&self) -> i32 {
        todo!()
    }

    /// The winner once the match has ended: the last seat in, or, with every seat out, the one placed first alone of several out on the last tick — a tie the places broke (MatchVerdict.place); -1 while still playing, for a draw, or when the last seat went out alone.
    pub fn winner(&self) -> i32 {
        todo!()
    }

    /// The frame the seat of an entry — a seat of a snapshot — stands in: its piece's (Faces.Up).
    pub fn up_of(snapshot: &Snapshot, entry: &Snapshot) -> i32 {
        todo!()
    }

    /// The entry of a seat among seats — a snapshot's, listed by id and maybe only some of them (SH22) — or none: null, where the Godot game hands back an empty dictionary.
    pub fn entry_of(seats: &[Arc<Snapshot>], seat: i32) -> Option<Arc<Snapshot>> {
        todo!()
    }

    /// The railings, by index, that the match has broken: worked out again only when RailingHp has changed since. Shared with every caller, so read it, never edit it.
    pub fn broken_railings(&mut self) -> Vec<i32> {
        todo!()
    }

    /// The railings, by index, broken in hp — a snapshot's "railing_hp".
    pub fn broken_in(hp: &[f64]) -> Vec<i32> {
        todo!()
    }

    /// The snapshot's state: its seed and its generator's state 64-bit numbers, its seats, props, bonuses and events lists of their entries, its railings' hits a double[] and its frames a list of ints. Each list is made as long as it will be at once: a liner's crates are hundreds, and a snapshot is made every tick.
    pub fn to_dict(&mut self, version: i32) -> Snapshot {
        todo!()
    }

    /// The state a snapshot — a ToDict() of one — holds again, without the last tick's events: a report of that tick, not state. Of kept, the crates of the state it follows, each the snapshot has as it stands is its own again (PropState.FromSnapshot); those made anew go in made.
    /// C# defaults: kept = null, made = null.
    pub fn from_dict(
        snapshot: &Snapshot,
        kept: Option<&[PropState]>,
        made: Option<&[PropState]>,
    ) -> MatchState {
        todo!()
    }
}
