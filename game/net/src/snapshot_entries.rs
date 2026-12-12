//! A snapshot's entries compared as GDScript's == compares two dictionaries (the Unity port's
//! `SnapshotEntries`): the same keys holding equal values — a number, a flag, a vector by its
//! components, a list item for item — whether or not they are one object.

use sim::snapshot_field::{SnapValue, Snapshot};
use std::sync::Arc;

pub struct SnapshotEntries;

impl SnapshotEntries {
    /// Two records, `None` C#'s null; one record is the same as itself (C#'s `ReferenceEquals`).
    pub fn same(a: Option<&Snapshot>, b: Option<&Snapshot>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => {
                if std::ptr::eq(a, b) {
                    return true;
                }

                if a.len() != b.len() {
                    return false;
                }

                a.iter().all(|(key, value)| {
                    b.get(key)
                        .is_some_and(|other| Self::same_value(Some(value), Some(other)))
                })
            }
            (None, None) => true,
            _ => false,
        }
    }

    /// Two lists of entries, entry for entry.
    pub fn same_list(
        a: &[Arc<Snapshot>],
        from_a: usize,
        b: &[Arc<Snapshot>],
        from_b: usize,
        count: usize,
    ) -> bool {
        (0..count).all(|index| Self::same(Some(&a[from_a + index]), Some(&b[from_b + index])))
    }

    /// Two values, `None` C#'s null. Of two numbers, C#'s `Equals`: two NaNs are one.
    pub fn same_value(a: Option<&SnapValue>, b: Option<&SnapValue>) -> bool {
        let (a, b) = match (a, b) {
            (None, None) => return true,
            (Some(a), Some(b)) => (a, b),
            _ => return false,
        };
        if std::ptr::eq(a, b) {
            return true;
        }

        match (a, b) {
            (SnapValue::Records(records), SnapValue::Records(others)) => {
                Arc::ptr_eq(records, others)
                    || (others.len() == records.len()
                        && Self::same_list(records, 0, others, 0, records.len()))
            }
            (SnapValue::Ints(ints), SnapValue::Ints(others)) => {
                Arc::ptr_eq(ints, others) || ints == others
            }
            (SnapValue::Amounts(amounts), SnapValue::Amounts(those)) => {
                Arc::ptr_eq(amounts, those) || Self::same_amounts(amounts, those)
            }
            (SnapValue::Double(one), SnapValue::Double(other)) => {
                one == other || (one.is_nan() && other.is_nan())
            }
            (SnapValue::Int(one), SnapValue::Int(other)) => one == other,
            (SnapValue::Long(one), SnapValue::Long(other)) => one == other,
            (SnapValue::Bool(one), SnapValue::Bool(other)) => one == other,
            (SnapValue::Vec3(one), SnapValue::Vec3(other)) => one == other,
            (SnapValue::Name(one), SnapValue::Name(other)) => one == other,
            _ => false,
        }
    }

    /// Two lists of amounts, number for number, as Godot compares packed arrays.
    pub fn same_amounts(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(one, other)| one == other)
    }
}
