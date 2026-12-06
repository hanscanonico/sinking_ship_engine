//! FunnelStrikeTests, from the Godot tests/unit/core/test_funnel_strike.gd. A funnel coming down
//! knocks down every body in the strip it lands across on the tick it lands (SH31, D12): a rule, as
//! a crate's impact is — staggered, sent out of the strip to the side its centre is on, no brace
//! taking anything off — and nothing else.

mod common;

use std::sync::Arc;

use common::{deck, sims};
use sim::sim_event::EventKind;
use sim::sinking::ship_fitting::{FittingKind, ShipFitting};
use sim::{FunnelFall, Hazards, MatchSim, Ticks, Vec2, Vec3};

const SEED: i64 = 1701;

/// A funnel 5 m tall and 0.5 m round standing at the flat deck's middle, falling toward her bow
/// and landing on a tick.
fn fall(tick: i32) -> FunnelFall {
    let funnel = ShipFitting {
        kind: FittingKind::Funnel,
        name: "funnel".into(),
        base: Vec3::ZERO,
        height: 5.0,
        radius: 0.5,
        ..ShipFitting::default()
    };
    FunnelFall::new(&funnel, Vec2::new(1.0, 0.0), tick - 60, tick - 30, tick)
}

#[test]
fn bodies_in_the_strip_are_knocked_down_as_it_lands() {
    let rules = deck::rules();
    let mut sim = MatchSim::create(&Arc::new(sims::config(4, None, SEED, None)));
    sims::place(&mut sim, 0, Vec3::new(2.0, 0.0, 0.3), 0.0);
    sims::place(&mut sim, 1, Vec3::new(4.0, 0.0, -0.4), 0.0);
    sims::place(&mut sim, 2, Vec3::new(2.0, 0.0, 2.5), 0.0);
    sims::place(&mut sim, 3, Vec3::new(7.0, 0.0, 0.0), 0.0);
    sim.state.seats[1].bracing = true;
    let mut hazards = Hazards::new(Arc::clone(&sim.config), sim.surfaces.clone(), 0, None, None);
    let tick = sim.state.tick;
    let mut pose = (*sim.pose()).clone();
    pose.falls = vec![fall(tick + 1)];
    let pose = Arc::new(pose);
    let mut events = Vec::new();
    hazards.step(&mut sim.state, &pose, tick, &mut events);
    assert_eq!(events.len(), 0, "nothing before it lands");
    hazards.step(&mut sim.state, &pose, tick + 1, &mut events);
    let struck: Vec<i32> = events
        .iter()
        .filter(|event| event.kind == EventKind::KnockedDown)
        .map(|event| event.seat)
        .collect();
    assert_eq!(struck, vec![0, 1], "the two in its strip, in seat order");
    let stagger = Ticks::from_seconds(rules.struck_stagger);
    for seat in [0, 1] {
        let player = &sim.state.seats[seat];
        assert_eq!(player.stagger_ticks, stagger, "seat {seat} staggered");
        assert!(!player.bracing, "seat {seat}'s brace broken");
        let sent = if player.is_frozen() {
            player.held_vel
        } else {
            player.vel
        };
        let aside = if player.pos.z > 0.0 { 1.0 } else { -1.0 };
        assert!(
            (sent.z - aside * rules.struck_knockback).abs() <= 1e-4,
            "out to its side"
        );
        assert!(sent.x.abs() <= 1e-4, "never along the strip");
    }

    for seat in [2, 3] {
        assert_eq!(
            sim.state.seats[seat].stagger_ticks, 0,
            "seat {seat} clear of it"
        );
    }
}
