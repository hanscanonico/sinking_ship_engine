//! Everything about a match that changes as it is played. MatchSim mutates it; ToDict() is the
//! snapshot's state (D5).
//!
//! Ported from the C# `MatchState.cs`.

use crate::bonus_state::BonusState;
use crate::bonus_state::BONUS_FIELDS;
use crate::faces::Up;
use crate::player_state::PlayerState;
use crate::player_state::PLAYER_FIELDS;
use crate::prop_state::PropState;
use crate::prop_state::PROP_FIELDS;
use crate::seed_streams::SeedStreams;
use crate::sim_event::SimEvent;
use crate::sim_event::EVENT_FIELDS;
use crate::sim_rng::SimRng;
use crate::snapshot_field;
use crate::snapshot_field::field;
use crate::snapshot_field::Kind;
use crate::snapshot_field::Row;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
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
    hp_shown: Option<Arc<Vec<f64>>>,
}

/// What ToDict() carries, one row per key in its order (SnapshotField).
static MATCH_FIELDS: [Row; 11] = [
    Row::new("v", Kind::Int).undigested("the snapshot format's version, not match state"),
    Row::new("tick", Kind::Int),
    Row::new("match_seed", Kind::Int).keyed("seed"),
    Row::new("phase", Kind::Int),
    Row::new("rng", Kind::Int),
    Row::new("seats", Kind::Records).nested(&PLAYER_FIELDS),
    Row::new("props", Kind::Records).nested(&PROP_FIELDS),
    Row::new("bonuses", Kind::Records).nested(&BONUS_FIELDS),
    Row::new("railing_hp", Kind::Amounts),
    Row::new("up", Kind::Ints),
    Row::new("events", Kind::Records)
        .nested(&EVENT_FIELDS)
        .undigested("a report of the tick, not state; the golden transcripts pin them"),
];

impl Default for MatchState {
    fn default() -> Self {
        MatchState::new()
    }
}

impl MatchState {
    /// C#'s `new MatchState()`: its rng a stand-in until the match sets its own (C#: null).
    pub fn new() -> Self {
        MatchState {
            tick: 0,
            phase: MatchPhase::Countdown,
            match_seed: 0,
            rng: SimRng::new(0),
            seats: Vec::new(),
            props: Vec::new(),
            bonuses: Vec::new(),
            railing_hp: Vec::new(),
            up: vec![Up::Deck as i32],
            events: Vec::new(),
            broken: Vec::new(),
            broken_from: Vec::new(),
            hp_shown: None,
        }
    }

    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        &MATCH_FIELDS
    }

    pub fn remaining(&self) -> i32 {
        let mut count = 0;
        for player in &self.seats {
            if !player.is_out() {
                count += 1;
            }
        }

        count
    }

    /// The winner once the match has ended: the last seat in, or, with every seat out, the one placed first alone of several out on the last tick — a tie the places broke (MatchVerdict.place); -1 while still playing, for a draw, or when the last seat went out alone.
    pub fn winner(&self) -> i32 {
        if self.phase != MatchPhase::Ended {
            return -1;
        }

        let mut first = -1;
        let mut last_tick = -1;
        let mut together = 0;
        for player in &self.seats {
            if !player.is_out() {
                return player.seat;
            }

            if player.place == 1 {
                first = if first == -1 { player.seat } else { -2 };
            }

            if player.out_tick > last_tick {
                last_tick = player.out_tick;
                together = 0;
            }

            if player.out_tick == last_tick {
                together += 1;
            }
        }

        if first >= 0 && together > 1 {
            first
        } else {
            -1
        }
    }

    /// The frame the seat of an entry — a seat of a snapshot — stands in: its piece's (Faces.Up).
    pub fn up_of(snapshot: &Snapshot, entry: &Snapshot) -> i32 {
        field(snapshot, "up").as_ints()[field(entry, "piece").as_i32() as usize]
    }

    /// The entry of a seat among seats — a snapshot's, listed by id and maybe only some of them (SH22) — or none: null, where the Godot game hands back an empty dictionary.
    pub fn entry_of(seats: &[Arc<Snapshot>], seat: i32) -> Option<Arc<Snapshot>> {
        seats
            .iter()
            .find(|entry| field(entry, "seat").as_i32() == seat)
            .cloned()
    }

    /// The railings, by index, that the match has broken: worked out again only when RailingHp has changed since. Shared with every caller, so read it, never edit it.
    pub fn broken_railings(&mut self) -> Vec<i32> {
        if !Self::same(&self.railing_hp, &self.broken_from) {
            self.broken = Self::broken_in(&self.railing_hp);
            self.broken_from = self.railing_hp.clone();
        }

        self.broken.clone()
    }

    /// Whether two lists of hits are the same, number for number, as Godot compares packed arrays.
    fn same(a: &[f64], b: &[f64]) -> bool {
        if a.len() != b.len() {
            return false;
        }

        a.iter().zip(b).all(|(x, y)| x == y)
    }

    /// The railings' hits for a snapshot: the last one's while none has changed to the bit (_hpShown).
    fn hp_shown(&mut self) -> Arc<Vec<f64>> {
        let stale = match &self.hp_shown {
            None => true,
            Some(shown) => !Self::same_bits(&self.railing_hp, shown),
        };
        if stale {
            self.hp_shown = Some(Arc::new(self.railing_hp.clone()));
        }

        self.hp_shown.clone().expect("shown")
    }

    /// Whether two lists of hits are the same bit for bit: what a snapshot shares.
    fn same_bits(a: &[f64], b: &[f64]) -> bool {
        if a.len() != b.len() {
            return false;
        }

        a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    /// The railings, by index, broken in hp — a snapshot's "railing_hp".
    pub fn broken_in(hp: &[f64]) -> Vec<i32> {
        let mut broken = Vec::new();
        for (index, hits) in hp.iter().enumerate() {
            if *hits <= 0.0 {
                broken.push(index as i32);
            }
        }

        broken
    }

    /// The snapshot's state: its seed and its generator's state 64-bit numbers, its seats, props, bonuses and events lists of their entries, its railings' hits a double[] and its frames a list of ints. Each list is made as long as it will be at once: a liner's crates are hundreds, and a snapshot is made every tick.
    pub fn to_dict(&mut self, version: i32) -> Snapshot {
        let seat_entries: Vec<Arc<Snapshot>> = self
            .seats
            .iter()
            .map(|player| Arc::new(player.to_dict()))
            .collect();
        let prop_entries: Vec<Arc<Snapshot>> = self
            .props
            .iter_mut()
            .map(|crate_| crate_.to_dict())
            .collect();
        let bonus_entries: Vec<Arc<Snapshot>> = self
            .bonuses
            .iter()
            .map(|bonus| Arc::new(bonus.to_dict()))
            .collect();
        let event_entries: Vec<Arc<Snapshot>> = self
            .events
            .iter()
            .map(|sim_event| Arc::new(sim_event.to_dict()))
            .collect();
        let hp = self.hp_shown();
        let mut snapshot = Snapshot::with_capacity(MATCH_FIELDS.len());
        snapshot.insert("v".into(), SnapValue::Int(version));
        snapshot.insert("tick".into(), SnapValue::Int(self.tick));
        snapshot.insert("seed".into(), SnapValue::Long(self.match_seed));
        snapshot.insert("phase".into(), SnapValue::Int(self.phase as i32));
        snapshot.insert("rng".into(), SnapValue::Long(self.rng.state()));
        snapshot.insert("seats".into(), SnapValue::Records(Arc::new(seat_entries)));
        snapshot.insert("props".into(), SnapValue::Records(Arc::new(prop_entries)));
        snapshot.insert(
            "bonuses".into(),
            SnapValue::Records(Arc::new(bonus_entries)),
        );
        snapshot.insert("railing_hp".into(), SnapValue::Amounts(hp));
        snapshot.insert("up".into(), SnapValue::Ints(Arc::new(self.up.clone())));
        snapshot.insert("events".into(), SnapValue::Records(Arc::new(event_entries)));
        snapshot
    }

    /// The state a snapshot — a ToDict() of one — holds again, without the last tick's events: a report of that tick, not state. Of kept, the crates of the state it follows, each the snapshot has as it stands is its own again (PropState.FromSnapshot); those made anew go in made.
    /// C# defaults: kept = null, made = null.
    pub fn from_dict(
        snapshot: &Snapshot,
        kept: Option<&[PropState]>,
        made: Option<&mut Vec<PropState>>,
    ) -> MatchState {
        let mut state = MatchState::new();
        state.tick = field(snapshot, "tick").as_i32();
        state.phase = MatchPhase::from_i32(field(snapshot, "phase").as_i32()).expect("a phase");
        state.match_seed = field(snapshot, "seed").as_i64();
        state.rng = SeedStreams::derive(state.match_seed, "match");
        state.rng.set_state(field(snapshot, "rng").as_i64());
        for entry in field(snapshot, "seats").as_records().iter() {
            state.seats.push(PlayerState::from_dict(entry));
        }

        state.props = PropState::from_snapshot(snapshot, kept, made);
        for entry in field(snapshot, "bonuses").as_records().iter() {
            state.bonuses.push(BonusState::from_dict(entry));
        }

        state.railing_hp = field(snapshot, "railing_hp").as_amounts().to_vec();
        state.up = field(snapshot, "up").as_ints().to_vec();
        state
    }
}
