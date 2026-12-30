//! Every test file of this folder as one binary, one build and one link (ADR 0071, 0128).

mod common;

#[path = "bake/main.rs"]
mod bake;
#[path = "flooding/main.rs"]
mod flooding;
#[path = "ship_decks/main.rs"]
mod ship_decks;
#[path = "titanic_decks/main.rs"]
mod titanic_decks;

#[path = "awash_deck_edge.rs"]
mod awash_deck_edge;
#[path = "bodies.rs"]
mod bodies;
#[path = "bonus_loose.rs"]
mod bonus_loose;
#[path = "bonus_plan.rs"]
mod bonus_plan;
#[path = "bonus_rules.rs"]
mod bonus_rules;
#[path = "bonus_sea.rs"]
mod bonus_sea;
#[path = "bonus_spots.rs"]
mod bonus_spots;
#[path = "bonus_taking.rs"]
mod bonus_taking;
#[path = "bonuses_below.rs"]
mod bonuses_below;
#[path = "bot_bonuses.rs"]
mod bot_bonuses;
#[path = "bot_brain.rs"]
mod bot_brain;
#[path = "bot_buoys.rs"]
mod bot_buoys;
#[path = "bot_cargo.rs"]
mod bot_cargo;
#[path = "bot_floor_way.rs"]
mod bot_floor_way;
#[path = "bot_floor_way_golden.rs"]
mod bot_floor_way_golden;
#[path = "bot_floors.rs"]
mod bot_floors;
#[path = "bot_floors_shared.rs"]
mod bot_floors_shared;
#[path = "bot_footing.rs"]
mod bot_footing;
#[path = "bot_powers.rs"]
mod bot_powers;
#[path = "bot_profile.rs"]
mod bot_profile;
#[path = "bot_reckoning.rs"]
mod bot_reckoning;
#[path = "bot_swim.rs"]
mod bot_swim;
#[path = "bot_temper.rs"]
mod bot_temper;
#[path = "bot_throws.rs"]
mod bot_throws;
#[path = "bot_unstick.rs"]
mod bot_unstick;
#[path = "bot_view.rs"]
mod bot_view;
#[path = "brawl.rs"]
mod brawl;
#[path = "breath.rs"]
mod breath;
#[path = "cargo_momentum.rs"]
mod cargo_momentum;
#[path = "crawl.rs"]
mod crawl;
#[path = "currents.rs"]
mod currents;
#[path = "data_loaders.rs"]
mod data_loaders;
#[path = "data_numbers.rs"]
mod data_numbers;
#[path = "deck_problems.rs"]
mod deck_problems;
#[path = "determinism.rs"]
mod determinism;
#[path = "double_life.rs"]
mod double_life;
#[path = "elimination.rs"]
mod elimination;
#[path = "exact_math.rs"]
mod exact_math;
#[path = "eye_headroom.rs"]
mod eye_headroom;
#[path = "faces.rs"]
mod faces;
#[path = "faces_golden.rs"]
mod faces_golden;
#[path = "falls.rs"]
mod falls;
#[path = "fast_bodies.rs"]
mod fast_bodies;
#[path = "fate_line.rs"]
mod fate_line;
#[path = "floating_crates.rs"]
mod floating_crates;
#[path = "floor_clearances.rs"]
mod floor_clearances;
#[path = "floor_plan.rs"]
mod floor_plan;
#[path = "footing.rs"]
mod footing;
#[path = "funnel_propped.rs"]
mod funnel_propped;
#[path = "funnel_strike.rs"]
mod funnel_strike;
#[path = "furniture.rs"]
mod furniture;
#[path = "grab.rs"]
mod grab;
#[path = "her_side.rs"]
mod her_side;
#[path = "hitstop.rs"]
mod hitstop;
#[path = "intents.rs"]
mod intents;
#[path = "jump.rs"]
mod jump;
#[path = "lifebuoys.rs"]
mod lifebuoys;
#[path = "lifts.rs"]
mod lifts;
#[path = "loose_furniture.rs"]
mod loose_furniture;
#[path = "match_choices.rs"]
mod match_choices;
#[path = "match_config.rs"]
mod match_config;
#[path = "match_end.rs"]
mod match_end;
#[path = "match_jump.rs"]
mod match_jump;
#[path = "match_sim_golden.rs"]
mod match_sim_golden;
#[path = "match_stats.rs"]
mod match_stats;
#[path = "movement.rs"]
mod movement;
#[path = "movement_golden.rs"]
mod movement_golden;
#[path = "on_end.rs"]
mod on_end;
#[path = "open_stairs.rs"]
mod open_stairs;
#[path = "outcome_classifier.rs"]
mod outcome_classifier;
#[path = "pieces_cut.rs"]
mod pieces_cut;
#[path = "powers.rs"]
mod powers;
#[path = "props.rs"]
mod props;
#[path = "railing_damage.rs"]
mod railing_damage;
#[path = "reference_data.rs"]
mod reference_data;
#[path = "replay_matches.rs"]
mod replay_matches;
#[path = "replayed.rs"]
mod replayed;
#[path = "replays.rs"]
mod replays;
#[path = "resting_props.rs"]
mod resting_props;
#[path = "room_bursts.rs"]
mod room_bursts;
#[path = "room_index.rs"]
mod room_index;
#[path = "scramble_and_hang.rs"]
mod scramble_and_hang;
#[path = "seat_rules.rs"]
mod seat_rules;
#[path = "seen_once.rs"]
mod seen_once;
#[path = "shape_stock.rs"]
mod shape_stock;
#[path = "shared_poses.rs"]
mod shared_poses;
#[path = "shove_resolver_golden.rs"]
mod shove_resolver_golden;
#[path = "shut_off_floor.rs"]
mod shut_off_floor;
#[path = "sink_bake_golden.rs"]
mod sink_bake_golden;
#[path = "sink_data.rs"]
mod sink_data;
#[path = "sink_events.rs"]
mod sink_events;
#[path = "sink_pacing.rs"]
mod sink_pacing;
#[path = "sink_schedule.rs"]
mod sink_schedule;
#[path = "sink_schedule_golden.rs"]
mod sink_schedule_golden;
#[path = "snapshot_fields.rs"]
mod snapshot_fields;
#[path = "soaking.rs"]
mod soaking;
#[path = "spatial_index.rs"]
mod spatial_index;
#[path = "spectate.rs"]
mod spectate;
#[path = "squeezes.rs"]
mod squeezes;
#[path = "still_points.rs"]
mod still_points;
#[path = "surfaces.rs"]
mod surfaces;
#[path = "surfaces_golden.rs"]
mod surfaces_golden;
#[path = "survival.rs"]
mod survival;
#[path = "swimming.rs"]
mod swimming;
#[path = "titanic_collision_bulkhead.rs"]
mod titanic_collision_bulkhead;
#[path = "titanic_furnished.rs"]
mod titanic_furnished;
#[path = "titanic_leakage.rs"]
mod titanic_leakage;
#[path = "titanic_ways.rs"]
mod titanic_ways;
#[path = "titanic_whole_cells.rs"]
mod titanic_whole_cells;
#[path = "wading.rs"]
mod wading;
#[path = "walk_graph.rs"]
mod walk_graph;
#[path = "walk_graph_decks.rs"]
mod walk_graph_decks;
#[path = "walk_graph_golden.rs"]
mod walk_graph_golden;
#[path = "walk_graph_spaces.rs"]
mod walk_graph_spaces;
#[path = "walk_graph_titanic_spaces.rs"]
mod walk_graph_titanic_spaces;
#[path = "water_fronts.rs"]
mod water_fronts;
#[path = "watertight_doors.rs"]
mod watertight_doors;
#[path = "way_through.rs"]
mod way_through;
#[path = "wet_match_golden.rs"]
mod wet_match_golden;
#[path = "whole_matches.rs"]
mod whole_matches;

/// A file or a folder's main.rs left out of the list above would never run.
#[test]
fn every_test_file_is_in_a_test_binary() {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = include_str!("all.rs");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&tests).expect("the tests folder") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let file = if path.extension().is_some_and(|e| e == "rs") && name != "all.rs" {
            name
        } else if path.join("main.rs").is_file() {
            format!("{name}/main.rs")
        } else {
            continue;
        };
        if !listed.contains(&format!("#[path = \"{file}\"]")) {
            missing.push(format!("tests/all.rs: {file}"));
        }
    }
    assert!(missing.is_empty(), "test files no binary runs: {missing:?}");
}
