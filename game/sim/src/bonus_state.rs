//! A bonus lying in the match: which of the plan's bonuses it is (BonusPlan), its kind and where
//! it lies until taken or lost to the sea — at a spot of her rooms, loose at a point on a piece
//! of her, or afloat (ADR 0105). Every field is in the snapshot.

use crate::ship_layout::ShipLayout;
use crate::snapshot_field;
use crate::snapshot_field::field;
use crate::snapshot_field::Kind;
use crate::snapshot_field::Row;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
use crate::vec3::Vec3;

/// What ToDict() carries, one row per key in its order (SnapshotField).
pub(crate) static BONUS_FIELDS: [Row; 7] = [
    Row::new("planned", Kind::Int),
    Row::new("kind", Kind::Int),
    Row::new("spot", Kind::Int),
    Row::new("id", Kind::Int),
    Row::new("piece", Kind::Int),
    Row::new("pos", Kind::Lengths),
    Row::new("afloat", Kind::Bool),
];

/// A bonus lying in the match: which of the plan's bonuses it is (BonusPlan), its kind and where
/// it lies. At a spot it never moves; loose on a deck it lies where it fell; afloat it rides the
/// water and drifts with it. Every field is in the snapshot.
#[derive(Clone, Debug)]
pub struct BonusState {
    /// Its index in the match's bonus plan; -1 for one put aboard by hand, or come loose.
    pub planned: i32,
    /// Its kind, by its index in the bonus rules' kinds (BonusRules.kinds).
    pub kind: i32,
    /// Where it lies, by its index in ShipLayout.bonus_spots; -1 for one loose at `pos`.
    pub spot: i32,
    /// What tells it from every other bonus of the match (MatchState.bonus_ids): what a bot
    /// goes for; -1 for one put aboard by hand without one.
    pub id: i32,
    /// The piece of her it lies on, or floats by (Pieces), and where, in her space (ship-local,
    /// on her decks' frame): its foot. At a spot, the spot's point.
    pub piece: i32,
    pub pos: Vec3,
    /// Riding the water rather than lying on a floor: what a swimmer reaches.
    pub afloat: bool,
}

impl BonusState {
    /// What ToDict() carries, one row per key in its order (SnapshotField).
    /// C#: `static readonly IReadOnlyList<SnapshotField.Row> Fields`.
    pub fn fields() -> &'static [snapshot_field::Row] {
        &BONUS_FIELDS
    }

    /// A bonus at a spot, on the whole ship (piece 0), with no id.
    /// C# defaults: planIndex = -1, kindIndex = 0, spotIndex = 0.
    pub fn new(plan_index: i32, kind_index: i32, spot_index: i32) -> Self {
        BonusState {
            planned: plan_index,
            kind: kind_index,
            spot: spot_index,
            id: -1,
            piece: 0,
            pos: Vec3::ZERO,
            afloat: false,
        }
    }

    /// A bonus loose at a point of a piece of her, lying there or afloat.
    pub fn loose(kind: i32, id: i32, piece: i32, pos: Vec3, afloat: bool) -> Self {
        BonusState {
            planned: -1,
            kind,
            spot: -1,
            id,
            piece,
            pos,
            afloat,
        }
    }

    /// Where it lies in her space: its spot's point, or its own.
    pub fn point(&self, layout: &ShipLayout) -> Vec3 {
        Self::point_at(self.spot, self.pos, layout)
    }

    /// Where the bonus of a snapshot's entry lies in her space (Point): for a reader of the
    /// snapshot — a view, a sound, a bot. None for a spot she has not.
    pub fn point_of(entry: &Snapshot, layout: &ShipLayout) -> Option<Vec3> {
        let spot = field(entry, "spot").as_i32();
        if spot < 0 {
            return Some(field(entry, "pos").as_vec3());
        }

        layout.bonus_spots.get(spot as usize).map(|at| at.point)
    }

    fn point_at(spot: i32, pos: Vec3, layout: &ShipLayout) -> Vec3 {
        if spot >= 0 {
            layout.bonus_spots[spot as usize].point
        } else {
            pos
        }
    }

    pub fn from_dict(entry: &Snapshot) -> BonusState {
        BonusState {
            planned: field(entry, "planned").as_i32(),
            kind: field(entry, "kind").as_i32(),
            spot: field(entry, "spot").as_i32(),
            id: field(entry, "id").as_i32(),
            piece: field(entry, "piece").as_i32(),
            pos: field(entry, "pos").as_vec3(),
            afloat: field(entry, "afloat").as_bool(),
        }
    }

    pub fn to_dict(&self) -> Snapshot {
        let mut entry = Snapshot::with_capacity(BONUS_FIELDS.len());
        entry.insert("planned".into(), SnapValue::Int(self.planned));
        entry.insert("kind".into(), SnapValue::Int(self.kind));
        entry.insert("spot".into(), SnapValue::Int(self.spot));
        entry.insert("id".into(), SnapValue::Int(self.id));
        entry.insert("piece".into(), SnapValue::Int(self.piece));
        entry.insert("pos".into(), SnapValue::Vec3(self.pos));
        entry.insert("afloat".into(), SnapValue::Bool(self.afloat));
        entry
    }
}
