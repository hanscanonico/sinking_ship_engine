//! What the sinking physics tests share (C#'s `TestData` and `Flooding`).

use std::sync::Arc;

use sim::data::{DataFiles, JsonValue, SinkingLoaders};
use sim::shared::Shared;
use sim::sinking::flood_cell::FloodCell;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::sink_timeline::EventKind;
use sim::sinking::{HitDamage, IcebergHit, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::sinking::{SinkBake, SinkFailures, SinkStepper, SinkTimeline};
use sim::{ExactMath, SimMath, Vec3};

use super::{data_root, manifest_dir};

pub const STRUCTURED: [&str; 7] = [
    "barque",
    "ferry",
    "freighter",
    "steamer",
    "titanic",
    "trawler",
    "tug",
];

pub fn root() -> String {
    data_root().to_string_lossy().into_owned()
}

pub fn fixture_root() -> String {
    manifest_dir()
        .join("tests/fixtures")
        .to_string_lossy()
        .into_owned()
}

pub fn file(relative: &str) -> Arc<JsonValue> {
    DataFiles::new(root()).file(relative).expect(relative)
}

pub fn fixture(relative: &str) -> Arc<JsonValue> {
    DataFiles::new(fixture_root())
        .file(relative)
        .expect(relative)
}

pub fn ship(name: &str) -> Arc<JsonValue> {
    file(&format!("ships/{name}.json"))
}

pub fn structure(name: &str) -> ShipStructure {
    let ship = ship(name);
    let value = ship.field("structure").unwrap_or_else(|| panic!("{name}"));
    SinkingLoaders::read_ship_structure(value, &format!("ships/{name}.json.structure")).expect(name)
}

pub fn cell(name: &str, low: Vec3, high: Vec3) -> FloodCell {
    FloodCell {
        name: name.to_string(),
        low,
        high,
        ..FloodCell::default()
    }
}

pub fn opening_of(
    name: &str,
    kind: OpeningKind,
    joins: &[&str],
    centre: Vec3,
    size: Vec3,
) -> ShipOpening {
    ShipOpening {
        name: name.to_string(),
        kind,
        joins: joins.iter().map(|join| join.to_string()).collect(),
        centre,
        size,
        ..ShipOpening::default()
    }
}

/// As Godot steps her: wall panels as f32 openings, the walls no height (C#'s same name).
pub fn structure_as_godot_steps(name: &str) -> ShipStructure {
    let mut made = structure(name);
    for mut panel in SinkFailures::panels(&made) {
        assert!(
            panel.can_fail(),
            "{} would not be compiled as an opening of hers",
            panel.name
        );
        panel.centre = as_floats(panel.centre);
        panel.size = as_floats(panel.size);
        made.openings.push(panel);
    }

    for wall in &mut made.walls {
        wall.top = wall.bottom;
    }

    made
}

fn as_floats(value: Vec3) -> Vec3 {
    Vec3::new(
        f64::from(value.x as f32),
        f64::from(value.y as f32),
        f64::from(value.z as f32),
    )
}

pub fn fixture_structure(name: &str) -> ShipStructure {
    let ship = fixture(&format!("ships/{name}.json"));
    let value = ship.field("structure").unwrap_or_else(|| panic!("{name}"));
    SinkingLoaders::read_ship_structure(value, &format!("ships/{name}.json.structure")).expect(name)
}

pub fn sea() -> SeaPhysics {
    SeaPhysics::load_default(&root()).expect("the sea")
}

pub fn held_at(seconds: f64) -> SeaPhysics {
    let mut held = sea();
    held.step_min = seconds;
    held.step_max = seconds;
    held
}

pub fn hit(name: &str) -> IcebergHit {
    let file = format!("sinking/hits/{name}.json");
    SinkingLoaders::read_iceberg_hit(&fixture(&file), &file).expect(name)
}

/// The holes' area scales a signature is baked with (R21).
pub const MARGINS: [f64; 3] = [0.9, 1.0, 1.1];

/// Over no bottom, for the test to set.
pub fn scaled(damage: &HitDamage, scale: f64) -> HitDamage {
    let mut made = HitDamage {
        jammed: damage.jammed.clone(),
        left_open: damage.left_open.clone(),
        weakened: damage.weakened.clone(),
        weakened_to: damage.weakened_to,
        ..HitDamage::default()
    };
    for opening in &damage.openings {
        let mut hole = opening.copy();
        hole.area = opening.area * scale;
        made.openings.push(hole);
    }

    made
}

pub fn uncompacted(
    structure: &Arc<ShipStructure>,
    damage: HitDamage,
    sea: &Arc<SeaPhysics>,
    cap: f64,
) -> Arc<SinkTimeline> {
    let stepper = SinkStepper::new(Arc::clone(structure), Arc::new(damage), Arc::clone(sea));
    SinkBake::new(Shared::new(stepper), Arc::clone(sea), cap, None).uncompacted()
}

/// -1 for none.
pub fn first(timeline: &SinkTimeline, kind: EventKind, named: &str) -> f64 {
    timeline
        .events
        .iter()
        .find(|happened| happened.kind == kind && happened.name == named)
        .map_or(-1.0, |happened| happened.seconds)
}

/// Along the world's up from her origin, as the sea's and the heads' heights are.
pub fn up_height(timeline: &SinkTimeline, frame: i32, point: Vec3) -> f64 {
    let r = &timeline.rotations;
    let at = frame as usize * 9;
    (r[at + 3] * point.x) + (r[at + 4] * point.y) + (r[at + 5] * point.z)
}

/// Bit 0 picks high x, bit 1 high y, bit 2 high z.
pub fn corner(low: Vec3, high: Vec3, corner: i32) -> Vec3 {
    Vec3::new(
        if corner & 1 != 0 { high.x } else { low.x },
        if corner & 2 != 0 { high.y } else { low.y },
        if corner & 4 != 0 { high.z } else { low.z },
    )
}

pub fn bottom(timeline: &SinkTimeline, frame: i32, opening: &ShipOpening) -> f64 {
    let low = opening.centre - (opening.size * 0.5);
    let high = opening.centre + (opening.size * 0.5);
    let mut lowest = f64::INFINITY;
    for at in 0..8 {
        lowest = SimMath::min(lowest, up_height(timeline, frame, corner(low, high, at)));
    }

    lowest
}

/// Infinite for never.
pub fn under(timeline: &SinkTimeline, opening: &ShipOpening) -> f64 {
    for frame in 0..timeline.count() {
        if timeline.seas[frame as usize] > bottom(timeline, frame, opening) {
            return timeline.times[frame as usize];
        }
    }

    f64::INFINITY
}

/// Infinite for never.
pub fn capsized_at(timeline: &Arc<SinkTimeline>) -> f64 {
    for frame in 0..timeline.count() {
        if OutcomeClassifier::leans_at(timeline, frame)[1].abs() > OutcomeClassifier::CAPSIZED_DEG {
            return timeline.times[frame as usize];
        }
    }

    f64::INFINITY
}

/// Degrees.
pub fn last_heel(timeline: &SinkTimeline) -> f64 {
    let last = (timeline.count() - 1) as usize;
    ExactMath::asin(timeline.rotations[(last * 9) + 7]) * 180.0 / std::f64::consts::PI
}

pub fn opening<'a>(structure: &'a ShipStructure, opening_name: &str) -> Option<&'a ShipOpening> {
    structure
        .openings
        .iter()
        .find(|opening| opening.name == opening_name)
}

/// As the Godot tests' messages write it.
pub fn times(scale: f64) -> String {
    format!("× {scale:.1}")
}
