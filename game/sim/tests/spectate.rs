//! C#'s SpectateTests and the MatchStatsTests that need no match played: SpectateOrder is the
//! single picker of whose eyes the view is in (D13): it reads who is dry from the snapshot and
//! who is doing best from MatchStats, which counts only the match's events. MatchStatsTests'
//! KnockoutCreditUsesTheEventField and StatsComeFromEventsOnly play a match: they are in
//! `match_stats.rs`.

use indexmap::IndexMap;
use sim::match_stats::MatchStats;
use sim::player_state::Cause;
use sim::shared::Shared;
use sim::sim_event::SimEvent;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::spectate_order::SpectateOrder;
use std::sync::Arc;

const COLD: Cause = Cause::Cold;
const LOCAL: i32 = 0;

fn seat_out(tick: i32, seat: i32, place: i32, cause: Cause, by: i32) -> SimEvent {
    SimEvent::seat_out(tick, seat, place, cause, by, -1)
}

/// A snapshot of so many seats with some already in the sea.
fn snapshot(seats: i32, gone: &[i32]) -> Snapshot {
    let entries: Vec<Arc<Snapshot>> = (0..seats)
        .map(|seat| {
            let mut entry = IndexMap::new();
            entry.insert("seat".to_string(), SnapValue::Int(seat));
            entry.insert("out".to_string(), SnapValue::Bool(gone.contains(&seat)));
            Arc::new(entry)
        })
        .collect();
    let mut made = IndexMap::new();
    made.insert("seats".to_string(), SnapValue::Records(Arc::new(entries)));
    made
}

#[test]
fn spectates_the_best_placed_survivor() {
    let stats = Shared::new(MatchStats::new(4, 0));
    let mut order = SpectateOrder::new(LOCAL, stats.clone());
    assert_eq!(
        order.target(&snapshot(4, &[])),
        LOCAL,
        "your own eyes while you are dry"
    );

    // Seat 2 put the local seat out, and seat 3 has landed a shove: seat 2 leads.
    stats.borrow_mut().add(&[
        SimEvent::shove_landed(10, 3, 1),
        SimEvent::shove_landed(20, 2, LOCAL),
        seat_out(30, LOCAL, 4, COLD, 2),
    ]);
    assert_eq!(
        order.target(&snapshot(4, &[LOCAL])),
        2,
        "the knock-out leads"
    );
    stats.borrow_mut().add(&[seat_out(50, 2, 3, COLD, 3)]);
    assert_eq!(
        order.target(&snapshot(4, &[LOCAL, 2])),
        3,
        "its eyes close: the next best"
    );
    stats
        .borrow_mut()
        .add(&[seat_out(70, 3, 2, COLD, -1), SimEvent::match_ended(70, 1)]);
    assert_eq!(
        order.target(&snapshot(4, &[LOCAL, 2, 3])),
        1,
        "the last one dry"
    );
    assert_eq!(
        order.target(&snapshot(4, &[LOCAL, 1, 2, 3])),
        1,
        "held once nobody is dry"
    );
}

#[test]
fn cycle_skips_seats_that_are_out() {
    let stats = Shared::new(MatchStats::new(5, 0));
    let mut order = SpectateOrder::new(LOCAL, stats);
    let dry = snapshot(5, &[]);
    order.cycle(&dry, 1);
    assert_eq!(
        order.target(&dry),
        LOCAL,
        "no cycling away from your own eyes"
    );
    let two_out = snapshot(5, &[LOCAL, 2]);
    assert_eq!(
        order.target(&two_out),
        1,
        "no stats yet: the lowest dry seat"
    );
    order.cycle(&two_out, 1);
    assert_eq!(order.target(&two_out), 3, "next skips seat 2");
    order.cycle(&two_out, 1);
    order.cycle(&two_out, 1);
    assert_eq!(
        order.target(&two_out),
        1,
        "and wraps round past the local seat"
    );
    order.cycle(&two_out, -1);
    assert_eq!(order.target(&two_out), 4, "previous wraps the other way");
    let four_out = snapshot(5, &[LOCAL, 2, 4]);
    assert_eq!(
        order.target(&four_out),
        1,
        "the picked seat went out: back to the best"
    );
    order.cycle(&four_out, -1);
    assert_eq!(order.target(&four_out), 3);
}

#[test]
fn a_replay_cycles_every_seat_out_or_not() {
    assert_eq!(SpectateOrder::every(0, 1, 5), 1);
    assert_eq!(SpectateOrder::every(4, 1, 5), 0, "round past the last");
    assert_eq!(SpectateOrder::every(0, -1, 5), 4, "and back round");
    assert_eq!(SpectateOrder::every(2, 1, 1), 0, "one seat only");
}

/// A watcher has no seat of its own (-1): it starts in the best-placed dry seat's eyes and
/// keeps to them as the standings change, until that seat is out or Q / E moves it.
#[test]
fn a_watcher_keeps_to_the_seat_it_is_in() {
    let stats = Shared::new(MatchStats::new(4, 0));
    let mut order = SpectateOrder::new(-1, stats.clone());
    let dry = snapshot(4, &[]);
    assert_eq!(order.target(&dry), 0, "no stats yet: the lowest dry seat");
    stats.borrow_mut().add(&[SimEvent::shove_landed(10, 2, 1)]);
    assert_eq!(
        order.target(&dry),
        0,
        "seat 2 leads now, but the view stays put"
    );
    order.cycle(&dry, 1);
    assert_eq!(
        order.target(&dry),
        1,
        "every seat cycles: none is the watcher's own"
    );
    order.cycle(&dry, -1);
    order.cycle(&dry, -1);
    assert_eq!(order.target(&dry), 3, "and round the other way");
    stats.borrow_mut().add(&[seat_out(30, 3, 4, COLD, 2)]);
    let three_out = snapshot(4, &[3]);
    assert_eq!(
        order.target(&three_out),
        2,
        "its seat out: the best-placed survivor"
    );
    stats.borrow_mut().add(&[
        SimEvent::shove_landed(40, 1, 0),
        SimEvent::shove_landed(41, 1, 0),
    ]);
    assert_eq!(order.target(&three_out), 2, "and it keeps to that one too");
}

#[test]
fn out_by_names_the_shove_that_sent_a_seat_out() {
    let mut stats = MatchStats::new(6, 0);
    assert_eq!(stats.seats[3].out_by, -1, "nobody, while dry");
    stats.add(&[seat_out(60, 3, 6, COLD, 5), seat_out(90, 2, 5, COLD, -1)]);
    assert_eq!(stats.seats[3].out_by, 5, "the event's credit");
    assert_eq!(stats.seats[2].out_by, -1, "no credit, nobody");
}

#[test]
fn out_cause_says_how_a_seat_went_out() {
    let mut stats = MatchStats::new(3, 0);
    assert_eq!(stats.seats[1].out_cause, Cause::None, "nothing, while dry");
    stats.add(&[
        seat_out(60, 2, 3, COLD, -1),
        seat_out(90, 1, 2, Cause::WithHer, -1),
    ]);
    assert_eq!(stats.seats[2].out_cause, COLD, "the cold took it");
    assert_eq!(
        stats.seats[1].out_cause,
        Cause::WithHer,
        "inside her as she went"
    );
}
