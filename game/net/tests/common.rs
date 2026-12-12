//! What the net tests share: the C# `TestData` parts they read, over the game's data or, for
//! a test held to a number the reference pinned, its data as frozen (ADR 0117).

#![allow(dead_code, reason = "each test takes its own part of what they share")]

use sim::brawl_rules::BrawlRules;
use sim::data::{DataFiles, ShipLoaders};
use sim::match_config::MatchConfig;
use sim::prop_kinds::PropKinds;
use sim::ship_layout::ShipLayout;
use sim::sink_event::{EventKind, SinkEvent};
use sim::sink_keyframe::SinkKeyframe;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::Arc;

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The game's data folder.
pub fn data_root() -> String {
    manifest_dir()
        .join("../../data")
        .to_string_lossy()
        .into_owned()
}

/// The Unity port's `Data/` as the sim's tests froze it (ADR 0117).
pub fn reference_root() -> String {
    manifest_dir()
        .join("../sim/tests/fixtures/reference")
        .to_string_lossy()
        .into_owned()
}

/// TestData.Layout: a ship's layout, whole and loaded anew, her props handed the data's kinds.
pub fn layout(root: &str, name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(root).expect("the kinds"));
    let relative = format!("ships/{name}.json");
    let value = DataFiles::new(root).file(&relative).expect(&relative);
    let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// TestData.Calm: a ship that never moves.
pub fn calm() -> SinkScenario {
    SinkScenario {
        keyframes: vec![SinkKeyframe::default()],
        ..SinkScenario::default()
    }
}

/// TestData.Config: a match on a layout on a calm sea, as the data at a root has it.
pub fn config(root: &str, seats: i32, seed: i64, layout: ShipLayout) -> MatchConfig {
    config_with(root, seats, seed, layout, rules(root))
}

/// TestData.Config with the brawl's rules given.
pub fn config_with(
    root: &str,
    seats: i32,
    seed: i64,
    layout: ShipLayout,
    rules: BrawlRules,
) -> MatchConfig {
    MatchConfig::new(
        root,
        seed,
        seats,
        Arc::new(rules),
        Arc::new(layout),
        Arc::new(calm()),
        0,
    )
}

/// TestData.Rules: the brawl's rules, loaded anew.
pub fn rules(root: &str) -> BrawlRules {
    BrawlRules::load_default(root).expect("the brawl's rules")
}

/// TestData.Collapse: the platforms of a name collapsing at some seconds, a warning ahead.
pub fn collapse(at: f64, platform: &str, warning: f64) -> SinkEvent {
    SinkEvent {
        kind: EventKind::Collapse,
        at,
        platform: platform.to_string(),
        warning,
        ..Default::default()
    }
}

/// A snapshot record told whole: its keys in their order, every number to the bit, an int
/// and a long told apart (C#'s `SnapshotText.Told`).
pub fn told(record: &Snapshot) -> String {
    let mut text = String::new();
    tell_record(&mut text, record);
    text
}

/// A snapshot value told whole, as `told` tells a record's.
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

fn bits(number: f64) -> String {
    format!("{:016x}", number.to_bits())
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
            let joined: Vec<String> = whole.iter().map(i32::to_string).collect();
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
            let (x, y, z) = (bits(vector.x), bits(vector.y), bits(vector.z));
            write!(text, "({x},{y},{z})").unwrap();
        }
        SnapValue::Double(number) => text.push_str(&bits(*number)),
        SnapValue::Int(number) => write!(text, "int {number}").unwrap(),
        SnapValue::Long(number) => write!(text, "long {number}").unwrap(),
        SnapValue::Bool(flag) => text.push_str(if *flag { "true" } else { "false" }),
        SnapValue::Name(name) => write!(text, "\"{name}\"").unwrap(),
    }
}
