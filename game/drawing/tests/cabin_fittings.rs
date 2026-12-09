//! The walls of the rooms people sleep in (CabinFittings, RoomWalls), held to her data
//! (Unity's CabinFittingsTests): the steamer's cabins and deckhouse cabins dressed as the Godot
//! game dresses them, the Titanic's staterooms with their upper berths in their boxes (what stands
//! off a wall is held over the fleet in `wall_dresser`). With no models here, a part's place is
//! held to where it was meant to stand (its pivot on the wall's face, or in its box).

mod common;

use drawing::cabin_fittings::{self as cabins, Placed};
use drawing::furniture_fittings::{BERTH, BERTH_BOX};
use drawing::room_kind::RoomKind;
use drawing::room_walls::RoomWalls;
use drawing::ship_drawing;
use drawing::survey::Survey;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use std::collections::BTreeMap;
use std::sync::Arc;

fn placements(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    cabins::placements(&Survey::new(layout), sorting, None, None)
}

fn count(layout: &ShipLayout, placed: &[Placed], room: &str) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for each in placed {
        if layout.rooms[each.room].name == room {
            *counts.entry(each.part).or_insert(0) += 1;
        }
    }
    counts
}

#[test]
fn the_steamers_cabins_are_dressed_as_the_godot_game_dresses_them() {
    let layout = common::ship("steamer");
    let mut walls = RoomWalls::new(Arc::clone(&layout));
    let kinds = walls.kinds().to_vec();
    let placed = placements(&layout);
    let mut washed = 0;
    for (index, room) in layout.rooms.iter().enumerate() {
        let name = &room.name;
        if name.starts_with("deckhouse cabin") {
            assert_eq!(kinds[index], RoomKind::Cuddy, "{name}");
            let counts = count(&layout, &placed, name);
            assert!(
                counts.contains_key(cabins::FOLDED),
                "{name} has no folded berth"
            );
            washed += counts.contains_key(cabins::WASHSTAND) as usize;
        } else if name.ends_with(" cabin") {
            assert_eq!(kinds[index], RoomKind::Steerage, "{name}");
            let counts = count(&layout, &placed, name);
            assert_eq!(counts.get(BERTH), Some(&1), "{name}: its slung berth");
            assert_eq!(
                counts.get(cabins::CHAIN),
                Some(&2),
                "{name}: its berth's chains"
            );
            assert!(
                counts.contains_key(cabins::WASHSTAND),
                "{name} has no washstand"
            );
            assert!(counts.contains_key(cabins::LOCKER), "{name} has no locker");
        }
    }
    // The two inner deckhouse cabins have the room for a washstand across from their berths; the
    // two outer ones' windows leave none.
    assert_eq!(washed, 2);
}

#[test]
fn her_upper_berths_stand_in_their_boxes() {
    let layout = common::ship("titanic");
    let mut uppers = vec![false; layout.blockers.len()];
    for upper in cabins::drawn(&Survey::new(&layout)) {
        uppers[upper] = true;
    }
    let drawn = uppers.iter().filter(|&&u| u).count();
    assert!(drawn > 600, "{drawn} uppers");
    let mut berths = 0;
    let mut washstands = 0;
    let mut folded = 0;
    for placed in placements(&layout) {
        washstands += (placed.part == cabins::WASHSTAND) as usize;
        folded += (placed.part == cabins::FOLDED) as usize;
        let Some(blocker) = placed.blocker else {
            continue;
        };
        if placed.part != BERTH {
            continue;
        }
        berths += 1;
        assert!(uppers[blocker]);
        // Its foot at the middle of the box's floor, its size the box's.
        let blocker = &layout.blockers[blocker];
        let at = placed.place.w_axis.truncate();
        let middle = blocker.area.get_center();
        assert!((at.x as f64 - middle.x).abs() < 0.03);
        assert!((at.z as f64 - middle.y).abs() < 0.03);
        assert!((at.y as f64 - blocker.bottom).abs() < 0.03);
        let size = blocker.area.size;
        let long = placed.place.x_axis.truncate().length() * BERTH_BOX.x;
        let deep = placed.place.z_axis.truncate().length() * BERTH_BOX.y;
        let high = placed.place.y_axis.truncate().length() * BERTH_BOX.z;
        assert!((long as f64 - size.x.max(size.y)).abs() < 0.03);
        assert!((deep as f64 - size.x.min(size.y)).abs() < 0.03);
        assert!((high as f64 - (blocker.top - blocker.bottom)).abs() < 0.03);
    }
    assert_eq!(berths, drawn);
    assert!(washstands > 500, "{washstands} washstands");
    assert!(folded > 0);
}

#[test]
fn a_berths_name_counts_its_berths() {
    let room = |name: &str| ShipRoom {
        name: name.to_owned(),
        ..ShipRoom::default()
    };
    assert_eq!(
        cabins::berths_named(&room("three-berth first-class stateroom, c deck")),
        3
    );
    assert_eq!(
        cabins::berths_named(&room("single-berth first-class stateroom")),
        1
    );
    assert_eq!(cabins::berths_named(&room("first-class stateroom")), 0);
    assert!(cabins::is_stateroom(&room(
        "four-berth third-class room, f deck"
    )));
}
