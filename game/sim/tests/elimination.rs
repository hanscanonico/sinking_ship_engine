//! EliminationTests, from the Godot tests/unit/core/test_elimination.gd, test for test.

use crate::common;

use common::{deck, sims, sinking};
use sim::match_state::MatchPhase;
use sim::match_stats::MatchStats;
use sim::player_state::{Cause, PlayerBody};
use sim::sim_event::{EventKind, SimEvent};
use sim::{InputFrame, MatchSim, Ticks, Vec2, Vec3};

/// Just past the starboard edge of the flat deck: nothing underneath.
const OVERBOARD_Z: f64 = 4.5;

fn overboard(sim: &mut MatchSim, seat: i32, x: f64) {
    sims::place(sim, seat, Vec3::new(x, 0.0, OVERBOARD_Z), 0.0);
}

/// Steps until a seat is out; returns every exit and verdict on the way.
fn until_out(sim: &mut MatchSim, seat: usize) -> Vec<SimEvent> {
    let mut events = Vec::new();
    for _ in 0..sims::to_the_cold() {
        events.extend(exits(sims::step_ticks(sim, 1)));
        if sim.state.seats[seat].is_out() {
            break;
        }
    }

    assert!(sim.state.seats[seat].is_out(), "seat {seat} went out");
    events
}

/// Events without the falls: the seats out and the verdict.
fn exits(events: Vec<SimEvent>) -> Vec<SimEvent> {
    events
        .into_iter()
        .filter(|event| event.kind == EventKind::SeatOut || event.kind == EventKind::MatchEnded)
        .collect()
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

fn shove(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, InputFrame::SHOVE, f64::NAN)
}

#[test]
fn standing_as_the_deck_floods_ends_in_the_cold() {
    let flooding = sinking::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [30.0, 2.0, 10.0, 0.0]], 0.0);
    let mut sim = sims::sim(2, Some(flooding), None);
    let rules = std::sync::Arc::clone(&sim.config.rules);
    let at_the_bow = Vec3::new(14.0, 0.0, 0.0);
    sims::place(&mut sim, 0, at_the_bow, 0.0);
    sims::place(&mut sim, 1, Vec3::new(-14.0, 0.0, 0.0), 0.0);
    let mut deep_from = -1;
    for tick in 0..30 * Ticks::RATE {
        let pose = sim.schedule.pose_at(tick);
        if pose.water_height(at_the_bow) - at_the_bow.y >= rules.wade_depth {
            deep_from = tick;
            break;
        }
    }

    assert!(deep_from > 0);
    sims::step_ticks(&mut sim, deep_from);
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Grounded,
        "wading until the water is wade_depth deep"
    );
    let events = sims::step_ticks(&mut sim, 1);
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Swimming,
        "swimming the tick it is"
    );
    assert_eq!(events[0].kind, EventKind::EnteredWater);
    assert_eq!(events[0].seat, 0);
    let events = until_out(&mut sim, 0);
    let bow = &sim.state.seats[0];
    assert_eq!(bow.out_cause, Cause::Cold);
    assert!(
        (bow.out_tick - deep_from - Ticks::from_seconds(rules.cold_meter)).abs() <= 1,
        "a meter of cold later"
    );
    assert_eq!(bow.place, 2);
    assert!(!sim.state.seats[1].is_out(), "the stern is still dry");
    assert_eq!(events[0].kind, EventKind::SeatOut);
    assert_eq!(
        [events[0].seat, events[0].place, events[0].credit],
        [0, 2, -1]
    );
}

/// The last one dry wins the tick it is left alone (ADR 0107), placed first then; play goes on
/// until her sinking is over, and tells no more of the match.
#[test]
fn last_one_dry_wins_as_it_is_left_alone() {
    let mut sim = sims::sim(3, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 2, Vec3::new(-8.0, 0.0, 0.0), 0.0);
    overboard(&mut sim, 1, 6.0);
    let mut events = until_out(&mut sim, 1);
    assert_eq!(sim.state.seats[1].place, 3);
    assert_eq!(sim.state.phase, MatchPhase::Live);
    assert_eq!(sim.state.winner(), -1, "not won while two are in");
    overboard(&mut sim, 2, -8.0);
    events.extend(until_out(&mut sim, 2));
    assert_eq!(sim.state.seats[2].place, 2);
    assert_eq!(sim.state.winner(), 0, "won as it is left alone");
    assert_eq!(sim.state.seats[0].place, 1, "placed first then");
    assert!(sim.is_decided());
    let last = events.last().expect("a verdict");
    assert_eq!(last.kind, EventKind::MatchEnded);
    assert_eq!(
        (last.seat, last.tick),
        (0, sim.state.seats[2].out_tick),
        "on the tick"
    );
    assert_eq!(sim.state.phase, MatchPhase::Live, "and play goes on");
    sim.state.tick = sim.schedule.end_tick() - 1;
    assert!(exits(sims::step_ticks(&mut sim, 2)).is_empty(), "told once");
    assert_eq!(sim.state.phase, MatchPhase::Ended, "over at her end");
    assert_eq!(sim.state.winner(), 0);
    let ended_at = sim.state.tick;
    assert!(
        sims::step_ticks(&mut sim, 10).is_empty(),
        "nothing happens after the end"
    );
    assert_eq!(sim.state.tick, ended_at);
}

#[test]
fn same_tick_exits_share_a_place() {
    let mut sim = sims::sim(4, None, None);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 3, Vec3::new(8.0, 0.0, 0.0), 0.0);
    overboard(&mut sim, 1, -2.0);
    overboard(&mut sim, 2, 2.0);
    let events = until_out(&mut sim, 1);
    assert!(sim.state.seats[2].is_out());
    assert_eq!(sim.state.seats[1].out_tick, sim.state.seats[2].out_tick);
    assert_eq!(sim.state.seats[1].place, 3);
    assert_eq!(sim.state.seats[2].place, 3);
    assert_eq!(events.len(), 2, "two exits, no verdict");
    assert_eq!(sim.state.phase, MatchPhase::Live);
}

#[test]
fn shove_credit_outlasts_the_stagger() {
    // Seat 0 shoves seat 1 toward the starboard edge, through the railing's gap, from far enough
    // that the stagger ends on the deck and the leftover slide carries it over: still seat 0's
    // kill.
    let mut sim = sims::sim(2, None, None);
    let gap = sims::rail_gap(deck::layout("flat_deck").platforms[0].area.end().y);
    sims::place(&mut sim, 0, Vec3::new(gap.x, 0.0, 0.2), 90.0);
    sims::place(&mut sim, 1, Vec3::new(gap.x, 0.0, 1.3), -90.0);
    let mut events = Vec::new();
    let mut hit = false;
    let mut stagger_ended_on_deck = false;
    for tick in 0..sims::to_the_cold() {
        let frame = if tick == 0 { shove(0) } else { idle(0) };
        events.extend(exits(sims::step_frame(&mut sim, frame, 1)));
        let target = &sim.state.seats[1];
        hit = hit || target.is_staggered();
        if hit && !target.is_staggered() && target.body == PlayerBody::Grounded {
            stagger_ended_on_deck = true;
        }

        if target.is_out() {
            break;
        }
    }

    assert!(hit, "the shove landed");
    assert!(stagger_ended_on_deck, "the stagger ran out before the edge");
    assert!(sim.state.seats[1].is_out(), "and the slide carried it over");
    let outs = sims::of(&events, EventKind::SeatOut);
    assert_eq!(
        [outs[0].seat, outs[0].credit],
        [1, 0],
        "credited to the shover"
    );
}

#[test]
fn everyone_out_together_is_a_draw() {
    let mut sim = sims::sim(3, None, None);
    for seat in 0..3 {
        overboard(&mut sim, seat, -6.0 + (6.0 * seat as f64));
    }

    let events = until_out(&mut sim, 0);
    for (seat, player) in sim.state.seats.iter().enumerate() {
        assert!(player.is_out());
        assert_eq!(player.place, 1, "seat {seat} shares the top place");
    }

    assert_eq!(sim.state.phase, MatchPhase::Ended);
    assert_eq!(sim.state.winner(), -1);
    let last = events.last().expect("a verdict");
    assert_eq!(last.kind, EventKind::MatchEnded);
    assert_eq!(last.seat, -1);
}

/// Seats all swimming in a sea that has closed over the flat deck, with so much cold left on their
/// meters.
fn after_the_plunge(colds: &[f64]) -> MatchSim {
    let sunk = sinking::scenario_of(&[[0.0, 5.0, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim_over(colds.len() as i32, sunk, None);
    for (seat, cold) in colds.iter().enumerate() {
        sims::swim(
            &mut sim,
            seat as i32,
            Vec3::new(-9.0 + (3.0 * seat as f64), 0.0, 0.0),
            0.0,
        );
        sim.state.seats[seat].cold = *cold;
    }

    sim
}

fn places(sim: &MatchSim) -> Vec<i32> {
    sim.state.seats.iter().map(|seat| seat.place).collect()
}

#[test]
fn plunge_ties_rank_by_cold_left() {
    let mut sim = after_the_plunge(&[2.0, 3.0, 1.0, 2.0]);
    let events = exits(sims::step_ticks(&mut sim, 1));
    assert_eq!(
        places(&sim),
        vec![2, 1, 4, 2],
        "most cold left first; equal meters share a place"
    );
    assert_eq!(sim.state.phase, MatchPhase::Ended);
    assert_eq!(sim.state.winner(), 1);
    assert!(
        !sim.state.seats[1].is_out(),
        "the warmest is the last one in"
    );
    for seat in [0, 2, 3] {
        assert_eq!(sim.state.seats[seat].out_cause, Cause::Cold);
    }

    let last = events.last().expect("a verdict");
    assert_eq!(last.kind, EventKind::MatchEnded);
    assert_eq!(last.seat, 1);
    let mut tied = after_the_plunge(&[2.5, 1.0, 2.5]);
    sims::step_ticks(&mut tied, 1);
    assert_eq!(tied.state.winner(), -1, "the warmest tied: the sea wins");
    assert_eq!(places(&tied), vec![1, 3, 1]);
}

#[test]
fn out_credit_goes_to_last_shover_within_window() {
    let rules = deck::rules();

    // Shoved through the railing's gap, the target swims until the cold takes it: the shove put
    // it there, so the shover is credited.
    let mut sim = sims::sim(3, None, None);
    let gap = sims::rail_gap(deck::layout("flat_deck").platforms[0].area.end().y);
    sims::place(&mut sim, 0, Vec3::new(gap.x, 0.0, 2.6), 90.0);
    sims::place(&mut sim, 1, Vec3::new(gap.x, 0.0, 3.4), -90.0);
    sims::place(&mut sim, 2, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::step_frame(&mut sim, shove(0), 1);
    sims::step_frame(&mut sim, idle(0), 1);
    let events = until_out(&mut sim, 1);
    assert_eq!(
        [events[0].seat, events[0].credit],
        [1, 0],
        "credited through the swim"
    );

    // Falling overboard, sent by seat 1's shove: credited when it landed less than credit_window
    // before the fall in, not otherwise.
    for landed_at in [0, -Ticks::from_seconds(rules.credit_window)] {
        let mut falling = sims::sim(2, None, None);
        sims::place(&mut falling, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
        overboard(&mut falling, 0, 6.0);
        let body = &mut falling.state.seats[0];
        body.body = PlayerBody::Airborne;
        body.last_hit_by = 1;
        body.last_hit_at = landed_at;
        let events = until_out(&mut falling, 0);
        let credit = if landed_at == 0 { 1 } else { -1 };
        assert_eq!(
            [events[0].seat, events[0].credit],
            [0, credit],
            "landed at tick {landed_at}"
        );
    }
}

/// Seats out on one tick with as much cold left: the drier places higher, and alone at the top it
/// has won, out as it is (#856).
#[test]
fn a_tie_on_the_cold_goes_to_the_drier_seat() {
    let mut sim = after_the_plunge(&[2.5, 1.0, 2.5]);
    sim.state.seats[0].wet_ticks = 90;
    sim.state.seats[2].wet_ticks = 30;
    let events = exits(sims::step_ticks(&mut sim, 1));
    assert_eq!(places(&sim), vec![2, 3, 1]);
    assert!(sim.state.seats[2].is_out(), "the tied warmest all go out");
    assert_eq!(sim.state.winner(), 2, "the drier of them has won");
    let last = events.last().expect("a verdict");
    assert_eq!(last.kind, EventKind::MatchEnded);
    assert_eq!(last.seat, 2);
    let mut stats = MatchStats::new(3, 0);
    stats.add(&events);
    assert_eq!(stats.winner, 2);
    let again = MatchSim::from_snapshot(&sim.snapshot(), &sim.config);
    assert_eq!(again.state.winner(), 2, "the snapshot keeps it");
}

/// As dry as each other too: the one that landed more shoves.
#[test]
fn a_tie_on_the_cold_and_the_swim_goes_to_the_shoves() {
    let mut sim = after_the_plunge(&[2.5, 2.5]);
    sim.state.seats[0].shoves = 4;
    sim.state.seats[1].shoves = 3;
    sims::step_ticks(&mut sim, 1);
    assert_eq!(places(&sim), vec![1, 2]);
    assert_eq!(sim.state.winner(), 0);
}

/// A seat's swum ticks are counted as the match goes.
#[test]
fn swum_ticks_are_counted() {
    let mut sim = sims::sim(2, None, None);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, OVERBOARD_Z + 4.0), 0.0);
    for _ in 0..10 {
        sims::step_ticks(&mut sim, 1);
    }

    assert_eq!(sim.state.seats[0].wet_ticks, 10);
    assert_eq!(sim.state.seats[1].wet_ticks, 0);
}
