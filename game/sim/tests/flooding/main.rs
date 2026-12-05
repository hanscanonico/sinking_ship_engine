//! Work package P1 (docs/port-plan.md): the physics of one hull, one module per C# test class.

#[path = "../common/mod.rs"]
mod common;

mod cell_map;
mod hydrostatics;
mod linear_system;
mod sections;
mod sink_stepper_golden;
mod tilted_box;
