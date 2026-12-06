//! A liner's baths, her squash court, her rooms of service and a wheelhouse
//! (ServiceFittings), held to her data (Unity's ServiceFittingsTests): the Titanic's rooms each
//! dressed in their manner, a wheelhouse its wheel, and nothing under a head's height set down
//! off a wall but her pool in its box. Unity measured the parts' drawn corners from the kit's
//! models; here a part's place is held to its wall or its box.

mod common;

use drawing::room_walls::HEADROOM;
use drawing::service_fittings::{self as service, Placed};
use drawing::ship_drawing;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use std::collections::BTreeMap;
use std::sync::Arc;

const TOLERANCE: f64 = 0.02;
const WALL_FITTING: f64 = 0.21;

fn placements(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    // Her lamps as C3's LampPlaces.All hangs them, as `dress` gives them.
    let lamps = drawing::public_fittings::hung(layout);
    service::placements(layout, sorting, Some(&lamps), None, None)
}

/// How many of each part the rooms whose names hold a word have.
fn count(layout: &ShipLayout, placed: &[Placed], word: &str) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for each in placed {
        if layout.rooms[each.room].name.to_lowercase().contains(word) {
            *counts.entry(each.part).or_insert(0) += 1;
        }
    }
    counts
}

fn of(counts: &BTreeMap<&'static str, usize>, part: &str) -> usize {
    counts.get(part).copied().unwrap_or(0)
}

#[test]
fn the_titanics_rooms_are_dressed_in_their_manners() {
    let layout = common::ship("titanic");
    let placed = placements(&layout);
    let swimming = count(&layout, &placed, "swimming bath");
    assert_eq!(
        of(&swimming, service::POOL_WATER),
        1,
        "the swimming bath's pool"
    );
    assert_eq!(of(&swimming, service::POOL_SIDE), 4, "its four sides");
    assert_eq!(of(&swimming, service::POOL_LADDER), 1, "its steps");
    assert!(of(&swimming, service::COURSE) > 0, "its course of tile");
    let turkish = count(&layout, &placed, "turkish bath");
    assert!(of(&turkish, service::DADO) > 0, "the Turkish bath's dado");
    assert!(of(&turkish, service::NICHE) > 0, "its niches");
    assert!(
        of(&turkish, service::LANTERN) > 0,
        "its lanterns round her lamps"
    );
    assert!(
        of(&count(&layout, &placed, "squash court"), service::LINE) > 6,
        "the squash court's lines"
    );
    assert!(
        of(&count(&layout, &placed, "galley"), service::PAN_RACK) > 0,
        "a galley's racks of pans"
    );
    assert!(
        of(&count(&layout, &placed, "gymnasium"), service::WALL_BARS) > 0,
        "the gymnasium's wall bars"
    );
    assert_eq!(
        service::drawn(&layout).len(),
        1,
        "her one pool is drawn as its models"
    );
}

/// Not the trawler's nor the tug's: their stair comes up under the forward wall, where no wheel
/// can stand.
#[test]
fn a_wheelhouse_has_its_wheel() {
    for ship in ["steamer", "ferry", "titanic"] {
        let layout = common::ship(ship);
        let placed = placements(&layout);
        assert!(
            of(&count(&layout, &placed, "wheelhouse"), service::WHEEL) > 0,
            "{ship}'s wheel"
        );
    }
}

#[test]
fn nothing_under_a_heads_height_stands_out_of_a_wall() {
    for ship in ["steamer", "small_titanic", "titanic"] {
        let layout = common::ship(ship);
        let mut parts = 0;
        for placed in placements(&layout) {
            let room = &layout.rooms[placed.room];
            let at = placed.place.w_axis.truncate();
            let (x, y, z) = (at.x as f64, at.y as f64, at.z as f64);
            parts += 1;
            if placed.overhead {
                if placed.part != drawing::public_fittings::BUCKETS {
                    assert!(
                        y >= room.floor_height + HEADROOM - TOLERANCE,
                        "{ship}: {} hangs under a head's height in {}",
                        placed.part,
                        room.name
                    );
                }
                continue;
            }
            if let Some(pool) = placed.blocker {
                // Her pool's own, in its box and no higher than its top.
                let pool = &layout.blockers[pool];
                assert!(
                    pool.area.grow(TOLERANCE).has_point(Vec2::new(x, z)),
                    "{ship}: {} outside its pool",
                    placed.part
                );
                assert!(
                    y <= pool.top + 0.25,
                    "{ship}: {} over its pool",
                    placed.part
                );
                continue;
            }
            let area = room.area;
            let off = (x - area.position.x)
                .min(area.end().x - x)
                .min(z - area.position.y)
                .min(area.end().y - z);
            assert!(
                off <= WALL_FITTING,
                "{ship}: {} stands {off} out in {}",
                placed.part,
                room.name
            );
            assert!(
                y >= room.floor_height - TOLERANCE,
                "{ship}: {} under its floor",
                placed.part
            );
        }
        assert!(parts > 0, "{ship} has nothing in its rooms of service");
    }
}
