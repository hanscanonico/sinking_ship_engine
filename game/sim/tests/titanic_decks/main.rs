//! Work package P3 (docs/port-plan.md): the Titanic's decks as her generator lays them, one
//! module per C# test class (TitanicAftSheerTests, ...). BoxBarge is P1's (tests/flooding).
//! TitanicStairHeadsTests is left out whole: bots' walks onto her stairs, bot behaviour.

#[path = "../common/mod.rs"]
mod common;

#[path = "../flooding/box_barge.rs"]
mod box_barge;

mod text;

mod aft_sheer;
mod docking_bridge;
mod flights;
mod forecastle_head;
mod hatches;
mod hole_rails;
mod ladders;
mod low_hull;
mod open_decks;
mod saloons;
mod shell_top;
mod stair_holes;
mod stowed_boats;
