//! Unity's SteamLinesTests.TheSteamersStokeholdIsPipedAndHerFlatGrated, the gratings' half.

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
}

/// ADR 0262: named for their machinery, they were a hold and two steerage rooms.
#[test]
fn the_titanics_galleries_over_her_engine_rooms_are_grated() {
    let layout = common::ship("titanic");
    let panels = placements(&layout);
    let mut grated: Vec<&str> = panels
        .iter()
        .map(|panel| layout.rooms[panel.room].name.as_str())
        .collect();
    grated.sort_unstable();
    grated.dedup();
    assert_eq!(
        grated,
        [
            "CO2 evaporator room",
            "brine pump room",
            "switchboard platform"
        ]
    );
    for panel in &panels {
        let gallery = &layout.rooms[panel.room];
        assert!(gallery.area.grow(0.01).encloses(panel.area));
        assert!(
            layout.rooms.iter().any(|under| {
                under.name.ends_with("engine room")
                    && under.floor_height < panel.height - gratings::OVER
                    && under.area.grow(0.01).encloses(panel.area)
            }),
            "a panel of the {} lies over an engine room",
            gallery.name
        );
    }
}
