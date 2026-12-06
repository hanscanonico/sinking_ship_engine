//! Work package P2 (docs/port-plan.md): the bake — the must-sink rule, SinkBake, SinkTimeline
//! and her breaking — one module per C# test class. BoxBarge is P1's (tests/flooding).

#[path = "../common/mod.rs"]
mod common;

#[path = "../flooding/box_barge.rs"]
mod box_barge;

mod lamp_crossings;
mod breaking;
mod failures;
mod iceberg_hit;
mod must_sink;
mod sink_timeline;
mod titanic_night;
mod titanic_sisters;
mod titanic_static;
