//! One Row per key a record's ToDict() gives, in order; all digested unless a row says why not.

use crate::sim_math::SimMath;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Lengths and Speeds are Vec3s; Amounts a double[]; Records a list of the row's Fields records.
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
    pub const COUNT: i32 = 12;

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

/// Tables are `static`s, so rows are made by `const fn`s: `Row::new`, then `.keyed` and so on.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub name: &'static str,
    pub kind: Kind,
    /// The snapshot's key where it is not the variable's name.
    pub key: Option<&'static str>,
    /// A Records row's nested table.
    pub fields: Option<&'static [Row]>,
    pub digest: bool,
    pub why: &'static str,
}

impl Row {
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

    pub const fn keyed(self, key: &'static str) -> Row {
        Row {
            key: Some(key),
            ..self
        }
    }

    pub const fn nested(self, fields: &'static [Row]) -> Row {
        Row {
            fields: Some(fields),
            ..self
        }
    }

    pub const fn undigested(self, why: &'static str) -> Row {
        Row {
            digest: false,
            why,
            ..self
        }
    }
}

pub struct SnapshotField;

impl SnapshotField {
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

    /// The finest a field of a kind is told apart in the digest; 0 for exact.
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

    pub fn quantized(kind: Kind) -> bool {
        Self::quantum(kind) > 0.0
    }

    /// -1: a list of amounts, whose own length says.
    pub fn quanta_count(kind: Kind) -> i32 {
        match kind {
            Kind::Lengths | Kind::Speeds => 3,
            Kind::Amounts => -1,
            _ => 1,
        }
    }

    /// What the digest folds in and the wire carries.
    pub fn quanta(kind: Kind, value: f64) -> Vec<i64> {
        let unit = Self::quantum(kind);
        vec![SimMath::round_to_long(value / unit)]
    }

    pub fn quanta_vec3(kind: Kind, value: Vec3) -> Vec<i64> {
        let unit = Self::quantum(kind);
        vec![
            SimMath::round_to_long(value.x / unit),
            SimMath::round_to_long(value.y / unit),
            SimMath::round_to_long(value.z / unit),
        ]
    }

    pub fn quanta_double(kind: Kind, value: &[f64]) -> Vec<i64> {
        let unit = Self::quantum(kind);
        value
            .iter()
            .map(|amount| SimMath::round_to_long(amount / unit))
            .collect()
    }

    pub fn from_quanta(kind: Kind, whole: &[i64]) -> f64 {
        let unit = Self::quantum(kind);
        whole[0] as f64 * unit
    }

    pub fn vector_from_quanta(kind: Kind, whole: &[i64]) -> Vec3 {
        let unit = Self::quantum(kind);
        Vec3::new(
            whole[0] as f64 * unit,
            whole[1] as f64 * unit,
            whole[2] as f64 * unit,
        )
    }

    pub fn amounts_from_quanta(kind: Kind, whole: &[i64]) -> Vec<f64> {
        let unit = Self::quantum(kind);
        whole.iter().map(|quanta| *quanta as f64 * unit).collect()
    }

    pub fn key_of(row: &Row) -> String {
        row.key.unwrap_or(row.name).to_string()
    }

    pub fn digested(row: &Row) -> bool {
        row.digest
    }
}

/// Keys in `Fields` order (docs/porting.md); `Arc::ptr_eq` on one stands for `ReferenceEquals`.
pub type Snapshot = IndexMap<String, SnapValue>;

/// C#'s boxed `object`, one variant per shape the C# puts there.
#[derive(Clone, Debug, PartialEq)]
pub enum SnapValue {
    Int(i32),
    /// The match's seed and its rng's state.
    Long(i64),
    Bool(bool),
    Double(f64),
    Vec3(Vec3),
    /// Shared, as C# shares the array (BotFloors' `ReferenceEquals`).
    Amounts(Arc<Vec<f64>>),
    Ints(Arc<Vec<i32>>),
    Name(String),
    Records(Arc<Vec<Arc<Snapshot>>>),
}

impl SnapValue {
    /// C#'s `(int)` cast of a boxed field: panics where it is not one, as C# throws.
    pub fn as_i32(&self) -> i32 {
        match self {
            SnapValue::Int(value) => *value,
            other => panic!("snapshot field is not an int: {other:?}"),
        }
    }

    pub fn as_i64(&self) -> i64 {
        match self {
            SnapValue::Long(value) => *value,
            other => panic!("snapshot field is not a long: {other:?}"),
        }
    }

    pub fn as_bool(&self) -> bool {
        match self {
            SnapValue::Bool(value) => *value,
            other => panic!("snapshot field is not a bool: {other:?}"),
        }
    }

    pub fn as_f64(&self) -> f64 {
        match self {
            SnapValue::Double(value) => *value,
            other => panic!("snapshot field is not a double: {other:?}"),
        }
    }

    pub fn as_vec3(&self) -> Vec3 {
        match self {
            SnapValue::Vec3(value) => *value,
            other => panic!("snapshot field is not a Vec3: {other:?}"),
        }
    }

    /// The shared array itself.
    pub fn as_amounts(&self) -> &Arc<Vec<f64>> {
        match self {
            SnapValue::Amounts(value) => value,
            other => panic!("snapshot field is not amounts: {other:?}"),
        }
    }

    pub fn as_ints(&self) -> &Arc<Vec<i32>> {
        match self {
            SnapValue::Ints(value) => value,
            other => panic!("snapshot field is not ints: {other:?}"),
        }
    }

    pub fn as_name(&self) -> &str {
        match self {
            SnapValue::Name(value) => value,
            other => panic!("snapshot field is not a name: {other:?}"),
        }
    }

    pub fn as_records(&self) -> &Arc<Vec<Arc<Snapshot>>> {
        match self {
            SnapValue::Records(value) => value,
            other => panic!("snapshot field is not records: {other:?}"),
        }
    }
}

/// C#'s `record[key]`: panics where it has none, as C# throws.
pub fn field<'a>(record: &'a Snapshot, key: &str) -> &'a SnapValue {
    match record.get(key) {
        Some(value) => value,
        None => panic!("snapshot has no field {key:?}"),
    }
}
