//! Her houses roofed: no room on A deck or above stands open to the sky.

use crate::common::deck;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::sim_math::SimMath;
use sim::{ShipLayout, ShipRoom, Vec2};

const A_DECK: f64 = 5.5;

/// What stands this far over a floor is its deckhead, not a step.
const OVER: f64 = 0.5;

/// The thickest box that is a roof slab and not a solid.
const SLAB: f64 = 0.3;

/// Metres in from a room's walls, and between the points tried.
const INSET: f64 = 0.25;
const STEP: f64 = 0.5;

#[test]
fn every_room_in_her_houses_has_a_deck_or_a_roof_over_it() {
    let layout = deck::layout("titanic");
    let open: Vec<String> = layout
        .rooms
        .iter()
        .filter(|room| room.floor_height >= A_DECK)
        .filter_map(|room| open_point(&layout, room).map(|at| format!("{}: {at:?}", room.name)))
        .collect();
    assert!(open.is_empty(), "{open:#?}");
}

#[test]
fn a_room_out_from_under_its_deck_is_found() {
    let mut layout = deck::layout("titanic");
    let corner = layout
        .platforms
        .iter()
        .position(|platform| {
            platform.area.has_point(Vec2::new(68.4, -8.2)) && platform.height > A_DECK
        })
        .expect("a deck over her house's forward port corner");
    layout.platforms.remove(corner);
    let room = layout
        .rooms
        .iter()
        .find(|room| room.area.has_point(Vec2::new(68.4, -8.2)) && room.floor_height == A_DECK);
    assert!(open_point(&layout, room.expect("her forward port stateroom")).is_some());
}

fn open_point(layout: &ShipLayout, room: &ShipRoom) -> Option<Vec2> {
    let area = room.area.grow(-INSET);
    let across = SimMath::max((area.size.x / STEP).ceil(), 1.0) as usize;
    let along = SimMath::max((area.size.y / STEP).ceil(), 1.0) as usize;
    (0..=across)
        .flat_map(|i| (0..=along).map(move |j| (i, j)))
        .map(|(i, j)| {
            let x = area.position.x + area.size.x * i as f64 / across as f64;
            let z = area.position.y + area.size.y * j as f64 / along as f64;
            Vec2::new(x, z)
        })
        .find(|&point| !roofed(layout, room.floor_height, point))
}

fn roofed(layout: &ShipLayout, floor: f64, point: Vec2) -> bool {
    let decked = layout
        .platforms
        .iter()
        .any(|platform| platform.height > floor + OVER && platform.area.has_point(point));
    let slabbed = layout.blockers.iter().any(|slab| {
        let thin = slab.top - slab.bottom <= SLAB
            && SimMath::min(slab.area.size.x, slab.area.size.y) > SLAB;
        slab.shape == BlockerShape::Box
            && (thin || slab.name == ShipBlocker::STAIR_DOME)
            && slab.bottom > floor
            && slab.area.grow(0.02).has_point(point)
    });
    decked || slabbed
}
