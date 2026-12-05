//! What work package P1's tests share (C#'s `TestData` for the sinking's physics): her
//! structure as the sim loads it, the sea's constants and the fixtures.

use std::sync::Arc;

use sim::data::{DataFiles, JsonValue, SinkingLoaders};
use sim::sinking::{IcebergHit, SeaPhysics, ShipStructure, SinkFailures};
use sim::Vec3;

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
