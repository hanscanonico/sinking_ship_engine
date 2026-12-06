//! BodiesTests, from the Godot tests/unit/core/test_bodies.gd: bodies push bodies (§6): their
//! circles separate, and a body that runs into another hands over part of its speed — the two part
//! along the line between them as bodies of one mass do, with body_restitution of the speed they
//! closed at — and a staggered body running into one still on its feet at body_impact_speed or more
//! bowls it over: staggered as by a shove, and credited to whatever sent the first.

mod common;

use common::{deck, sims};
use sim::brawl_rules::BrawlRules;
use sim::sim_event::{EventKind, SimEvent};
use sim::{InputFrame, MatchSim, Ticks, Vec2, Vec3};

const SHOVE: i32 = InputFrame::SHOVE;
const BRACE: i32 = InputFrame::BRACE;

fn rules() -> BrawlRules {
    deck::rules()
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

fn pressing(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

#[test]
fn the_rules_part_bodies_between_sticking_and_bouncing() {
    assert!(rules().problems().is_empty(), "the shipped numbers hold");
    let mut springy = rules();
    springy.body_restitution = 1.5;
    assert_eq!(
        springy.problems(),
        vec!["brawl rules: body_restitution must be within 0…1".to_string()]
    );
    let mut touchy = rules();
    touchy.body_impact_speed = 0.0;
    assert_eq!(
        touchy.problems(),
        vec!["brawl rules: body_impact_speed must be positive".to_string()]
    );
}

/// A seat at a point sliding toward the bow at a speed, staggered — as a shove sends a body once
/// its hit-stop is over.
fn sliding(sim: &mut MatchSim, seat: i32, pos: Vec3, speed: f64) {
    sims::place(sim, seat, pos, 0.0);
    let player = &mut sim.state.seats[seat as usize];
    player.vel = Vec3::new(speed, 0.0, 0.0).held();
    player.stagger_ticks = Ticks::from_seconds(rules().stagger);
}

#[test]
fn a_body_running_into_another_hands_over_part_of_its_speed() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    let speed = 6.0;

    // Seat 1 stands a hand's width past seat 0's edge: met within the tick's move.
    sliding(&mut sim, 0, Vec3::new(-5.0, 0.0, 0.0), speed);
    sims::place(
        &mut sim,
        1,
        Vec3::new(-5.0 + (rules.body_radius * 2.0) + 0.05, 0.0, 0.0),
        0.0,
    );
    sims::step_ticks(&mut sim, 1);

    // The slide's friction takes its share before the move: the speed they close at.
    let closing = speed - (rules.stagger_friction * Ticks::SECONDS_PER_TICK);
    let runner = sim.state.seats[0].vel;
    let struck = sim.state.seats[1].vel;
    assert!(
        (runner.x + struck.x - closing).abs() <= 0.0001,
        "the speed is shared, never lost"
    );
    assert!(
        (struck.x - runner.x - closing * rules.body_restitution).abs() <= 0.0001,
        "parting at the restitution"
    );
    assert!(runner.x > 0.0, "the runner goes on, slower");
    assert!(runner.z.abs() <= 0.0001, "along the line between them");
    assert!(struck.z.abs() <= 0.0001);
}

#[test]
fn a_shoved_body_bowls_over_the_body_it_runs_into() {
    let rules = rules();
    let touch = rules.body_radius * 2.0;
    let mut sim = sims::sim(3, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 1, Vec3::new(touch + 0.3, 0.0, 0.0), 180.0);
    let pin_from = Vec3::new((2.0 * touch) + 1.3, 0.0, 0.0).held();
    sims::place(&mut sim, 2, pin_from, 180.0);
    sims::step_frame(&mut sim, pressing(0, Vec2::ZERO, SHOVE), 1);
    let mut bowled: Vec<SimEvent> = Vec::new();
    for _ in 0..Ticks::RATE {
        let events = sims::of(&sims::step_frame(&mut sim, idle(0), 1), EventKind::Bowled);
        if !events.is_empty() && bowled.is_empty() {
            let pin = &sim.state.seats[2];
            assert!(pin.is_staggered(), "knocked off its feet");
            assert_eq!(pin.last_hit_by, 0, "by the shove that sent seat 1");
            let runner = sims::sent(&sim.state.seats[1]).x;
            assert!(
                sims::sent(pin).x > runner,
                "sent on ahead of the one that hit it"
            );
            assert!(runner > 0.0, "which goes on, slower");
        }

        bowled.extend(events);
    }

    assert_eq!(bowled.len(), 1, "one impact");
    assert_eq!(
        [bowled[0].seat, bowled[0].target],
        [2, 1],
        "seat 1 bowls seat 2 over"
    );
    assert!(
        sim.state.seats[2].pos.x - pin_from.x > 1.0,
        "sliding on, a bowling pin"
    );
}

#[test]
fn an_exit_a_bowling_causes_is_credited_to_the_shover() {
    let rules = rules();
    let touch = rules.body_radius * 2.0;
    let edge = deck::layout("flat_deck").platforms[0].area.end().y;
    let gap = sims::rail_gap(edge);
    let mut sim = sims::sim(3, None, None);

    // Seat 0 shoves seat 1 to starboard, into seat 2 standing in the railing's gap.
    let pin_z = edge - rules.body_radius - 0.1;
    let sent_z = pin_z - touch - 1.0;
    sims::place(&mut sim, 2, Vec3::new(gap.x, 0.0, pin_z), 270.0);
    sims::place(&mut sim, 1, Vec3::new(gap.x, 0.0, sent_z), 270.0);
    sims::place(
        &mut sim,
        0,
        Vec3::new(gap.x, 0.0, sent_z - touch - 0.3),
        90.0,
    );
    let mut outs = Vec::new();
    for tick in 0..sims::to_the_cold() {
        let buttons = if tick == 0 { SHOVE } else { 0 };
        let events = sims::step_frame(&mut sim, pressing(0, Vec2::ZERO, buttons), 1);
        outs.extend(sims::of(&events, EventKind::SeatOut));
        if sim.is_over() {
            break;
        }
    }

    let pin_out = outs.iter().rfind(|out| out.seat == 2);
    let pin_out = pin_out.expect("seat 2 goes over the edge and out");
    assert_eq!(pin_out.credit, 0, "credited to the shover who bowled it");
}

#[test]
fn walking_into_a_body_pushes_it_on_without_bowling_it_over() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, 0.0), 0.0);
    let idle_from = Vec3::new(-3.0 + (rules.body_radius * 2.0) + 0.5, 0.0, 0.0).held();
    sims::place(&mut sim, 1, idle_from, 0.0);
    let mut bowled = Vec::new();
    for _ in 0..Ticks::RATE {
        let events = sims::step_frame(&mut sim, pressing(0, Vec2::RIGHT, 0), 1);
        bowled.extend(sims::of(&events, EventKind::Bowled));
        assert!(!sim.state.seats[1].is_staggered(), "a walk is no impact");
    }

    assert!(bowled.is_empty());
    let walker = &sim.state.seats[0];
    let idler = &sim.state.seats[1];
    assert!(
        idler.pos.x - idle_from.x > 1.0,
        "pushed on ahead of the walker"
    );
    assert!(
        (idler.pos.x - walker.pos.x - rules.body_radius * 2.0).abs() <= 0.0001,
        "touching"
    );
}

#[test]
fn a_walker_running_into_a_staggered_body_is_only_stopped_by_it() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);

    // Seat 1 still staggered where it came to rest — from a fall, say — and seat 0 walking into it
    // at full speed, faster than a bowling.
    let rest = Vec3::new(-3.0 + (rules.body_radius * 2.0) + 0.3, 0.0, 0.0).held();
    sims::place(&mut sim, 1, rest, 0.0);
    sim.state.seats[1].stagger_ticks = Ticks::from_seconds(rules.stagger);
    sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, 0.0), 0.0);
    sim.state.seats[0].vel = Vec3::new(rules.walk_speed, 0.0, 0.0).held();
    assert!(
        rules.walk_speed >= rules.body_impact_speed,
        "a walk as fast as an impact"
    );
    let mut bowled = Vec::new();
    for _ in 0..10 {
        let events = sims::step_frame(&mut sim, pressing(0, Vec2::RIGHT, 0), 1);
        bowled.extend(sims::of(&events, EventKind::Bowled));
    }

    assert!(bowled.is_empty(), "nobody is bowled over");
    assert!(
        !sim.state.seats[0].is_staggered(),
        "the walker keeps its feet"
    );
    assert!(sim.state.seats[1].pos.x > rest.x, "and pushes the other on");
}

#[test]
fn bodies_already_off_their_feet_only_part() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sliding(&mut sim, 0, Vec3::new(-5.0, 0.0, 0.0), rules.knockback);
    sims::place(
        &mut sim,
        1,
        Vec3::new(-5.0 + (rules.body_radius * 2.0) + 0.05, 0.0, 0.0),
        0.0,
    );

    // Seat 1 is near the end of a stagger of its own: sent by the same shove, say.
    let left = 5;
    sim.state.seats[1].stagger_ticks = left;
    let events = sims::step_ticks(&mut sim, 1);
    assert!(
        sims::of(&events, EventKind::Bowled).is_empty(),
        "no bowling"
    );
    assert!(
        sim.state.seats[1].vel.x > 0.0,
        "though the speed is handed on"
    );
    assert_eq!(
        sim.state.seats[1].stagger_ticks,
        left - 1,
        "and its stagger runs on as it was"
    );
    assert_eq!(
        sim.state.seats[0].stagger_ticks,
        Ticks::from_seconds(rules.stagger) - 1
    );
}

#[test]
fn a_front_brace_takes_the_speed_but_keeps_its_feet() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(
        &mut sim,
        1,
        Vec3::new(-5.0 + (rules.body_radius * 2.0) + 0.05, 0.0, 0.0),
        180.0,
    );
    let planted = pressing(1, Vec2::ZERO, BRACE);
    sims::step_frame(&mut sim, planted, 1);
    assert!(sim.state.seats[1].bracing, "planted, facing the one coming");
    sliding(&mut sim, 0, Vec3::new(-5.0, 0.0, 0.0), rules.knockback);
    let events = sims::step_frame(&mut sim, planted, 1);
    let braced = &sim.state.seats[1];
    assert!(
        sims::of(&events, EventKind::Bowled).is_empty(),
        "not bowled over"
    );
    assert!(!braced.is_staggered());
    assert!(braced.bracing, "still planted");
    assert!(braced.vel.x > 0.0, "though it takes its share of the speed");
}

#[test]
fn a_body_frozen_in_a_hit_stop_takes_no_part() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    let speed = 6.0;
    sliding(&mut sim, 0, Vec3::new(-5.0, 0.0, 0.0), speed);
    sims::place(
        &mut sim,
        1,
        Vec3::new(-5.0 + (rules.body_radius * 2.0) + 0.05, 0.0, 0.0),
        0.0,
    );
    sim.state.seats[1].freeze(Vec3::new(-1.0, 0.0, 0.0), 3);
    let events = sims::step_ticks(&mut sim, 1);
    let frozen = &sim.state.seats[1];
    assert!(frozen.is_frozen());
    assert!(
        (sims::sent(frozen).x + 1.0).abs() <= 0.0001,
        "the stop holds what it held"
    );
    assert!(!frozen.is_staggered(), "nor is it bowled over");
    assert!(sims::of(&events, EventKind::Bowled).is_empty());
    let kept = speed - (rules.stagger_friction * Ticks::SECONDS_PER_TICK);
    assert!(
        (sim.state.seats[0].vel.x - kept).abs() <= 0.0001,
        "the runner keeps its speed"
    );
}
