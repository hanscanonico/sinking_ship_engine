//! A body the water wet is wet after it: heavier, colder, slipping further, until dry (ADR 0160).

use crate::common;

use std::sync::Arc;

use common::{deck, sims, sinking};
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerBody;
use sim::sim_math::SimMath;
use sim::vec2::Vec2;
use sim::{MatchSim, Ticks, Vec3};

fn on_a_dry_deck(rules: &BrawlRules, soak: f64) -> MatchSim {
    let mut config = sims::config(1, None, 1, None);
    config.rules = Arc::new(rules.clone());
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
    sim.state.seats[0].soak = soak;
    sim
}

#[test]
fn a_wader_is_wet_as_far_up_as_it_stands_in_it() {
    let rules = deck::rules();
    let flooded = sinking::scenario_of(&[[0.0, 0.4 + 0.45, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(1, Some(flooded), Some(sims::low_deck(0.4)));
    sims::place(&mut sim, 0, Vec3::new(-4.0, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut sim, 2);
    let wader = &sim.state.seats[0];
    assert_eq!(wader.body, PlayerBody::Grounded);
    let share = 0.45 / rules.body_height;
    assert!((wader.soak - share).abs() < 0.02, "{}", wader.soak);
}

#[test]
fn a_swimmer_is_soaked_through() {
    let mut sim = sims::sim(2, None, None);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sims::step_ticks(&mut sim, 2);
    assert_eq!(sim.state.seats[0].soak, 1.0);
}

#[test]
fn it_dries_on_deck_in_soak_dries() {
    let rules = deck::rules();
    let mut sim = on_a_dry_deck(&rules, 1.0);
    sims::step_ticks(&mut sim, Ticks::from_seconds(rules.soak_dries * 0.5));
    assert!((sim.state.seats[0].soak - 0.5).abs() < 0.01);
    sims::step_ticks(&mut sim, Ticks::from_seconds(rules.soak_dries * 0.5) + 2);
    assert_eq!(sim.state.seats[0].soak, 0.0);
}

/// Planar speed after a second's walk, then how far it slides once let go.
fn walked(rules: &BrawlRules, soak: f64) -> (f64, f64) {
    let mut sim = on_a_dry_deck(rules, soak);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
        Ticks::RATE,
    );
    let walker = &sim.state.seats[0];
    let speed = Vec2::new(walker.vel.x, walker.vel.z).length();
    let from = walker.pos.x;
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, 0, f64::NAN),
        Ticks::RATE,
    );
    (speed, sim.state.seats[0].pos.x - from)
}

#[test]
fn soaked_it_runs_slower_and_stops_later() {
    let rules = deck::rules();
    let (dry, stops) = walked(&rules, 0.0);
    let (wet, slides) = walked(&rules, 1.0);
    let slowed = rules.walk_speed * (1.0 - rules.soak_slow);
    assert!((dry - rules.walk_speed).abs() < 0.01);
    assert!(
        (wet - slowed).abs() < 0.1,
        "{wet} of {slowed}, a second drier"
    );
    assert!(slides > stops * 1.05, "{slides} after {stops}");
}

#[test]
fn soaked_it_warms_slower() {
    let rules = deck::rules();
    let warmed = |soak: f64| {
        let mut sim = on_a_dry_deck(&rules, soak);
        sim.state.seats[0].cold = 1.0;
        sims::step_ticks(&mut sim, Ticks::RATE);
        sim.state.seats[0].cold - 1.0
    };
    assert!(SimMath::abs(warmed(0.0) - rules.cold_regen) < 0.001);
    assert!(warmed(1.0) < rules.cold_regen * (1.0 - rules.soak_chill) + 0.02);
}

#[test]
fn with_no_time_to_dry_nothing_is_soaked() {
    let mut rules = deck::rules();
    rules.soak_dries = 0.0;
    let mut config = sims::config(1, None, 1, None);
    config.rules = Arc::new(rules);
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sims::step_ticks(&mut sim, 5);
    assert_eq!(sim.state.seats[0].soak, 0.0);
}
