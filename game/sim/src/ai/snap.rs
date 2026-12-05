//! A snapshot record's values as the bots read them: the C#'s casts of a
//! `Dictionary<string, object>`'s values (`(int)me["surface"]`, `(Vec3)me["pos"]`, ...). A key
//! missing, or holding another shape, is the C#'s cast failing: a panic naming the key.

use crate::snapshot_field::{SnapValue, Snapshot};
use crate::vec3::Vec3;
use std::sync::Arc;

fn value<'a>(record: &'a Snapshot, key: &str) -> &'a SnapValue {
    record
        .get(key)
        .unwrap_or_else(|| panic!("a snapshot record has no {key}"))
}

fn wrong(key: &str, found: &SnapValue) -> ! {
    panic!("a snapshot record's {key} is {found:?}")
}

/// `(int)record[key]`.
pub(crate) fn int(record: &Snapshot, key: &str) -> i32 {
    match value(record, key) {
        SnapValue::Int(found) => *found,
        found => wrong(key, found),
    }
}

/// `(bool)record[key]`.
pub(crate) fn flag(record: &Snapshot, key: &str) -> bool {
    match value(record, key) {
        SnapValue::Bool(found) => *found,
        found => wrong(key, found),
    }
}

/// `(double)record[key]`.
pub(crate) fn double(record: &Snapshot, key: &str) -> f64 {
    match value(record, key) {
        SnapValue::Double(found) => *found,
        found => wrong(key, found),
    }
}

/// `(Vec3)record[key]`.
pub(crate) fn vec3(record: &Snapshot, key: &str) -> Vec3 {
    match value(record, key) {
        SnapValue::Vec3(found) => *found,
        found => wrong(key, found),
    }
}

/// `(string)record[key]`.
pub(crate) fn name<'a>(record: &'a Snapshot, key: &str) -> &'a str {
    match value(record, key) {
        SnapValue::Name(found) => found,
        found => wrong(key, found),
    }
}

/// `(List<int>)record[key]`.
pub(crate) fn ints<'a>(record: &'a Snapshot, key: &str) -> &'a Arc<Vec<i32>> {
    match value(record, key) {
        SnapValue::Ints(found) => found,
        found => wrong(key, found),
    }
}

/// `(double[])record[key]`.
pub(crate) fn amounts<'a>(record: &'a Snapshot, key: &str) -> &'a Arc<Vec<f64>> {
    match value(record, key) {
        SnapValue::Amounts(found) => found,
        found => wrong(key, found),
    }
}

/// `(List<Dictionary<string, object>>)record[key]`.
pub(crate) fn records<'a>(record: &'a Snapshot, key: &str) -> &'a Arc<Vec<Arc<Snapshot>>> {
    match value(record, key) {
        SnapValue::Records(found) => found,
        found => wrong(key, found),
    }
}
