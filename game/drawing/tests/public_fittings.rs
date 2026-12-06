//! A liner's dining saloons, public rooms and landings (PublicFittings), held to her data
//! (Unity's PublicFittingsTests): the Titanic's rooms each dressed in the manner the Godot game
//! dresses them, and nothing under a head's height set down off a wall, nothing hung from a
//! deckhead lower than a head. Unity measured the parts' drawn corners from the kit's models;
//! here a part's place is held to its wall. Her lamps are C3's (LampPlaces): until they land, a
//! stand-in hangs one under the deckhead over each room's middle.

mod common;

use drawing::cabin_fittings::PICTURE;
use drawing::lamp_fittings::Hung;
use drawing::public_fittings::{self as public, Placed, Style};
use drawing::room_walls::{RoomWalls, HEADROOM};
use drawing::ship_drawing::{self, DECK_THICKNESS};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const TOLERANCE: f64 = 0.02;
const WALL_FITTING: f64 = 0.21;

fn placements(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    // A stand-in for C3's LampPlaces.All: a globe under the deckhead over each room's middle.
    let walls = Mutex::new(RoomWalls::new(Arc::clone(layout)));
    let lamps = |room: usize| {
        let room = &layout.rooms[room];
        let middle = room.area.get_center();
        let ceiling = walls
            .lock()
            .expect("walls")
            .ceiling(room, middle.x, middle.y)
            - DECK_THICKNESS as f64;
        let mount = drawing::axes::point_of(middle.x, ceiling, middle.y);
        vec![Hung {
            globe: true,
            fitted: true,
            mount,
            out: -glam::Vec3::Y,
            light: mount - glam::Vec3::Y * 0.2,
        }]
    };
    public::placements(layout, sorting, Some(&lamps), None, None)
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
    let saloon = count(&layout, &placed, "first-class dining saloon");
    assert!(
        of(&saloon, public::SHAFT) > 10,
        "the first-class saloon's pilasters"
    );
    assert_eq!(
        of(&saloon, public::CAPITAL),
        of(&saloon, public::SHAFT),
        "a capital on each of its pilasters"
    );
    assert!(of(&saloon, public::SCONCE) > 4, "its sconces");
    assert!(of(&saloon, public::CHANDELIER) > 0, "its chandeliers");
    let second = count(&layout, &placed, "second-class dining saloon");
    assert!(
        of(&second, public::SHAFT) > 0,
        "the second-class saloon's pilasters"
    );
    assert_eq!(
        of(&second, public::CAPITAL),
        0,
        "a plain saloon's pilasters have no capitals"
    );
    let lounge = count(&layout, &placed, "first-class lounge");
    assert!(of(&lounge, public::MIRROR) > 0, "the lounge's mirrors");
    assert!(
        of(&lounge, public::CHANDELIER) > 0,
        "the lounge's chandeliers"
    );
    let smoking = count(&layout, &placed, "first-class smoking room");
    assert!(
        of(&smoking, public::SHAFT) > 0,
        "the smoking room's pilasters"
    );
    assert!(of(&smoking, PICTURE) > 0, "the smoking room's pictures");
    let reading = count(&layout, &placed, "reading and writing room");
    assert!(
        of(&reading, public::BOOKCASE) > 0,
        "the reading room's bookcases"
    );
    let landings = count(&layout, &placed, "grand staircase");
    assert!(
        of(&landings, public::CLOCK_PANEL) > 0,
        "a landing's carved clock panel"
    );
    assert!(
        of(&landings, public::CHANDELIER) > 0,
        "a landing's chandeliers"
    );
    assert_eq!(
        of(
            &count(&layout, &placed, "grand staircase, boat deck"),
            public::DOME
        ),
        1,
        "the boat deck landing's dome"
    );
    assert!(
        of(
            &count(&layout, &placed, "third-class general room"),
            public::NOTICES
        ) > 0,
        "third class's notice board"
    );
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
                // What hangs from a deckhead is set down at it; the buckets' shelf at a head.
                if placed.part != public::BUCKETS {
                    assert!(
                        y >= room.floor_height + HEADROOM - TOLERANCE,
                        "{ship}: {} hangs under a head's height in {}",
                        placed.part,
                        room.name
                    );
                }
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
        if ship != "steamer" {
            assert!(parts > 0, "{ship} has nothing in its public rooms");
        }
    }
}

#[test]
fn a_rooms_name_says_its_style() {
    let room = |name: &str| ShipRoom {
        name: name.to_owned(),
        ..ShipRoom::default()
    };
    assert_eq!(
        public::style_of(&room("third-class smoking room")),
        Style::Third
    );
    assert_eq!(
        public::style_of(&room("grand staircase, A deck")),
        Style::Landing
    );
    assert_eq!(
        public::style_of(&room("first-class entrance, B deck")),
        Style::Entrance
    );
    assert_eq!(
        public::style_of(&room("verandah café and palm court")),
        Style::Cafe
    );
    assert_eq!(
        public::style_of(&room("second-class library")),
        Style::Reading
    );
}
