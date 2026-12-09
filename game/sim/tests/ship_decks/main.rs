//! Work package P3 (docs/port-plan.md): the deck's lints and the shapes a body meets on her
//! decks, one module per C# test class.

#[path = "../common/mod.rs"]
mod common;

mod deck_seams;
mod deck_slab_edges;
mod ladders_hug_hull;
mod prop_walls;
mod ship_layout_lint;
mod ship_parts;
mod slope;
mod stair_railings;
mod told;
