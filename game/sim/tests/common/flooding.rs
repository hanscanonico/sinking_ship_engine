//! What work package P1's tests share (C#'s `TestData` for the sinking's physics): her
//! structure as the sim loads it, the sea's constants and the fixtures.

use std::sync::Arc;

use sim::data::{DataFiles, JsonValue, SinkingLoaders};
use sim::shared::Shared;
use sim::sinking::ship_opening::ShipOpening;
use sim::sinking::sink_timeline::EventKind;
use sim::sinking::{HitDamage, IcebergHit, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::sinking::{SinkBake, SinkFailures, SinkStepper, SinkTimeline};
use sim::{ExactMath, SimMath, Vec3};

use super::{data_root, manifest_dir};

/// The ships with a structure (C#'s `TestData.Structured`).
pub const STRUCTURED: [&str; 8] = [
    "barque",
    "ferry",
    "freighter",
    "small_titanic",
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

/// A file of `data/`, parsed.
pub fn file(relative: &str) -> Arc<JsonValue> {
    DataFiles::new(root()).file(relative).expect(relative)
}

/// A file of `tests/fixtures/`, parsed.
pub fn fixture(relative: &str) -> Arc<JsonValue> {
    DataFiles::new(fixture_root())
        .file(relative)
        .expect(relative)
}

pub fn ship(name: &str) -> Arc<JsonValue> {
    file(&format!("ships/{name}.json"))
}

/// Her structure as the sim loads it.
pub fn structure(name: &str) -> ShipStructure {
    let ship = ship(name);
    let value = ship.field("structure").unwrap_or_else(|| panic!("{name}"));
    SinkingLoaders::read_ship_structure(value, &format!("ships/{name}.json.structure")).expect(name)
}

/// Her structure as the Godot game steps her (C#'s `TestData.StructureAsGodotSteps`): her
/// walls' panels among her openings, held as 32-bit floats, and the walls themselves no height.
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

/// A fixture ship's structure.
pub fn fixture_structure(name: &str) -> ShipStructure {
    let ship = fixture(&format!("ships/{name}.json"));
    let value = ship.field("structure").unwrap_or_else(|| panic!("{name}"));
    SinkingLoaders::read_ship_structure(value, &format!("ships/{name}.json.structure")).expect(name)
}

pub fn sea() -> SeaPhysics {
    SeaPhysics::load_default(&root()).expect("the sea")
}

/// The sea with every step as long as seconds.
pub fn held_at(seconds: f64) -> SeaPhysics {
    let mut held = sea();
    held.step_min = seconds;
    held.step_max = seconds;
    held
}

/// A fixture hit (`tests/fixtures/sinking/hits/NAME.json`).
pub fn hit(name: &str) -> IcebergHit {
    let file = format!("sinking/hits/{name}.json");
    SinkingLoaders::read_iceberg_hit(&fixture(&file), &file).expect(name)
}

/// A hit stated outright.
pub fn explicit_hit(
    side: i32,
    from: f64,
    to: f64,
    depth: f64,
    width: f64,
    bite: f64,
) -> IcebergHit {
    IcebergHit {
        side,
        start_x: from,
        length: to - from,
        depth_start: depth,
        depth_end: depth,
        width,
        bite,
        ..Default::default()
    }
}

/// C#'s `Flooding.Margins`: the holes' areas a signature is baked with, alone and a tenth
/// either way (R21).
pub const MARGINS: [f64; 3] = [0.9, 1.0, 1.1];

/// `Flooding.Scaled`: a damage's doors, openings and weakened walls with every hole of its
/// gash scale times as big, in a still sea over no bottom, for the test to set.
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

/// `Flooding.Uncompacted`: a damage baked on a structure, every state the physics stepped
/// through kept.
pub fn uncompacted(
    structure: &Arc<ShipStructure>,
    damage: HitDamage,
    sea: &Arc<SeaPhysics>,
    cap: f64,
) -> Arc<SinkTimeline> {
    let stepper = SinkStepper::new(Arc::clone(structure), Arc::new(damage), Arc::clone(sea));
    SinkBake::new(Shared::new(stepper), Arc::clone(sea), cap, None).uncompacted()
}

/// `Flooding.First`: the second of a timeline's first event of a kind naming a thing, or -1.
pub fn first(timeline: &SinkTimeline, kind: EventKind, named: &str) -> f64 {
    timeline
        .events
        .iter()
        .find(|happened| happened.kind == kind && happened.name == named)
        .map_or(-1.0, |happened| happened.seconds)
}

/// `Flooding.UpHeight`: how high a ship point stands along the world's up from her origin at
/// a timeline's kept step, as the sea's and the heads' heights are.
pub fn up_height(timeline: &SinkTimeline, frame: i32, point: Vec3) -> f64 {
    let r = &timeline.rotations;
    let at = frame as usize * 9;
    (r[at + 3] * point.x) + (r[at + 4] * point.y) + (r[at + 5] * point.z)
}

/// `Flooding.Corner`: a corner of a box from low to high, bit 0 its x, bit 1 its y, bit 2 its z.
pub fn corner(low: Vec3, high: Vec3, corner: i32) -> Vec3 {
    Vec3::new(
        if corner & 1 != 0 { high.x } else { low.x },
        if corner & 2 != 0 { high.y } else { low.y },
        if corner & 4 != 0 { high.z } else { low.z },
    )
}

/// `Flooding.Bottom`: the height along the world's up of an opening's lowest corner at a step.
pub fn bottom(timeline: &SinkTimeline, frame: i32, opening: &ShipOpening) -> f64 {
    let low = opening.centre - (opening.size * 0.5);
    let high = opening.centre + (opening.size * 0.5);
    let mut lowest = f64::INFINITY;
    for at in 0..8 {
        lowest = SimMath::min(lowest, up_height(timeline, frame, corner(low, high, at)));
    }

    lowest
}

/// `Flooding.Under`: the first moment the sea stands over an opening's lowest corner;
/// infinite for never.
pub fn under(timeline: &SinkTimeline, opening: &ShipOpening) -> f64 {
    for frame in 0..timeline.count() {
        if timeline.seas[frame as usize] > bottom(timeline, frame, opening) {
            return timeline.times[frame as usize];
        }
    }

    f64::INFINITY
}

/// `Flooding.CapsizedAt`: the first moment a timeline rolls past her beam ends; infinite
/// for never.
pub fn capsized_at(timeline: &Arc<SinkTimeline>) -> f64 {
    for frame in 0..timeline.count() {
        if OutcomeClassifier::leans_at(timeline, frame)[1].abs() > OutcomeClassifier::CAPSIZED_DEG {
            return timeline.times[frame as usize];
        }
    }

    f64::INFINITY
}

/// `Flooding.LastHeel`: her list at a timeline's last kept state, in degrees.
pub fn last_heel(timeline: &SinkTimeline) -> f64 {
    let last = (timeline.count() - 1) as usize;
    ExactMath::asin(timeline.rotations[(last * 9) + 7]) * 180.0 / std::f64::consts::PI
}

/// `Flooding.Opening`: an opening of a structure by its name.
pub fn opening<'a>(structure: &'a ShipStructure, opening_name: &str) -> Option<&'a ShipOpening> {
    structure
        .openings
        .iter()
        .find(|opening| opening.name == opening_name)
}

/// `Flooding.Times`: a scale as the Godot tests' messages write it, × 0.9.
pub fn times(scale: f64) -> String {
    format!("× {scale:.1}")
}
