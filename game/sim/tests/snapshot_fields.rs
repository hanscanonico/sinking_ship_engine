//! C#'s SnapshotFieldsTests: every snapshot record declares its persisted fields once, in
//! Fields (SnapshotField): its ToDict() carries exactly those keys in that order, FromDict()
//! takes every one back, and the digest folds in every field but those its table leaves out.
//! The wire's case (WireCodec, `Net/`) is not ported; ToDictCarriesTheTable is in
//! `match_records.rs` once the sim steps. C# rolls an enum's field over every int; a Rust
//! enum holds only its own values, so those fields roll among them here.

mod common;

use common::snapshots;
use sim::bonus_state::BonusState;
use sim::match_state::{MatchPhase, MatchState};
use sim::player_state::{Cause, PlayerAction, PlayerBody, PlayerState};
use sim::prop_state::PropState;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use sim::snapshot_digest::SnapshotDigest;
use sim::snapshot_field::{Kind, Row, SnapValue, Snapshot, SnapshotField};
use sim::vec3::Vec3;
use std::sync::Arc;

const SEED: i64 = 71;

/// Rolls records of a table, every field a roll of its kind.
struct Roller {
    rng: SimRng,
}

impl Roller {
    fn new() -> Self {
        Roller {
            rng: SimRng::new(SEED),
        }
    }

    /// A record of some fields with every field set to a roll of its kind.
    fn filled(&mut self, fields: &[Row]) -> Snapshot {
        let mut record = Snapshot::new();
        for row in fields {
            let value = self.roll(row);
            record.insert(SnapshotField::key_of(row), value);
        }

        if record.contains_key("out") {
            let out = record["state"].as_i32() == PlayerBody::Out as i32;
            record.insert("out".into(), SnapValue::Bool(out));
        }

        record
    }

    fn roll(&mut self, row: &Row) -> SnapValue {
        let key = SnapshotField::key_of(row);
        match row.kind {
            Kind::Int => {
                if key == "state" {
                    return SnapValue::Int(self.rng.randi_range(2, 3));
                }

                // C# casts any int to an enum; a Rust enum holds only its values, so an
                // enum's field rolls among them.
                let enum_count = match key.as_str() {
                    "phase" => MatchPhase::COUNT,
                    "action" => PlayerAction::COUNT,
                    "out_cause" | "cause" => Cause::COUNT,
                    "kind" => EventKind::COUNT,
                    _ => 0,
                };
                if enum_count != 0 {
                    return SnapValue::Int(self.rng.randi_range(0, enum_count - 1));
                }

                if key == "seed" || key == "rng" {
                    let high = self.rng.randi() as i64;
                    let low = self.rng.randi() as i64;
                    return SnapValue::Long((high << 32) | low);
                }

                SnapValue::Int(self.rng.randi() as i32)
            }
            Kind::Bool => SnapValue::Bool(true),
            Kind::Lengths | Kind::Speeds => {
                let x = self.float();
                let y = self.float();
                let z = self.float();
                SnapValue::Vec3(Vec3::new(x, y, z))
            }
            Kind::Amounts => {
                let amounts = vec![self.float(), self.float(), self.float()];
                SnapValue::Amounts(Arc::new(amounts))
            }
            Kind::Name => SnapValue::Name(format!("deck_{}", self.rng.randi_range(0, 99))),
            Kind::Ints => {
                let ints = vec![
                    self.rng.randi_range(-9, 9),
                    self.rng.randi_range(0, 99),
                    self.rng.randi_range(0, 7),
                    3,
                ];
                SnapValue::Ints(Arc::new(ints))
            }
            Kind::Records => {
                let fields = row.fields.unwrap();
                let first = Arc::new(self.filled(fields));
                let second = Arc::new(self.filled(fields));
                SnapValue::Records(Arc::new(vec![first, second]))
            }
            _ => SnapValue::Double(self.float()),
        }
    }

    fn float(&mut self) -> f64 {
        self.rng.randf_range(-50.0, 50.0)
    }
}

fn keys(fields: &[Row]) -> Vec<String> {
    fields.iter().map(SnapshotField::key_of).collect()
}

#[test]
fn every_kind_has_its_quantum() {
    assert_eq!(SnapshotField::quantum(Kind::Length), 0.001, "1 mm");
    assert_eq!(SnapshotField::quantum(Kind::Lengths), 0.001, "1 mm a side");
    assert_eq!(SnapshotField::quantum(Kind::Speeds), 0.01, "1 cm/s");
    assert!(
        (SnapshotField::quantum(Kind::Angle) - SimMath::deg_to_rad(0.01)).abs() <= 1e-12,
        "0.01°"
    );
    assert_eq!(SnapshotField::quantum(Kind::Degrees), 0.01, "0.01°");
    assert_eq!(SnapshotField::quantum(Kind::Amount), 0.001);
    assert_eq!(SnapshotField::quantum(Kind::Amounts), 0.001);
    for kind in [Kind::Int, Kind::Bool, Kind::Name, Kind::Ints, Kind::Records] {
        assert_eq!(SnapshotField::quantum(kind), 0.0, "{kind:?} exactly");
    }
}

#[test]
fn from_dict_takes_back_to_dict() {
    let mut roller = Roller::new();
    let seat = roller.filled(PlayerState::fields());
    let prop = Arc::new(roller.filled(PropState::fields()));
    let bonus = roller.filled(BonusState::fields());
    let sim_event = roller.filled(SimEvent::fields());
    let mut snapshot = roller.filled(MatchState::fields());
    snapshot.insert("events".into(), SnapValue::Records(Arc::new(Vec::new())));
    let version = snapshot["v"].as_i32();
    let records: Vec<(&str, &[Row], Snapshot, Snapshot)> = vec![
        (
            "MatchState",
            MatchState::fields(),
            snapshot.clone(),
            MatchState::from_dict(&snapshot, None, None).to_dict(version),
        ),
        (
            "PlayerState",
            PlayerState::fields(),
            seat.clone(),
            PlayerState::from_dict(&seat).to_dict(),
        ),
        (
            "PropState",
            PropState::fields(),
            (*prop).clone(),
            (*PropState::from_dict(&prop).to_dict()).clone(),
        ),
        (
            "BonusState",
            BonusState::fields(),
            bonus.clone(),
            BonusState::from_dict(&bonus).to_dict(),
        ),
        (
            "SimEvent",
            SimEvent::fields(),
            sim_event.clone(),
            SimEvent::from_dict(&sim_event).to_dict(),
        ),
    ];
    for (name, fields, sent, back) in records {
        assert_eq!(
            snapshots::told(&back),
            snapshots::told(&sent),
            "{name} round-trips"
        );
        let back_keys: Vec<String> = back.keys().cloned().collect();
        assert_eq!(back_keys, keys(fields), "{name}: to_dict() is FIELDS");
    }
}

#[test]
fn a_prop_taken_back_hands_its_entry_out_again() {
    let mut roller = Roller::new();
    let prop = Arc::new(roller.filled(PropState::fields()));
    let mut crate_ = PropState::from_dict(&prop);
    assert!(Arc::ptr_eq(&crate_.to_dict(), &prop), "the very same entry");
    crate_.surface += 1;
    assert!(
        !Arc::ptr_eq(&crate_.to_dict(), &prop),
        "a changed crate makes another"
    );
}

#[test]
fn a_state_taken_back_leaves_the_last_ticks_events() {
    let mut roller = Roller::new();
    let snapshot = roller.filled(MatchState::fields());
    assert_eq!(
        MatchState::from_dict(&snapshot, None, None).events.len(),
        0,
        "a report of a tick, not state"
    );
}

#[test]
fn only_the_version_the_events_and_out_stay_out_of_the_digest() {
    let mut left_out = Vec::new();
    let records: [(&str, &[Row]); 5] = [
        ("MatchState", MatchState::fields()),
        ("PlayerState", PlayerState::fields()),
        ("PropState", PropState::fields()),
        ("BonusState", BonusState::fields()),
        ("SimEvent", SimEvent::fields()),
    ];
    for (name, fields) in records {
        for row in fields {
            if !SnapshotField::digested(row) {
                let at = format!("{name}.{}", SnapshotField::key_of(row));
                assert!(!row.why.is_empty(), "{at} says why it is left out");
                left_out.push(at);
            }
        }
    }

    assert_eq!(
        left_out,
        vec!["MatchState.v", "MatchState.events", "PlayerState.out"]
    );
}

/// A path through a snapshot to a record: the keys of the lists and the indices in them.
type Path = Vec<(String, usize)>;

/// The record a path reaches in a snapshot, to be changed: each list on the way made its own.
fn reach<'a>(whole: &'a mut Snapshot, path: &[(String, usize)]) -> &'a mut Snapshot {
    let mut at = whole;
    for (key, index) in path {
        let SnapValue::Records(records) = at.get_mut(key.as_str()).unwrap() else {
            panic!("{key} is records");
        };
        let records = Arc::make_mut(records);
        at = Arc::make_mut(&mut records[*index]);
    }

    at
}

/// Each field of a record under some fields, as (where, path to the record, key, kind,
/// whether it is digested).
fn nudges(
    fields: &[Row],
    record: &Snapshot,
    where_: &str,
    path: &Path,
    digested: bool,
    out: &mut Vec<(String, Path, String, Kind, bool)>,
) {
    for row in fields {
        let key = SnapshotField::key_of(row);
        let at = format!("{where_}.{key}");
        let counted = digested && SnapshotField::digested(row);
        if row.kind == Kind::Records {
            let entries = record[key.as_str()].as_records();
            for (index, entry) in entries.iter().enumerate() {
                let mut inner = path.clone();
                inner.push((key.clone(), index));
                nudges(
                    row.fields.unwrap(),
                    entry,
                    &format!("{at}[{index}]"),
                    &inner,
                    counted,
                    out,
                );
            }

            continue;
        }

        out.push((at, path.clone(), key, row.kind, counted));
    }
}

/// A value, a field of a kind, moved by one quantum (or by one, for a field kept exactly).
fn nudged(value: &SnapValue, kind: Kind, quantum: f64) -> SnapValue {
    match kind {
        Kind::Length | Kind::Angle | Kind::Degrees | Kind::Amount => {
            SnapValue::Double(value.as_f64() + quantum)
        }
        Kind::Bool => SnapValue::Bool(!value.as_bool()),
        Kind::Int => match value {
            SnapValue::Long(wide) => SnapValue::Long(wide.wrapping_add(1)),
            other => SnapValue::Int(other.as_i32().wrapping_add(1)),
        },
        Kind::Name => SnapValue::Name(format!("{}_", value.as_name())),
        Kind::Lengths | Kind::Speeds => {
            SnapValue::Vec3(value.as_vec3() + Vec3::new(quantum, 0.0, 0.0))
        }
        Kind::Amounts => {
            let mut amounts = value.as_amounts().to_vec();
            amounts[0] += quantum;
            SnapValue::Amounts(Arc::new(amounts))
        }
        Kind::Ints => {
            let mut whole = value.as_ints().to_vec();
            whole[0] += 1;
            SnapValue::Ints(Arc::new(whole))
        }
        _ => value.clone(),
    }
}

#[test]
fn a_quantum_on_any_digested_field_changes_the_digest() {
    let mut roller = Roller::new();
    let snapshot = roller.filled(MatchState::fields());
    let digest = SnapshotDigest::quantized(&snapshot);
    let mut all = Vec::new();
    nudges(
        MatchState::fields(),
        &snapshot,
        "snapshot",
        &Vec::new(),
        true,
        &mut all,
    );
    assert!(all.len() > 60, "every field of every record");
    for (where_, path, key, kind, counted) in all {
        let mut changed = snapshots::deep(&snapshot);
        let at = reach(&mut changed, &path);
        let value = nudged(&at[key.as_str()], kind, SnapshotField::quantum(kind));
        at.insert(key.clone(), value);
        if counted {
            assert_ne!(
                SnapshotDigest::quantized(&changed),
                digest,
                "{where_} is digested"
            );
        } else {
            assert_eq!(
                SnapshotDigest::quantized(&changed),
                digest,
                "{where_} is left out"
            );
        }
    }
}

#[test]
fn the_digest_folds_on_its_beat_and_at_the_end() {
    let mut roller = Roller::new();
    let mut snapshot = roller.filled(MatchState::fields());
    snapshot.insert("tick".into(), SnapValue::Int(31));
    let mut digest = SnapshotDigest::new();
    digest.add(&snapshot, false);
    assert_eq!(digest.hex(), "", "off the beat");
    digest.add(&snapshot, true);
    assert_eq!(digest.hex().len(), 64, "the last");
    let once = digest.hex().to_string();
    snapshot.insert("tick".into(), SnapValue::Int(60));
    digest.add(&snapshot, false);
    assert_ne!(digest.hex(), once, "on the beat, folded onto the last");
}

/// C#'s ToDictCarriesTheTable: every record's dict has the keys of its FIELDS table, in order.
/// (The C# also asks by reflection that each row names a variable of the record: Rust has no
/// reflection, and every `to_dict` here is written from the table.)
#[test]
fn to_dict_carries_the_table() {
    let mut sim = common::sims::sim(3, None, Some(common::deck::layout("steamer")));
    common::sims::step_ticks(&mut sim, 3);
    common::sims::bring_aboard(&mut sim, 4, 0);
    let state = &mut sim.state;
    state.events = vec![SimEvent::prop_hit(2, 1, 0)];
    let made: Vec<(&str, &[Row], Snapshot)> = vec![
        (
            "MatchState",
            MatchState::fields(),
            state.to_dict(sim::match_sim::MatchSim::SNAPSHOT_VERSION),
        ),
        (
            "PlayerState",
            PlayerState::fields(),
            state.seats[0].to_dict(),
        ),
        (
            "PropState",
            PropState::fields(),
            (*state.props[0].to_dict()).clone(),
        ),
        (
            "BonusState",
            BonusState::fields(),
            state.bonuses[0].to_dict(),
        ),
        ("SimEvent", SimEvent::fields(), state.events[0].to_dict()),
    ];
    for (name, fields, dict) in made {
        let got: Vec<String> = dict.keys().cloned().collect();
        assert_eq!(got, keys(fields), "{name}: to_dict() is FIELDS");
    }
}
