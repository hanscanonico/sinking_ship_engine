//! The C#'s casts of a snapshot record's values; a key missing or misshapen panics, naming it.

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

pub(crate) fn int(record: &Snapshot, key: &str) -> i32 {
    match value(record, key) {
        SnapValue::Int(found) => *found,
        found => wrong(key, found),
    }
}

pub(crate) fn flag(record: &Snapshot, key: &str) -> bool {
    match value(record, key) {
        SnapValue::Bool(found) => *found,
        found => wrong(key, found),
    }
}

pub(crate) fn double(record: &Snapshot, key: &str) -> f64 {
    match value(record, key) {
        SnapValue::Double(found) => *found,
        found => wrong(key, found),
    }
}

pub(crate) fn vec3(record: &Snapshot, key: &str) -> Vec3 {
    match value(record, key) {
        SnapValue::Vec3(found) => *found,
        found => wrong(key, found),
    }
}

/// `Surfaces::NONE` on another piece than the bot's floors': its surfaces are in its own frame.
pub(crate) fn surface_on(record: &Snapshot, piece: i32) -> i32 {
    if int(record, "piece") == piece {
        int(record, "surface")
    } else {
        crate::surfaces::Surfaces::NONE
    }
}

pub(crate) fn ints<'a>(record: &'a Snapshot, key: &str) -> &'a Arc<Vec<i32>> {
    match value(record, key) {
        SnapValue::Ints(found) => found,
        found => wrong(key, found),
    }
}

pub(crate) fn records<'a>(record: &'a Snapshot, key: &str) -> &'a Arc<Vec<Arc<Snapshot>>> {
    match value(record, key) {
        SnapValue::Records(found) => found,
        found => wrong(key, found),
    }
}
