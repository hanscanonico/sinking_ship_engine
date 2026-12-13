//! Her furniture cuts off no room the reference left in reach (ADR 0134).

use crate::common;

use common::bots::{dry, graph_of};
use common::deck;
use sim::{ShipLayout, Surfaces};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Every room a body walking dry from her first spawn can reach.
fn reached(layout: ShipLayout) -> BTreeSet<i32> {
    let layout = Arc::new(layout);
    let graph = graph_of(&layout);
    let start = layout.spawns[0];
    let surface =
        graph
            .borrow()
            .surfaces()
            .borrow()
            .under(start, deck::rules().step_height, Surfaces::NONE);
    assert_ne!(surface, Surfaces::NONE, "her first spawn stands on nothing");
    let pose = dry(&layout);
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

#[test]
fn every_room_she_had_in_reach_is_in_reach_furnished() {
    let ours = reached(deck::layout("titanic"));
    let theirs = reached(common::on_reference(|| deck::layout("titanic")));
    let layout = deck::layout("titanic");
    let lost: Vec<String> = theirs
        .difference(&ours)
        .map(|&room| format!("{room} {}", layout.rooms[room as usize].name))
        .collect();
    assert!(
        theirs.len() > 1000,
        "the reference's rooms in reach: {}",
        theirs.len()
    );
    assert!(lost.is_empty(), "rooms her furniture cut off: {lost:?}");
}
