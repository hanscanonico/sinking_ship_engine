//! Every test file of this folder as one binary, one build and one link (ADR 0071).

mod common;
mod sinking_common;

#[path = "balustrade.rs"]
mod balustrade;
#[path = "boat_deck.rs"]
mod boat_deck;
#[path = "body.rs"]
mod body;
#[path = "bodywork.rs"]
mod bodywork;
#[path = "brawl_marks.rs"]
mod brawl_marks;
#[path = "breakage.rs"]
mod breakage;
#[path = "broken_glass.rs"]
mod broken_glass;
#[path = "burst_planner.rs"]
mod burst_planner;
#[path = "cabin_fittings.rs"]
mod cabin_fittings;
#[path = "corridor_fittings.rs"]
mod corridor_fittings;
#[path = "cue_planner.rs"]
mod cue_planner;
#[path = "daylight.rs"]
mod daylight;
#[path = "deck_debris.rs"]
mod deck_debris;
#[path = "deck_life.rs"]
mod deck_life;
#[path = "deck_lights.rs"]
mod deck_lights;
#[path = "deckhead_trim.rs"]
mod deckhead_trim;
#[path = "door_leaves.rs"]
mod door_leaves;
#[path = "drawn.rs"]
mod drawn;
#[path = "eaves.rs"]
mod eaves;
#[path = "engine_gratings.rs"]
mod engine_gratings;
#[path = "eye_hold.rs"]
mod eye_hold;
#[path = "fittings.rs"]
mod fittings;
#[path = "flotsam.rs"]
mod flotsam;
#[path = "foot_floor.rs"]
mod foot_floor;
#[path = "furnaces.rs"]
mod furnaces;
#[path = "furnishing.rs"]
mod furnishing;
#[path = "gash_fx.rs"]
mod gash_fx;
#[path = "gash_rents.rs"]
mod gash_rents;
#[path = "ghost.rs"]
mod ghost;
#[path = "grand_stair.rs"]
mod grand_stair;
#[path = "halls.rs"]
mod halls;
#[path = "hold_dressing.rs"]
mod hold_dressing;
#[path = "house_dressing.rs"]
mod house_dressing;
#[path = "hull_lines.rs"]
mod hull_lines;
#[path = "hull_plating.rs"]
mod hull_plating;
#[path = "hung_boats.rs"]
mod hung_boats;
#[path = "iceberg.rs"]
mod iceberg;
#[path = "inner_water.rs"]
mod inner_water;
#[path = "lamps.rs"]
mod lamps;
#[path = "lids.rs"]
mod lids;
#[path = "livery.rs"]
mod livery;
#[path = "model_sizes.rs"]
mod model_sizes;
#[path = "mooring_fittings.rs"]
mod mooring_fittings;
#[path = "people.rs"]
mod people;
#[path = "pour_plan.rs"]
mod pour_plan;
#[path = "public_fittings.rs"]
mod public_fittings;
#[path = "rigging.rs"]
mod rigging;
#[path = "room_check.rs"]
mod room_check;
#[path = "room_daylight.rs"]
mod room_daylight;
#[path = "room_dressing.rs"]
mod room_dressing;
#[path = "room_lining.rs"]
mod room_lining;
#[path = "room_seams.rs"]
mod room_seams;
#[path = "room_sound.rs"]
mod room_sound;
#[path = "room_space.rs"]
mod room_space;
#[path = "service_fittings.rs"]
mod service_fittings;
#[path = "ship_drawing.rs"]
mod ship_drawing;
#[path = "ship_looks.rs"]
mod ship_looks;
#[path = "sill_fittings.rs"]
mod sill_fittings;
#[path = "sinking_fx.rs"]
mod sinking_fx;
#[path = "stairs.rs"]
mod stairs;
#[path = "steam_lines.rs"]
mod steam_lines;
#[path = "stern_frame.rs"]
mod stern_frame;
#[path = "text.rs"]
mod text;
#[path = "titanic_lifts.rs"]
mod titanic_lifts;
#[path = "titanic_outside.rs"]
mod titanic_outside;
#[path = "vehicle_fittings.rs"]
mod vehicle_fittings;
#[path = "wall_dresser.rs"]
mod wall_dresser;

#[test]
fn every_test_file_is_in_a_test_binary() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let (listed, targets) = (include_str!("all.rs"), include_str!("../Cargo.toml"));
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&tests).expect("the tests folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.extension().is_some_and(|e| e == "rs") && name != "all.rs" {
            if !listed.contains(&format!("#[path = \"{name}\"]")) {
                missing.push(format!("tests/all.rs: {name}"));
            }
        } else if path.join("main.rs").is_file()
            && !targets.contains(&format!("path = \"tests/{name}/main.rs\""))
        {
            missing.push(format!("Cargo.toml's [[test]]: tests/{name}/main.rs"));
        }
    }
    assert!(missing.is_empty(), "test files no binary runs: {missing:?}");
}
