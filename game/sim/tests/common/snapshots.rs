//! The match's snapshot helpers (P4): C#'s `Snapshots` and `SnapshotText`.

use sim::sim_text::SimText;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::fmt::Write;
use std::sync::Arc;

/// A double's bits in sixteen hexadecimal digits.
fn bits(number: f64) -> String {
    format!("{:016x}", number.to_bits())
}

/// A snapshot record told whole, for a test to compare or hash: its keys in their order,
/// every number to the bit, an int and a long told apart (C#'s `SnapshotText.Told`).
pub fn told(record: &Snapshot) -> String {
    let mut text = String::new();
    tell_record(&mut text, record);
    text
}

/// A snapshot value told whole (C#'s `SnapshotText.Told` of a field).
pub fn told_value(value: &SnapValue) -> String {
    let mut text = String::new();
    tell(&mut text, value);
    text
}

fn tell_record(text: &mut String, record: &Snapshot) {
    text.push('{');
    for (key, value) in record {
        text.push_str(key);
        text.push(':');
        tell(text, value);
        text.push(',');
    }

    text.push('}');
}

fn tell(text: &mut String, value: &SnapValue) {
    match value {
        SnapValue::Records(records) => {
            text.push('[');
            for record in records.iter() {
                tell_record(text, record);
                text.push(',');
            }

            text.push(']');
        }
        SnapValue::Ints(whole) => {
            let joined: Vec<String> = whole.iter().map(|number| number.to_string()).collect();
            write!(text, "ints[{}]", joined.join(",")).unwrap();
        }
        SnapValue::Amounts(amounts) => {
            text.push_str("amounts[");
            for amount in amounts.iter() {
                text.push_str(&bits(*amount));
                text.push(',');
            }

            text.push(']');
        }
        SnapValue::Vec3(vector) => {
            write!(
                text,
                "({},{},{})",
                bits(vector.x),
                bits(vector.y),
                bits(vector.z)
            )
            .unwrap();
        }
        SnapValue::Double(number) => text.push_str(&bits(*number)),
        SnapValue::Int(number) => write!(text, "int {number}").unwrap(),
        SnapValue::Long(number) => write!(text, "long {number}").unwrap(),
        SnapValue::Bool(flag) => text.push_str(if *flag { "true" } else { "false" }),
        SnapValue::Name(name) => write!(text, "\"{name}\"").unwrap(),
    }
}

/// Whether two snapshots are the same through and through.
pub fn same(one: &Snapshot, other: &Snapshot) -> bool {
    differs(one, other).is_empty()
}

/// Where two snapshots first differ, in words; empty where they are the same.
pub fn differs(one: &Snapshot, other: &Snapshot) -> String {
    differs_at(one, other, "")
}

/// A snapshot with no events: what a match continued from one shows before it steps.
pub fn without_events(snapshot: &Snapshot) -> Snapshot {
    let mut copy = snapshot.clone();
    copy.insert("events".into(), SnapValue::Records(Arc::new(Vec::new())));
    copy
}

/// A snapshot copied through and through — its seats, props, bonuses and events each their
/// own (GDScript's duplicate(true)): one a test may change without touching the match's.
pub fn deep(snapshot: &Snapshot) -> Snapshot {
    let mut copy = Snapshot::new();
    for (key, value) in snapshot {
        let copied = match value {
            SnapValue::Records(entries) => SnapValue::Records(Arc::new(
                entries.iter().map(|entry| Arc::new(deep(entry))).collect(),
            )),
            SnapValue::Ints(numbers) => SnapValue::Ints(Arc::new(numbers.to_vec())),
            SnapValue::Amounts(amounts) => SnapValue::Amounts(Arc::new(amounts.to_vec())),
            other => other.clone(),
        };
        copy.insert(key.clone(), copied);
    }

    copy
}

/// A snapshot's seats.
pub fn seats(snapshot: &Snapshot) -> Arc<Vec<Arc<Snapshot>>> {
    snapshot["seats"].as_records().clone()
}

/// A snapshot's last tick's events.
pub fn events(snapshot: &Snapshot) -> Arc<Vec<Arc<Snapshot>>> {
    snapshot["events"].as_records().clone()
}

fn differs_at(one: &Snapshot, other: &Snapshot, at: &str) -> String {
    if one.len() != other.len() {
        return format!("{at}: {} keys, not {}", one.len(), other.len());
    }

    for (key, value) in one {
        let Some(theirs) = other.get(key) else {
            return format!("{at}.{key}: missing");
        };
        let differs = differs_value(value, theirs, &format!("{at}.{key}"));
        if !differs.is_empty() {
            return differs;
        }
    }

    String::new()
}

fn differs_value(one: &SnapValue, other: &SnapValue, at: &str) -> String {
    match (one, other) {
        (SnapValue::Records(records), SnapValue::Records(others)) => {
            if others.len() != records.len() {
                return format!("{at}: another list");
            }

            for (index, (mine, theirs)) in records.iter().zip(others.iter()).enumerate() {
                let differs = differs_at(mine, theirs, &format!("{at}[{index}]"));
                if !differs.is_empty() {
                    return differs;
                }
            }

            String::new()
        }
        (SnapValue::Records(_), _) | (SnapValue::Ints(_), _) | (SnapValue::Amounts(_), _)
            if std::mem::discriminant(one) != std::mem::discriminant(other) =>
        {
            format!("{at}: another list")
        }
        (SnapValue::Ints(ints), SnapValue::Ints(others)) => {
            if others.len() != ints.len() {
                return format!("{at}: another list");
            }

            for (index, (mine, theirs)) in ints.iter().zip(others.iter()).enumerate() {
                if mine != theirs {
                    return format!("{at}[{index}]: {mine}, not {theirs}");
                }
            }

            String::new()
        }
        (SnapValue::Amounts(amounts), SnapValue::Amounts(others)) => {
            if others.len() != amounts.len() {
                return format!("{at}: another list");
            }

            for (index, (mine, theirs)) in amounts.iter().zip(others.iter()).enumerate() {
                // C#'s double.Equals: NaN equals NaN, 0 equals -0.
                if !(mine == theirs || (mine.is_nan() && theirs.is_nan())) {
                    return format!(
                        "{at}[{index}]: {}, not {}",
                        SimText::round_trip(*mine),
                        SimText::round_trip(*theirs)
                    );
                }
            }

            String::new()
        }
        _ => {
            if equal(one, other) {
                String::new()
            } else {
                format!("{at}: {}, not {}", told_plain(one), told_plain(other))
            }
        }
    }
}

/// C#'s `object.Equals` of two boxed fields: a double's NaN equals itself.
fn equal(one: &SnapValue, other: &SnapValue) -> bool {
    match (one, other) {
        (SnapValue::Double(a), SnapValue::Double(b)) => a == b || (a.is_nan() && b.is_nan()),
        (SnapValue::Vec3(a), SnapValue::Vec3(b)) => {
            let same = |x: f64, y: f64| x == y || (x.is_nan() && y.is_nan());
            same(a.x, b.x) && same(a.y, b.y) && same(a.z, b.z)
        }
        _ => one == other,
    }
}

fn told_plain(value: &SnapValue) -> String {
    match value {
        SnapValue::Double(number) => SimText::round_trip(*number),
        SnapValue::Int(number) => number.to_string(),
        SnapValue::Long(number) => number.to_string(),
        SnapValue::Bool(flag) => if *flag { "True" } else { "False" }.to_string(),
        SnapValue::Name(name) => name.clone(),
        SnapValue::Vec3(vector) => vector.to_string(),
        other => format!("{other:?}"),
    }
}
