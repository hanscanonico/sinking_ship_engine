//! Work package P3 (docs/port-plan.md); TitanicStairHeadsTests, all bot walks, left out.

pub(crate) mod text;

mod aft_sheer;
mod docking_bridge;
mod flights;
mod forecastle_head;
mod hatches;
mod hole_rails;
mod house_tops;
mod ladders;
mod low_hull;
mod open_decks;
mod saloons;
mod shell_top;
mod stair_holes;
mod stowed_boats;

use crate::common::sinking;
use sim::ShipLayout;
use std::sync::OnceLock;

fn layout() -> &'static ShipLayout {
    static LAYOUT: OnceLock<ShipLayout> = OnceLock::new();
    LAYOUT.get_or_init(|| {
        sinking::fleet()
            .layout("titanic")
            .unwrap_or_else(|error| panic!("{error}"))
            .expect("the titanic")
    })
}
