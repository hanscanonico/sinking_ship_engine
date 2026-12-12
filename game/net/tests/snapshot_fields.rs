//! SnapshotFieldsTests' wire part (the rest is the sim's, `game/sim/tests/snapshot_fields.rs`):
//! the wire carries every field of every record's table within its kind's quantum (D5, D11),
//! a bonus aboard and a seat's bonus (#310) among them.

use crate::common;
use crate::wire_codec::farthest;
use net::WireCodec;
use sim::match_state::MatchState;
use sim::player_state::PlayerBody;
use sim::sim_rng::SimRng;
use sim::snapshot_field::{Kind, Row, SnapValue, Snapshot, SnapshotField};
use sim::vec3::Vec3;
use std::sync::Arc;

const SEED: i64 = 71;

/// What a Vector3's single precision may add to a quantum's rounding, at 50 m.
const VECTOR_ROUNDING: f64 = 4e-6;

/// Rolls records of a table, every field a roll of its kind, as the C# test rolls them.
struct Roller {
    rng: SimRng,
}

impl Roller {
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
            Kind::Int if key == "state" => SnapValue::Int(self.rng.randi_range(2, 3)),
            Kind::Int if key == "seed" || key == "rng" => {
                let high = i64::from(self.rng.randi());
                let low = i64::from(self.rng.randi());
                SnapValue::Long((high << 32) | low)
            }
            Kind::Int => SnapValue::Int(self.rng.randi() as i32),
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
                let fields = row.fields.expect("a Records row has its table");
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

#[test]
fn the_wire_carries_every_field_within_its_quantum() {
    let mut roller = Roller {
        rng: SimRng::new(SEED),
    };
    let snapshot = roller.filled(MatchState::fields());
    let mut codec = WireCodec::new(&"71".repeat(32));
    let bytes = codec.encode_snapshot(&snapshot, 1, 2, 3);
    let packet = codec.decode_snapshot(&bytes).expect("the snapshot decodes");
    wire_within_quantum(
        MatchState::fields(),
        &snapshot,
        &packet.snapshot,
        "snapshot",
    );
}

fn wire_within_quantum(fields: &[Row], sent: &Snapshot, back: &Snapshot, path: &str) {
    let keys = |record: &Snapshot| record.keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(back), keys(sent), "{path} carries its table's keys");
    for row in fields {
        let key = SnapshotField::key_of(row);
        let at = format!("{path}.{key}");
        let quantum = SnapshotField::quantum(row.kind);
        if row.kind == Kind::Records {
            let sent_records = sent[&key].as_records();
            let back_records = back[&key].as_records();
            assert_eq!(back_records.len(), sent_records.len(), "{at}");
            for (index, (one, other)) in sent_records.iter().zip(back_records.iter()).enumerate() {
                wire_within_quantum(row.fields.unwrap(), one, other, &format!("{at}[{index}]"));
            }
        } else if quantum == 0.0 {
            let told = common::told_value(&back[&key]);
            assert_eq!(told, common::told_value(&sent[&key]), "{at}");
        } else {
            let off = farthest(&sent[&key], &back[&key]);
            assert!(
                off <= (quantum * 0.5) + VECTOR_ROUNDING,
                "{at} off by {off}"
            );
        }
    }
}
