//! Her machinery's gratings (EngineGratings), held to her data (the gratings' half of Unity's
//! SteamLinesTests.TheSteamersStokeholdIsPipedAndHerFlatGrated).

use crate::common;

use drawing::engine_gratings::{self as gratings, Placed};
use drawing::ship_drawing;
use drawing::survey::Survey;
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

fn placements(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    gratings::placements(layout, Survey::new(layout).kinds(), sorting)
}

#[test]
fn the_steamers_flat_is_grated() {
    let layout = common::ship("steamer");
    let panels = placements(&layout);
    assert!(
        !panels.is_empty(),
        "her engine room flat over the stokehold is grated"
    );
    let stokehold = layout
        .rooms
        .iter()
        .find(|room| room.name == "stokehold")
        .expect("her stokehold");
    for panel in &panels {
        assert!(panel.height > stokehold.floor_height + gratings::OVER);
        assert!(
            stokehold.area.grow(0.01).encloses(panel.area),
            "a panel lies over the stokehold"
        );
        for size in [panel.area.size.x, panel.area.size.y] {
            assert!(
                (gratings::LEAST..=1.5).contains(&size),
                "a panel {size} wide"
            );
        }
    }
    assert!(
        placements(&common::ship("titanic")).is_empty(),
        "her floors are on her double bottom, no gallery"
    );
}
