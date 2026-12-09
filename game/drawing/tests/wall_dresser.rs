//! What dresses her rooms' walls (CabinFittings, CorridorFittings, PublicFittings,
//! ServiceFittings, over the WallDresser they share), held to her data on every ship: nothing
//! under a head's height set down off a wall but what fills a box of hers, nothing hung from a
//! deckhead lower than a head. With no models here, a part's place is held to its wall or its box.

mod common;

use drawing::cabin_fittings as cabins;
use drawing::corridor_fittings as corridors;
use drawing::public_fittings as public;
use drawing::room_walls::HEADROOM;
use drawing::service_fittings as service;
use drawing::ship_drawing;
use drawing::survey::Survey;
use drawing::wall_dresser::Placed;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use std::sync::Arc;

const TOLERANCE: f64 = 0.02;

/// How far in from a room's edge a fitting may reach under a head's height: a wall's half and a
/// wall fitting (FurnishingCheck.TOLERANCE).
const WALL_FITTING: f64 = 0.21;

/// Each family's placements on a ship, by the family's name.
fn families(layout: &Arc<ShipLayout>) -> Vec<(&'static str, Vec<Placed>)> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    let lamps = public::hung(layout);
    let survey = Survey::new(layout);
    vec![
        ("cabins", cabins::placements(&survey, sorting, None, None)),
        (
            "corridors",
            corridors::placements(&mut survey.walls(), None, None),
        ),
        (
            "public rooms",
            public::placements(&survey, sorting, Some(&lamps), None, None),
        ),
        (
            "rooms of service",
            service::placements(&survey, sorting, Some(&lamps), None, None),
        ),
    ]
}

#[test]
fn nothing_under_a_heads_height_stands_out_of_a_wall() {
    let mut dressed = std::collections::BTreeMap::new();
    for ship in common::FLEET {
        let layout = common::ship(ship);
        for (family, placed) in families(&layout) {
            *dressed.entry(family).or_insert(0) += placed.len();
            for placed in placed {
                let room = &layout.rooms[placed.room];
                let at = placed.place.w_axis.truncate();
                let (x, y, z) = (at.x as f64, at.y as f64, at.z as f64);
                let what = format!("{ship}'s {family}: {} in {}", placed.part, room.name);
                if placed.overhead {
                    // A luggage rack is modelled from its floor up, the buckets' shelf from a
                    // head's height down; what else hangs is set down at its deckhead.
                    if placed.part != cabins::RACK && placed.part != public::BUCKETS {
                        assert!(
                            y >= room.floor_height + HEADROOM - TOLERANCE,
                            "{what} hangs under a head's height"
                        );
                    }
                    continue;
                }
                if let Some(blocker) = placed.blocker {
                    // An upper berth or its post, or a pool's own: in its box, no higher than it.
                    let blocker = &layout.blockers[blocker];
                    assert!(
                        blocker.area.grow(TOLERANCE).has_point(Vec2::new(x, z)),
                        "{what} outside its box"
                    );
                    assert!(y <= blocker.top + 0.25, "{what} over its box");
                    continue;
                }
                let area = room.area;
                let off = (x - area.position.x)
                    .min(area.end().x - x)
                    .min(z - area.position.y)
                    .min(area.end().y - z);
                assert!(off <= WALL_FITTING, "{what} stands {off} out");
                assert!(y >= room.floor_height - TOLERANCE, "{what} under its floor");
            }
        }
    }
    for (family, count) in dressed {
        assert!(count > 0, "the fleet's {family} dressed");
    }
}
