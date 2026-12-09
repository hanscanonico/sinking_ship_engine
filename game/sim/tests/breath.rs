//! BreathTests, from the Godot tests/unit/core/test_breath.gd, test for test. The breath (#861): a
//! swimmer's runs out with its head under the water — held down by a deck with no air under it,
//! or dunked on the way in — and comes back with its head in the air; the cold is the water's on
//! its body, whatever its head is in. A seat whose breath runs out drowns.

mod common;

use std::sync::Arc;

use common::{bots, deck, matches, sims};
use indexmap::IndexMap;
use sim::match_transcript::MatchTranscript;
use sim::player_state::{Cause, PlayerBody, PlayerState};
use sim::sim_math::SimMath;
use sim::{MatchSim, Ticks, Vec3};

/// The steamer held with her forward hold flooded to the deck over it, and the 'tween deck over
/// that so full — 1 for none of its air left: seat 1 on deck, seat 0 swimming in the hold, under
/// the 'tween deck.
fn in_the_flooded_hold(over: Vec<f64>) -> MatchSim {
    let steamer = deck::layout("steamer");
    let mut config = sims::config(2, None, 1, Some(steamer.clone()));
    config.bonus_rules = Some(Arc::new(matches::bonus_rules_of(600.0, 45.0, 0.0, 2, None)));
    let mut sim = MatchSim::create(&Arc::new(config));
    let full = vec![1.0];
    let flooded: IndexMap<&str, Vec<f64>> = IndexMap::from([
        ("hold", full.clone()),
        ("hold_bilge", full.clone()),
        ("hold_wing_p", full.clone()),
        ("hold_wing_s", full.clone()),
        ("forepeak", full),
        ("hold_fwd_top", over),
        ("engine_room", vec![-1.0]),
    ]);
    bots::hold(&mut sim, &bots::flooded(&steamer, 1.0, &flooded));
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sim
}

/// Seat 0 of InTheFloodedHold, the hold full to the 'tween deck's planks: come to rest with its
/// head against them, no air over it.
fn held_under() -> MatchSim {
    let mut sim = in_the_flooded_hold(vec![1.0]);
    sims::swim(&mut sim, 0, Vec3::new(9.0, 0.0, 0.0), 0.0);
    let swimmer = &mut sim.state.seats[0];
    swimmer.pos = swimmer.pos.with_y(-2.0);
    sims::step_ticks(&mut sim, Ticks::RATE);
    let rules = Arc::clone(&sim.config.rules);
    let swimmer = &mut sim.state.seats[0];
    swimmer.cold = rules.cold_meter;
    swimmer.breath = rules.breath_meter;
    sim
}

#[test]
fn a_match_starts_on_a_full_breath() {
    let sim = sims::sim(2, None, None);
    assert_eq!(sim.state.seats[0].breath, deck::rules().breath_meter);
}

#[test]
fn afloat_the_cold_drains_and_the_breath_does_not() {
    let rules = deck::rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sims::step_ticks(&mut sim, Ticks::RATE);
    let swimmer = &sim.state.seats[0];
    assert_eq!(
        swimmer.breath, rules.breath_meter,
        "its head rides above the sea"
    );
    assert!(
        (rules.cold_meter - swimmer.cold - 1.0).abs() <= 0.0001,
        "a second colder"
    );
}

#[test]
fn a_fall_into_the_sea_takes_a_breath_that_comes_back() {
    let rules = deck::rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 0, Vec3::new(6.0, 0.0, 4.5), 0.0);
    let mut least = f64::INFINITY;
    for _ in 0..4 * Ticks::RATE {
        sims::step_ticks(&mut sim, 1);
        least = SimMath::min(least, sim.state.seats[0].breath);
    }

    let swimmer = &sim.state.seats[0];
    assert_eq!(swimmer.body, PlayerBody::Swimming, "in the sea");
    assert!(
        least < rules.breath_meter,
        "dunked on the way in, its head went under"
    );
    assert!(least > 0.0, "not for long");
    assert_eq!(
        swimmer.breath, rules.breath_meter,
        "afloat again, it has its breath back"
    );
}

#[test]
fn held_under_a_deck_the_breath_runs_out() {
    let rules = deck::rules();
    let mut sim = held_under();
    sims::step_ticks(&mut sim, Ticks::RATE);
    let swimmer = &sim.state.seats[0];
    assert!(
        (rules.breath_meter - swimmer.breath - 1.0).abs() <= 0.0001,
        "a second of it gone"
    );
    assert!(
        (rules.cold_meter - swimmer.cold - 1.0).abs() <= 0.0001,
        "and a second colder"
    );
}

#[test]
fn a_seat_out_of_breath_drowns() {
    let mut sim = held_under();
    sim.state.seats[0].breath = Ticks::SECONDS_PER_TICK;
    let events = sims::step_ticks(&mut sim, 1);
    let swimmer = &sim.state.seats[0];
    assert!(swimmer.is_out(), "out");
    assert_eq!(
        swimmer.out_cause,
        Cause::Drowned,
        "drowned, with cold to spare"
    );
    let outs = events
        .iter()
        .filter(|event| event.cause == Cause::Drowned)
        .count();
    assert_eq!(outs, 1, "and the event says so");
    assert_eq!(MatchTranscript::CAUSES[Cause::Drowned as usize], "drowned");
}

#[test]
fn out_of_both_on_one_tick_the_cold_has_it() {
    let mut sim = held_under();
    sim.state.seats[0].breath = Ticks::SECONDS_PER_TICK;
    sim.state.seats[0].cold = Ticks::SECONDS_PER_TICK;
    sims::step_ticks(&mut sim, 1);
    assert_eq!(sim.state.seats[0].out_cause, Cause::Cold);
}

#[test]
fn in_a_pocket_the_breath_holds() {
    let rules = deck::rules();
    let mut sim = in_the_flooded_hold(vec![0.2, 0.8]);
    sims::swim(&mut sim, 0, Vec3::new(13.5, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut sim, Ticks::RATE);
    let swimmer = &sim.state.seats[0];
    let head = (swimmer.pos + (Vec3::UP * rules.head_height())).held();
    assert!(sim.pose().in_pocket(head), "its head in the trapped air");
    let swimmer = &sim.state.seats[0];
    assert_eq!(swimmer.breath, rules.breath_meter, "air to breathe");
    assert!(
        swimmer.cold < rules.cold_meter,
        "though the water is as cold"
    );
}

#[test]
fn the_breath_comes_back_at_its_own_rate_on_deck() {
    let rules = deck::rules();
    let mut sim = sims::sim(2, None, None);
    sim.state.seats[0].breath = 0.5;
    sims::step_ticks(&mut sim, Ticks::RATE / 2);
    assert!((sim.state.seats[0].breath - (0.5 + (rules.breath_regen * 0.5))).abs() <= 0.0001);
    sims::step_ticks(
        &mut sim,
        Ticks::from_seconds(rules.breath_meter / rules.breath_regen),
    );
    assert_eq!(
        sim.state.seats[0].breath, rules.breath_meter,
        "and no fuller than full"
    );
}

#[test]
fn double_life_fills_the_breath_again() {
    let rules = deck::rules();
    let mut sim = held_under();
    let swimmer = &mut sim.state.seats[0];
    swimmer.bonuses = vec![0];
    swimmer.breath = Ticks::SECONDS_PER_TICK;
    swimmer.cold = 1.0;
    sims::step_ticks(&mut sim, 1);
    let swimmer = &sim.state.seats[0];
    assert!(!swimmer.is_out(), "its spare life had it");
    assert_eq!(swimmer.breath, rules.breath_meter, "a full breath");
    assert_eq!(swimmer.cold, rules.cold_meter, "and a full meter of cold");
    assert!(swimmer.bonuses.is_empty(), "spent");
}

#[test]
fn a_snapshot_keeps_the_breath() {
    let mut sim = held_under();
    sims::step_ticks(&mut sim, Ticks::RATE);
    let breath = sim.state.seats[0].breath;
    let again = PlayerState::from_dict(&sim.state.seats[0].to_dict());
    assert_eq!(again.breath, breath);
}
