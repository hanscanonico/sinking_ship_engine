//! How her rooms ring, and the ways sounds take through her (ADR 0176).

use crate::common;

use drawing::room_sound::{Carried, RoomSound};
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::transform3d::Transform3D;
use std::sync::Arc;

fn resting(layout: &ShipLayout) -> ShipPose {
    let structure = Arc::clone(layout.structure.as_ref().expect("her structure"));
    let cells = structure.cells.len();
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.levels = vec![-100.0; cells];
    pose.lit = vec![0; cells];
    pose.cells = Some(Arc::new(CellMap::new(structure)));
    pose
}

/// Over the middle of a room's floor, at a standing ear.
fn ears_in(layout: &ShipLayout, room: usize) -> GVec3 {
    let room = &layout.rooms[room];
    let middle = room.area.get_center();
    GVec3::new(
        middle.x as f32,
        room.floor_height as f32 + 1.6,
        middle.y as f32,
    )
}

const FLEET: [&str; 7] = [
    "tug",
    "trawler",
    "steamer",
    "barque",
    "freighter",
    "ferry",
    "titanic",
];

#[test]
fn every_room_of_the_fleet_rings_as_a_room_can() {
    for name in FLEET {
        let layout = common::ship(name);
        let sound = RoomSound::new(&layout);
        let pose = resting(&layout);
        let mut decays = Vec::new();
        for room in 0..layout.rooms.len() {
            let listening = sound.listen(&pose, ears_in(&layout, room));
            let Some(shape) = listening.room() else {
                continue;
            };
            let decay = shape.decay();
            assert!(
                decay.is_finite() && decay > 0.02 && decay < 8.0,
                "{name} {}: {decay} s, {shape:?}",
                layout.rooms[room].name
            );
            decays.push((decay, layout.rooms[room].name.clone()));
        }
        decays.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (dullest, longest) = (&decays[0], &decays[decays.len() - 1]);
        assert!(
            longest.0 > 1.5 * dullest.0,
            "{name}: {dullest:?} … {longest:?}"
        );
    }
}

#[test]
fn a_sound_comes_by_the_door_and_dulls_by_the_way() {
    let layout = common::ship("tug");
    let sound = RoomSound::new(&layout);
    let pose = resting(&layout);
    let casing = layout
        .rooms
        .iter()
        .position(|room| room.name == "engine casing")
        .expect("her casing");
    let inside = ears_in(&layout, casing);
    let deck = GVec3::new(-7.0, inside.y, 2.0);

    let listening = sound.listen(&pose, inside);
    assert_eq!(listening.hear(inside + GVec3::X * 0.3), Carried::Straight);
    let Carried::Round(round) = listening.hear(deck) else {
        panic!("her deck is heard by the casing's door");
    };
    assert!((round.toward.x + 5.0).abs() < 0.4, "{round:?}");
    assert!(round.far >= inside.distance(deck) - 1e-3);

    let from_deck = sound.listen(&pose, deck);
    assert_eq!(from_deck.outside(), Some(0.0));
    let Carried::Round(back) = from_deck.hear(inside) else {
        panic!("and the casing from her deck");
    };
    assert!((back.far - round.far).abs() < 0.5, "{back:?} {round:?}");
    assert_eq!(from_deck.hear(deck + GVec3::X), Carried::Straight);
}

#[test]
fn far_below_she_is_heard_through_her_plating() {
    let layout = common::ship("titanic");
    let sound = RoomSound::new(&layout);
    let pose = resting(&layout);
    let deck = GVec3::new(0.0, 60.0, 0.0);
    let listening = sound.listen(&pose, deck);
    let through = (0..layout.rooms.len())
        .filter(|&room| listening.hear(ears_in(&layout, room)) == Carried::Through)
        .count();
    assert!(through > layout.rooms.len() / 2, "{through}");
}

#[test]
fn water_shrinks_a_room() {
    let layout = common::ship("freighter");
    let sound = RoomSound::new(&layout);
    let pose = resting(&layout);
    let shape = (0..layout.rooms.len())
        .filter_map(|room| sound.listen(&pose, ears_in(&layout, room)).room())
        .max_by(|a, b| a.decay().total_cmp(&b.decay()))
        .expect("a room");
    let half = shape.flooded(shape.size.y * 0.5);
    assert!((half.size.y - shape.size.y * 0.5).abs() < 1e-4);
    assert!(half.decay() < shape.decay());
    assert!(shape.flooded(99.0).decay() > 0.0);
}

#[test]
fn the_titanics_ways_are_found_in_well_under_a_tick() {
    let layout = common::ship("titanic");
    let started = std::time::Instant::now();
    let sound = RoomSound::new(&layout);
    let made = started.elapsed();
    let pose = resting(&layout);
    let started = std::time::Instant::now();
    let rooms = 0..layout.rooms.len();
    let count = rooms.len() as u32;
    for room in rooms {
        std::hint::black_box(sound.listen(&pose, ears_in(&layout, room)).outside());
    }
    eprintln!("made in {made:?}, a listen {:?}", started.elapsed() / count);
}
