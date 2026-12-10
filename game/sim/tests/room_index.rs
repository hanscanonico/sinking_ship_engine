//! The C# `RoomIndexTests`: the index answers as ShipLayout.RoomAt does, and finds the room
//! round a point afloat in it.

use crate::common;

use std::sync::Arc;

use common::deck;
use sim::{RoomIndex, ShipLayout, Vec3};

fn room(layout: &ShipLayout, room_name: &str) -> usize {
    layout
        .rooms
        .iter()
        .position(|room| room.name == room_name)
        .unwrap_or_else(|| panic!("no room called {room_name}"))
}

#[test]
fn the_index_answers_as_the_layout() {
    let layout = Arc::new(deck::layout("steamer"));
    let index = RoomIndex::new(Arc::clone(&layout));
    let step = deck::rules().step_height;
    let mut found = 0;
    for along in 0..120 {
        for up in 0..30 {
            for across in 0..40 {
                let point = Vec3::new(
                    -30.0 + (along as f64 * 0.5),
                    -7.0 + (up as f64 * 0.5),
                    -10.0 + (across as f64 * 0.5),
                );
                let room = layout.room_at(point, step);
                assert_eq!(index.room_at(point, step), room, "at {point:?}");
                found += i32::from(room != -1);
            }
        }
    }

    for room in &layout.rooms {
        // Its corners, on the edges every stretch of x is cut at.
        for corner in [room.area.position, room.area.end()] {
            let point = Vec3::new(corner.x, room.floor_height, corner.y).held();
            assert_eq!(index.room_at(point, step), layout.room_at(point, step));
        }
    }

    assert!(found > 100, "many points in a room");
}

#[test]
fn a_layout_with_no_rooms_has_none() {
    let mut layout = deck::layout("steamer");
    layout.rooms = Vec::new();
    assert_eq!(
        RoomIndex::new(Arc::new(layout)).room_at(Vec3::ZERO, 0.4),
        -1
    );
}

#[test]
fn a_point_afloat_is_in_the_room_round_it() {
    let layout = Arc::new(deck::layout("steamer"));
    let index = RoomIndex::new(Arc::clone(&layout));
    let step = deck::rules().step_height;
    let hold = room(&layout, "forward hold");
    let lower = room(&layout, "lower hold");
    let afloat = Vec3::new(9.0, layout.rooms[hold].floor_height + 1.4, 0.0).held();
    assert_eq!(index.room_at(afloat, step), -1, "off every floor");
    assert_eq!(
        index.room_around(afloat, step),
        hold as i32,
        "over the lower hold too: the nearer floor"
    );
    let deep = Vec3::new(9.0, layout.rooms[lower].floor_height + 1.4, 0.0).held();
    assert_eq!(
        index.room_around(deep, step),
        lower as i32,
        "under the forward hold's floor"
    );
    let on_floor = Vec3::new(9.0, layout.rooms[hold].floor_height, 0.0).held();
    assert_eq!(
        index.room_around(on_floor, step),
        index.room_at(on_floor, step),
        "on its floor too"
    );
    assert_eq!(
        index.room_around(Vec3::new(9.0, -40.0, 0.0), step),
        -1,
        "under every floor"
    );
    assert_eq!(
        index.room_around(Vec3::new(9.0, -1.2, 30.0).held(), step),
        -1,
        "off her side"
    );
    assert_eq!(
        index.room_around(Vec3::new(900.0, -1.2, 0.0).held(), step),
        -1,
        "off her end"
    );
}
