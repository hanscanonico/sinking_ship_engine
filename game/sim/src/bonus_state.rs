//! A bonus aboard (#307), as the match has it: which of the plan's bonuses it is (BonusPlan),
//! its kind and the spot it lies at. It never moves: it lies at its spot until it is taken, or
//! lost to the sea (#311). Every field is in the snapshot (D5).
//!
//! Ported from the C# `BonusState.cs`.

use crate::snapshot_field;
use crate::snapshot_field::field;
use crate::snapshot_field::Kind;
use crate::snapshot_field::Row;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;

/// What ToDict() carries, one row per key in its order (SnapshotField).
pub(crate) static BONUS_FIELDS: [Row; 3] = [
    Row::new("planned", Kind::Int),
    Row::new("kind", Kind::Int),
    Row::new("spot", Kind::Int),
];

/// A bonus aboard (#307), as the match has it: which of the plan's bonuses it is (BonusPlan), its kind and the spot it lies at. It never moves: it lies at its spot until it is taken, or lost to the sea (#311). Every field is in the snapshot (D5).
#[derive(Clone, Debug)]
pub struct BonusState {
    /// Its index in the match's bonus plan; -1 for one put aboard by hand.
    pub planned: i32,
    /// Its kind, by its index in the bonus rules' kinds (BonusRules.kinds).
    pub kind: i32,
    /// Where it lies, by its index in ShipLayout.bonus_spots.
    pub spot: i32,
}

impl BonusState {
    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        &BONUS_FIELDS
    }

    /// C# defaults: planIndex = -1, kindIndex = 0, spotIndex = 0.
    pub fn new(plan_index: i32, kind_index: i32, spot_index: i32) -> Self {
        BonusState {
            planned: plan_index,
            kind: kind_index,
            spot: spot_index,
        }
    }

    pub fn from_dict(entry: &Snapshot) -> BonusState {
        BonusState::new(
            field(entry, "planned").as_i32(),
            field(entry, "kind").as_i32(),
            field(entry, "spot").as_i32(),
        )
    }

    pub fn to_dict(&self) -> Snapshot {
        let mut entry = Snapshot::with_capacity(3);
        entry.insert("planned".into(), SnapValue::Int(self.planned));
        entry.insert("kind".into(), SnapValue::Int(self.kind));
        entry.insert("spot".into(), SnapValue::Int(self.spot));
        entry
    }
}
