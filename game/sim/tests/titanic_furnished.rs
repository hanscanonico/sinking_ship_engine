//! Her furniture cuts off no room the reference left in reach (ADR 0134).

use crate::common;

use common::bots::{dry, graph_of};
use common::deck;
use sim::sim_math::SimMath;
use sim::{ShipLayout, ShipRoom, Surfaces};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Stores her finer stern has no room for, a hall renamed (ADR 0392), a niche under a stair (0404).
const GONE: usize = 6;

/// Every room a body walking dry from her first spawn can reach.
fn reached(layout: &Arc<ShipLayout>) -> BTreeSet<i32> {
    let graph = graph_of(layout);
    let start = layout.spawns[0];
    let surface =
        graph
            .borrow()
            .surfaces()
            .borrow()
            .under(start, deck::rules().step_height, Surfaces::NONE);
    assert_ne!(surface, Surfaces::NONE, "her first spawn stands on nothing");
    let pose = dry(layout);
    let mut found = graph
        .borrow_mut()
        .search(start, surface, &pose, false, false, None);
    let zones: Vec<i32> = found
        .reached()
        .iter()
        .enumerate()
        .filter(|(_, &reach)| reach == 1)
        .map(|(zone, _)| zone as i32)
        .collect();
    let graph = graph.borrow();
    zones
        .into_iter()
        .map(|zone| graph.room_of(zone))
        .filter(|&room| room >= 0)
        .collect()
}

/// Of one floor, over much the same plan: their numbers are not the same.
fn is_the_same(a: &ShipRoom, b: &ShipRoom) -> bool {
    let (low, high) = (a.area.position, a.area.end());
    let (other_low, other_high) = (b.area.position, b.area.end());
    let along = SimMath::min(high.x, other_high.x) - SimMath::max(low.x, other_low.x);
    let across = SimMath::min(high.y, other_high.y) - SimMath::max(low.y, other_low.y);
    a.floor_height == b.floor_height
        && along > 0.0
        && along * across > 0.2 * a.area.size.x * a.area.size.y
}

/// The room of its name, else what a renamed one is now (ADR 0412).
fn now(layout: &ShipLayout, theirs: &ShipRoom) -> Option<usize> {
    let mut same = (0..layout.rooms.len()).filter(|&r| is_the_same(theirs, &layout.rooms[r]));
    let first = same.clone().next();
    same.find(|&r| layout.rooms[r].name == theirs.name)
        .or(first)
}

#[test]
fn every_room_she_had_in_reach_is_in_reach_furnished() {
    let layout = Arc::new(deck::layout("titanic"));
    let reference = Arc::new(common::on_reference(|| deck::layout("titanic")));
    let (ours, theirs) = (reached(&layout), reached(&reference));
    assert!(
        theirs.len() > 1000,
        "the reference's rooms in reach: {}",
        theirs.len()
    );
    let (mut lost, mut gone) = (Vec::new(), Vec::new());
    for &room in &theirs {
        let theirs = &reference.rooms[room as usize];
        match now(&layout, theirs) {
            Some(room) if !ours.contains(&(room as i32)) => lost.push(&theirs.name),
            Some(_) => {}
            None => gone.push(format!("{} at {:?}", theirs.name, theirs.area)),
        }
    }
    assert!(lost.is_empty(), "rooms her furniture cut off: {lost:?}");
    assert!(gone.len() <= GONE, "rooms no longer hers: {gone:#?}");
}
