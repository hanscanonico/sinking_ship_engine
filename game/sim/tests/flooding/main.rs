//! Work package P1 (docs/port-plan.md): the physics of one hull, one module per C# test class.

#[path = "../common/mod.rs"]
mod common;

mod air;
mod barque_flooding;
mod box_barge;
mod cell_map;
mod false_head;
mod ferry_flooding;
mod flood_bake;
mod flood_invariants;
mod flood_over_capacity;
mod flood_stepper;
mod flood_tiny_cell;
mod flood_tiny_passage;
mod freighter_flooding;
mod girder;
mod hydrostatics;
mod linear_system;
mod sections;
mod ship_check;
mod ship_structure_lint;
mod shipped_water;
mod sink_stepper_golden;
mod sinking_physics;
mod stability;
mod steamer_flooding;
mod tilted_box;
mod trawler_flooding;
mod tug_flooding;
mod water_over_a_full_cell;
