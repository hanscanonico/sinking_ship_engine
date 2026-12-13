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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum MatchPhase {
    #[default]
    Countdown = 0,
    Live = 1,
    Ended = 2,
}

impl MatchPhase {
    pub const COUNT: i32 = 3;

    pub fn from_i32(value: i32) -> Option<MatchPhase> {
        match value {
            0 => Some(MatchPhase::Countdown),
            1 => Some(MatchPhase::Live),
            2 => Some(MatchPhase::Ended),
            _ => None,
        }
    }
}

/// Everything about a match that changes as it is played; `to_dict` is the snapshot's state.
#[derive(Clone, Debug)]
pub struct MatchState {
    /// The next tick to be stepped.
    pub tick: i32,
    pub phase: MatchPhase,
    pub match_seed: i64,
    /// The spawn shuffle's stream; part of the snapshot.
    pub rng: SimRng,
    pub seats: Vec<PlayerState>,
    /// Indexed as ShipLayout.Props.
    pub props: Vec<PropState>,
    pub bonuses: Vec<BonusState>,
    pub bonus_ids: i32,
    /// Hits left per railing; 0 is broken.
    pub railing_hp: Vec<f64>,
    /// Per piece, its axis up (Faces.Up), the frame its seats are in; -1 not broken off yet.
    pub up: Vec<i32>,
    /// Hints for presentation, not state.
    pub events: Vec<SimEvent>,
    /// Keyed by the hits read: RailingHp is written in place by whoever hits a span.
    broken: Vec<i32>,
    broken_from: Vec<f64>,
    /// Shared while unchanged: a liner has over a thousand railings, snapshotted every tick.
    hp_shown: Option<Arc<Vec<f64>>>,
}

static MATCH_FIELDS: [Row; 12] = [
    Row::new("v", Kind::Int).undigested("the snapshot format's version, not match state"),
    Row::new("tick", Kind::Int),
    Row::new("match_seed", Kind::Int).keyed("seed"),
    Row::new("phase", Kind::Int),
    Row::new("rng", Kind::Int),
    Row::new("seats", Kind::Records).nested(&PLAYER_FIELDS),
    Row::new("props", Kind::Records).nested(&PROP_FIELDS),
    Row::new("bonuses", Kind::Records).nested(&BONUS_FIELDS),
    Row::new("bonus_ids", Kind::Int),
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
    /// The rng a stand-in until the match sets its own (C#: null).
    pub fn new() -> Self {
        MatchState {
            tick: 0,
            phase: MatchPhase::Countdown,
            match_seed: 0,
            rng: SimRng::new(0),
            seats: Vec::new(),
            props: Vec::new(),
            bonuses: Vec::new(),
            bonus_ids: 0,
            railing_hp: Vec::new(),
            up: vec![Up::Deck as i32],
            events: Vec::new(),
            broken: Vec::new(),
            broken_from: Vec::new(),
            hp_shown: None,
        }
    }

    pub fn fields() -> &'static [snapshot_field::Row] {
        &MATCH_FIELDS
    }

    pub fn next_bonus_id(&mut self) -> i32 {
        self.bonus_ids += 1;
        self.bonus_ids - 1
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

    /// -1 while playing, for a shared first place, or a match of one gone out (ADR 0107).
    pub fn winner(&self) -> i32 {
        let mut first = -1;
        for player in &self.seats {
            if player.place == 1 {
                first = if first == -1 { player.seat } else { -2 };
            }
        }

        if first < 0 {
            return -1;
        }

        let alone = self.seats.len() == 1;
        if alone && self.seats[first as usize].is_out() {
            -1
        } else {
            first
        }
    }

    /// Play may go on after it (ADR 0107).
    pub fn decided(&self) -> bool {
        self.phase == MatchPhase::Ended || self.winner() != -1
    }

    pub fn up_of(snapshot: &Snapshot, entry: &Snapshot) -> i32 {
        field(snapshot, "up").as_ints()[field(entry, "piece").as_i32() as usize]
    }

    /// None where the Godot game hands back an empty dictionary.
    pub fn entry_of(seats: &[Arc<Snapshot>], seat: i32) -> Option<Arc<Snapshot>> {
        seats
            .iter()
            .find(|entry| field(entry, "seat").as_i32() == seat)
            .cloned()
    }

    /// Worked out again only when RailingHp has changed since.
    pub fn broken_railings(&mut self) -> Vec<i32> {
        if !Self::same(&self.railing_hp, &self.broken_from) {
            self.broken = Self::broken_in(&self.railing_hp);
            self.broken_from = self.railing_hp.clone();
        }

        self.broken.clone()
    }

    /// As Godot compares packed arrays.
    fn same(a: &[f64], b: &[f64]) -> bool {
        if a.len() != b.len() {
            return false;
        }

        a.iter().zip(b).all(|(x, y)| x == y)
    }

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

    fn same_bits(a: &[f64], b: &[f64]) -> bool {
        if a.len() != b.len() {
            return false;
        }

        a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    pub fn broken_in(hp: &[f64]) -> Vec<i32> {
        let mut broken = Vec::new();
        for (index, hits) in hp.iter().enumerate() {
            if *hits <= 0.0 {
                broken.push(index as i32);
            }
        }

        broken
    }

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
        snapshot.insert("bonus_ids".into(), SnapValue::Int(self.bonus_ids));
        snapshot.insert("railing_hp".into(), SnapValue::Amounts(hp));
        snapshot.insert("up".into(), SnapValue::Ints(Arc::new(self.up.clone())));
        snapshot.insert("events".into(), SnapValue::Records(Arc::new(event_entries)));
        snapshot
    }

    /// Crates of `kept` still as they stand are reused; those made anew go in `made`.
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

        state.bonus_ids = field(snapshot, "bonus_ids").as_i32();

        state.railing_hp = field(snapshot, "railing_hp").as_amounts().to_vec();
        state.up = field(snapshot, "up").as_ints().to_vec();
        state
    }
}
