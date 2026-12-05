//! A bonus aboard (#307), as the match has it: which of the plan's bonuses it is (BonusPlan),
//! its kind and the spot it lies at. It never moves: it lies at its spot until it is taken, or
//! lost to the sea (#311). Every field is in the snapshot (D5).
//!
//! Ported from the C# `BonusState.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::snapshot_field;
use crate::snapshot_field::Snapshot;
use crate::snapshot_field::SnapshotField;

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
        todo!()
    }

    /// C# defaults: planIndex = -1, kindIndex = 0, spotIndex = 0.
    pub fn new(plan_index: i32, kind_index: i32, spot_index: i32) -> Self {
        todo!()
    }

    pub fn from_dict(entry: &Snapshot) -> BonusState {
        todo!()
    }

    pub fn to_dict(&self) -> Snapshot {
        todo!()
    }
}
