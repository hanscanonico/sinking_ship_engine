//! How a snapshot record's fields are persisted (D5). Each record — MatchState, PlayerState,
//! PropState and SimEvent — declares Fields beside its ToDict() and FromDict(): one row per key
//! ToDict() gives, in its order, written as a Row: the variable's name and its Kind, with Key
//! where the snapshot's key is not the variable's name and Fields, the nested record's table,
//! on a Records row. A row with no variable of its own (a derived or composite field) names its
//! key. Every field is in the digest (SnapshotDigest, D4) at its kind's quantum, unless its row
//! says Digest is false and gives the reason in Why. A kind's quantum is the sim's precision
//! for it: the finest a value of that kind is told apart, 0 for one kept exactly. A field kept
//! at a quantum is its whole quanta (Quanta) to the digest and the wire alike; the wire
//! (WireCodec) maps them, and every other kind, to bytes. The Godot game writes a row as a
//! Dictionary and takes a field's value as a Variant; here a row is a Row, and Quanta and its
//! undoing are one function for each shape a value has: a number, a vector, a list of amounts.
//!
//! Ported from the C# `SnapshotField.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sim_math::SimMath;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Lengths and Speeds are Vec3s; Amounts a double[] and Ints a list of ints; Name a string; Records a list of the row's Fields records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Kind {
    #[default]
    Int = 0,
    Bool = 1,
    Length = 2,
    Lengths = 3,
    Speeds = 4,
    Angle = 5,
    Degrees = 6,
    Amount = 7,
    Amounts = 8,
    Name = 9,
    Ints = 10,
    Records = 11,
}

impl Kind {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 12;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Kind> {
        match value {
            0 => Some(Kind::Int),
            1 => Some(Kind::Bool),
            2 => Some(Kind::Length),
            3 => Some(Kind::Lengths),
            4 => Some(Kind::Speeds),
            5 => Some(Kind::Angle),
            6 => Some(Kind::Degrees),
            7 => Some(Kind::Amount),
            8 => Some(Kind::Amounts),
            9 => Some(Kind::Name),
            10 => Some(Kind::Ints),
            11 => Some(Kind::Records),
            _ => None,
        }
    }
}

/// One row of a record's Fields. Every table is a `static` of the record's
/// (`fields() -> &'static [Row]`), so a row holds its texts and its nested table as
/// `'static` references and is made by `const fn`s: `Row::new(name, kind)` is C#'s
/// `new Row(name, kind)` with its defaults, `.keyed(key)`, `.nested(fields)` and
/// `.undigested(why)` its optional arguments.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// The variable's name.
    pub name: &'static str,
    pub kind: Kind,
    /// The snapshot's key where it is not the variable's name; `None` where it is.
    pub key: Option<&'static str>,
    /// A Records row's nested record's table.
    pub fields: Option<&'static [Row]>,
    /// Whether the digest folds the field in, and why not where it does not.
    pub digest: bool,
    pub why: &'static str,
}

impl Row {
    /// C# defaults: key = null, fields = null, digest = true, why = "".
    pub const fn new(name: &'static str, kind: Kind) -> Row {
        Row {
            name,
            kind,
            key: None,
            fields: None,
            digest: true,
            why: "",
        }
    }

    /// The row with the snapshot's key where it is not the variable's name.
    pub const fn keyed(self, key: &'static str) -> Row {
        Row {
            key: Some(key),
            ..self
        }
    }

    /// The row with its nested record's table (a Records row).
    pub const fn nested(self, fields: &'static [Row]) -> Row {
        Row {
            fields: Some(fields),
            ..self
        }
    }

    /// The row left out of the digest, and why.
    pub const fn undigested(self, why: &'static str) -> Row {
        Row {
            digest: false,
            why,
            ..self
        }
    }
}

/// How a snapshot record's fields are persisted (D5). Each record — MatchState, PlayerState, PropState and SimEvent — declares Fields beside its ToDict() and FromDict(): one row per key ToDict() gives, in its order, written as a Row: the variable's name and its Kind, with Key where the snapshot's key is not the variable's name and Fields, the nested record's table, on a Records row. A row with no variable of its own (a derived or composite field) names its key. Every field is in the digest (SnapshotDigest, D4) at its kind's quantum, unless its row says Digest is false and gives the reason in Why. A kind's quantum is the sim's precision for it: the finest a value of that kind is told apart, 0 for one kept exactly. A field kept at a quantum is its whole quanta (Quanta) to the digest and the wire alike; the wire (WireCodec) maps them, and every other kind, to bytes. The Godot game writes a row as a Dictionary and takes a field's value as a Variant; here a row is a Row, and Quanta and its undoing are one function for each shape a value has: a number, a vector, a list of amounts.
pub struct SnapshotField;

impl SnapshotField {
    /// How many kinds of field there are.
    pub const KIND_COUNT: i32 = 12;

    /// 1 mm.
    pub const LENGTH_QUANTUM: f64 = 0.001;

    /// 1 cm/s.
    pub const SPEED_QUANTUM: f64 = 0.01;

    /// 0.01°, in radians.
    pub const ANGLE_QUANTUM: f64 = SimMath::TAU / 36000.0;

    /// 0.01°.
    pub const DEGREES_QUANTUM: f64 = 0.01;

    /// Stamina, cold and breath seconds and a railing's hits left.
    pub const AMOUNT_QUANTUM: f64 = 0.001;

    /// The finest a field of a kind is told apart; 0 for one kept exactly.
    pub fn quantum(kind: Kind) -> f64 {
        match kind {
            Kind::Length | Kind::Lengths => Self::LENGTH_QUANTUM,
            Kind::Speeds => Self::SPEED_QUANTUM,
            Kind::Angle => Self::ANGLE_QUANTUM,
            Kind::Degrees => Self::DEGREES_QUANTUM,
            Kind::Amount | Kind::Amounts => Self::AMOUNT_QUANTUM,
            _ => 0.0,
        }
    }

    /// Whether a field of a kind is kept at a quantum, as whole quanta (Quanta), rather than exactly.
    pub fn quantized(kind: Kind) -> bool {
        Self::quantum(kind) > 0.0
    }

    /// How many quanta a field of a quantized kind comes to: 1 for a number, 3 for a vector, -1 for a list of amounts, whose own length says.
    pub fn quanta_count(kind: Kind) -> i32 {
        match kind {
            Kind::Lengths | Kind::Speeds => 3,
            Kind::Amounts => -1,
            _ => 1,
        }
    }

    /// A number, a field of a quantized kind, as whole quanta — what the digest folds in and the wire carries.
    pub fn quanta(kind: Kind, value: f64) -> Vec<i64> {
        let unit = Self::quantum(kind);
        vec![SimMath::round_to_long(value / unit)]
    }

    /// A vector, a field of a quantized kind, as whole quanta: its x, y and z.
    pub fn quanta_vec3(kind: Kind, value: Vec3) -> Vec<i64> {
        let unit = Self::quantum(kind);
        vec![
            SimMath::round_to_long(value.x / unit),
            SimMath::round_to_long(value.y / unit),
            SimMath::round_to_long(value.z / unit),
        ]
    }

    /// A list of amounts, a field of a quantized kind, as whole quanta: each amount.
    pub fn quanta_double(kind: Kind, value: &[f64]) -> Vec<i64> {
        let unit = Self::quantum(kind);
        value
            .iter()
            .map(|amount| SimMath::round_to_long(amount / unit))
            .collect()
    }

    /// The number of a quantized kind that whole quanta make: Quanta, undone.
    pub fn from_quanta(kind: Kind, whole: &[i64]) -> f64 {
        let unit = Self::quantum(kind);
        whole[0] as f64 * unit
    }

    /// The vector of a quantized kind that whole quanta make: Quanta, undone.
    pub fn vector_from_quanta(kind: Kind, whole: &[i64]) -> Vec3 {
        let unit = Self::quantum(kind);
        Vec3::new(
            whole[0] as f64 * unit,
            whole[1] as f64 * unit,
            whole[2] as f64 * unit,
        )
    }

    /// The amounts of a quantized kind that whole quanta make: Quanta, undone.
    pub fn amounts_from_quanta(kind: Kind, whole: &[i64]) -> Vec<f64> {
        let unit = Self::quantum(kind);
        whole.iter().map(|quanta| *quanta as f64 * unit).collect()
    }

    /// The snapshot key of a row: its Key, else its variable's name.
    pub fn key_of(row: &Row) -> String {
        row.key.unwrap_or(row.name).to_string()
    }

    /// Whether the digest folds in a row's field.
    pub fn digested(row: &Row) -> bool {
        row.digest
    }
}

/// A snapshot record (C#'s `Dictionary<string, object>`): its keys in its `Fields` order
/// (docs/porting.md, "A snapshot is a Dictionary"). Shared as `Arc<Snapshot>` once made:
/// the runner hands the same one to every seat, and a bot keeps it by reference
/// (`Arc::ptr_eq` is C#'s `ReferenceEquals` on a snapshot).
pub type Snapshot = IndexMap<String, SnapValue>;

/// One value of a snapshot (C#'s boxed `object`), one variant a shape the C# puts there.
#[derive(Clone, Debug, PartialEq)]
pub enum SnapValue {
    /// A whole number, an enum's number or a tick (C# `int`).
    Int(i32),
    /// The match's seed and its rng's state (C# `long`).
    Long(i64),
    Bool(bool),
    /// A number kept as it is (C# `double`): an angle, an amount, a length.
    Double(f64),
    /// A point or a speed (C# `Vec3`).
    Vec3(Vec3),
    /// Amounts (C# `double[]`); shared, as C# shares the array (BotFloors' `ReferenceEquals`).
    Amounts(Arc<Vec<f64>>),
    /// Ints (C# `List<int>`).
    Ints(Arc<Vec<i32>>),
    /// A name (C# `string`).
    Name(String),
    /// Records (C# `List<Dictionary<string, object>>`), each shared.
    Records(Arc<Vec<Arc<Snapshot>>>),
}

impl SnapValue {
    /// The value as C#'s `(int)` cast of a boxed field: panics where it is not one, as C#
    /// throws.
    pub fn as_i32(&self) -> i32 {
        match self {
            SnapValue::Int(value) => *value,
            other => panic!("snapshot field is not an int: {other:?}"),
        }
    }

    /// The value as C#'s `(long)` cast.
    pub fn as_i64(&self) -> i64 {
        match self {
            SnapValue::Long(value) => *value,
            other => panic!("snapshot field is not a long: {other:?}"),
        }
    }

    /// The value as C#'s `(bool)` cast.
    pub fn as_bool(&self) -> bool {
        match self {
            SnapValue::Bool(value) => *value,
            other => panic!("snapshot field is not a bool: {other:?}"),
        }
    }

    /// The value as C#'s `(double)` cast.
    pub fn as_f64(&self) -> f64 {
        match self {
            SnapValue::Double(value) => *value,
            other => panic!("snapshot field is not a double: {other:?}"),
        }
    }

    /// The value as C#'s `(Vec3)` cast.
    pub fn as_vec3(&self) -> Vec3 {
        match self {
            SnapValue::Vec3(value) => *value,
            other => panic!("snapshot field is not a Vec3: {other:?}"),
        }
    }

    /// The value as C#'s `(double[])` cast: the shared array itself.
    pub fn as_amounts(&self) -> &Arc<Vec<f64>> {
        match self {
            SnapValue::Amounts(value) => value,
            other => panic!("snapshot field is not amounts: {other:?}"),
        }
    }

    /// The value as C#'s `(List<int>)` cast.
    pub fn as_ints(&self) -> &Arc<Vec<i32>> {
        match self {
            SnapValue::Ints(value) => value,
            other => panic!("snapshot field is not ints: {other:?}"),
        }
    }

    /// The value as C#'s `(string)` cast.
    pub fn as_name(&self) -> &str {
        match self {
            SnapValue::Name(value) => value,
            other => panic!("snapshot field is not a name: {other:?}"),
        }
    }

    /// The value as C#'s `(List<Dictionary<string, object>>)` cast.
    pub fn as_records(&self) -> &Arc<Vec<Arc<Snapshot>>> {
        match self {
            SnapValue::Records(value) => value,
            other => panic!("snapshot field is not records: {other:?}"),
        }
    }
}

/// A record's field by its key, as C#'s `record[key]`: panics where it has none, as C#
/// throws a KeyNotFoundException.
pub fn field<'a>(record: &'a Snapshot, key: &str) -> &'a SnapValue {
    match record.get(key) {
        Some(value) => value,
        None => panic!("snapshot has no field {key:?}"),
    }
}
