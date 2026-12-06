//! CargoMomentumTests, from the Godot tests/unit/core/test_cargo_momentum.gd, test for test. Cargo
//! keeps its momentum (§6, SH10): a crate running into another hands it its speed by their masses —
//! parting with crate_restitution of the speed they met at, from crate_impact_speed up, and going
//! on together below it — and its shover with it; a staggered body slamming into a crate at
//! crate_impact_speed or more sends it sliding the same way, the crate credited to the shove that
//! sent the body. A body on its feet leans on a crate as on a wall: a laden crate does not give to
//! a walk.

mod common;

use common::{deck, sims};
use sim::ship_prop::ShipProp;
use sim::{InputFrame, MatchSim, Ticks, Vec2, Vec3};

fn crate_prop() -> ShipProp {
    deck::layout("steamer").props[0].clone()
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

/// The flat deck on an even keel carrying a crate at each of some points, with so many seats
/// standing well clear astern.
fn crates(seats: i32, at: &[Vec3]) -> MatchSim {
    let props = at.iter().map(|point| deck::crate_at(*point)).collect();
    let mut sim = sims::sim(seats, None, Some(deck::crated(props, None)));
    for seat in 0..seats {
        sims::place(
            &mut sim,
            seat,
            Vec3::new(-12.0, 0.0, -3.0 + (seat as f64 * 1.5)),
            0.0,
        );
    }

    sim
}

/// Two crates on the deck toward the bow, the second two centimetres past the first's side — met
/// within the tick's move — the first sliding into it at a speed.
fn crate_into_crate(speed: f64) -> MatchSim {
    let touch = crate_prop().radius * 2.0;
    let mut sim = crates(
        1,
        &[
            Vec3::new(-2.0, 0.0, 0.0),
            Vec3::new(-2.0 + touch + 0.02, 0.0, 0.0),
        ],
    );
    sim.state.props[0].vel = Vec3::new(speed, 0.0, 0.0).held();
    sim
}

#[test]
fn a_crate_running_into_another_hands_it_its_speed() {
    let rules = deck::rules();
    let speed = 3.0;
    let mut sim = crate_into_crate(speed);
    sims::step_ticks(&mut sim, 1);

    // The deck's friction takes its share before the move: the speed they meet at.
    let meeting = speed - (crate_prop().friction * Ticks::SECONDS_PER_TICK);
    assert!(meeting >= rules.crate_impact_speed, "an impact");
    let runner = sim.state.props[0].vel;
    let struck = sim.state.props[1].vel;

    // The two crates weigh the same: what one loses, the other gains.
    assert!(
        (runner.x + struck.x - meeting).abs() <= 0.0001,
        "the speed is shared, never lost"
    );
    assert!(
        (struck.x - runner.x - meeting * rules.crate_restitution).abs() <= 0.0001,
        "parting at the restitution"
    );
    assert!(runner.x > 0.0, "the runner goes on, slower: no dead stop");
    assert!(struck.z.abs() <= 0.0001, "along the line between them");
}

#[test]
fn a_slow_crate_pushes_another_on_with_it() {
    let rules = deck::rules();
    let speed = 1.5;
    let mut sim = crate_into_crate(speed);
    sims::step_ticks(&mut sim, 1);
    let meeting = speed - (crate_prop().friction * Ticks::SECONDS_PER_TICK);
    assert!(meeting < rules.crate_impact_speed, "no impact");
    assert!(
        (sim.state.props[0].vel.x - meeting * 0.5).abs() <= 0.0001,
        "they go on together"
    );
    assert!((sim.state.props[1].vel.x - meeting * 0.5).abs() <= 0.0001);
}

#[test]
fn a_shoved_crate_passes_its_shover_on_to_the_crate_it_hits() {
    let rules = deck::rules();
    let radius = crate_prop().radius;
    let first = Vec3::new(rules.body_radius + radius + 0.3, 0.0, 0.0).held();
    let second = (first + Vec3::new((radius * 2.0) + 0.5, 0.0, 0.0).held()).held();
    let mut sim = crates(1, &[first, second]);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    let struck = &sim.state.props[1];
    assert!(struck.pos.x > second.x, "the second crate is sent sliding");
    assert_eq!(
        struck.shoved_by, 0,
        "and whoever shoved the first is what sent it"
    );
}

#[test]
fn a_flying_body_slams_a_crate_into_a_slide() {
    let rules = deck::rules();
    let crate_at = Vec3::new(-2.0, 0.0, 0.0);
    let mut sim = crates(2, &[crate_at]);
    let speed = rules.knockback;
    sims::place(
        &mut sim,
        0,
        crate_at - Vec3::new(rules.body_radius + crate_prop().radius + 0.05, 0.0, 0.0),
        0.0,
    );
    let body = &mut sim.state.seats[0];
    body.vel = Vec3::new(speed, 0.0, 0.0).held();
    body.stagger_ticks = Ticks::from_seconds(rules.stagger);

    // Seat 1's shove sent it, a tick ago.
    body.last_hit_by = 1;
    body.last_hit_at = 0;
    sims::step_ticks(&mut sim, 1);
    let dt = Ticks::SECONDS_PER_TICK;
    let meeting = speed - (rules.stagger_friction * dt);
    let mass = crate_prop().mass;
    let total = mass + rules.body_mass;
    let sent = (1.0 + rules.crate_restitution) * rules.body_mass / total * meeting;

    // The cargo steps after the bodies: the deck's friction has had its share of the tick.
    let crate_vel = sim.state.props[0].vel;
    let slid = crate_vel.x + (crate_prop().friction * dt);
    assert!(
        (slid - sent).abs() <= 0.0001,
        "the crate takes its share, by the masses"
    );
    let momentum = (sim.state.seats[0].vel.x * rules.body_mass) + (slid * mass);
    assert!(
        (momentum - meeting * rules.body_mass).abs() <= 0.001,
        "and none is lost"
    );
    assert_eq!(
        sim.state.props[0].shoved_by, 1,
        "credited to the shove that sent the body"
    );
    sims::step_ticks(&mut sim, Ticks::RATE);
    assert!(
        sim.state.props[0].pos.x > crate_at.x + 0.5,
        "sliding on down the deck"
    );
}

#[test]
fn a_walker_leans_on_a_crate_as_on_a_wall() {
    let rules = deck::rules();
    let crate_at = Vec3::new(-2.0, 0.0, 0.0);
    let mut sim = crates(1, &[crate_at]);
    sims::place(
        &mut sim,
        0,
        crate_at - Vec3::new(rules.body_radius + crate_prop().radius + 1.0, 0.0, 0.0),
        0.0,
    );
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
        Ticks::RATE,
    );
    let moved = &sim.state.props[0];
    assert_eq!(moved.pos, crate_at, "a walk does not move a laden crate");
    assert_eq!(moved.vel, Vec3::ZERO);
    let touching = crate_at.x - rules.body_radius - crate_prop().radius;
    assert!(
        (sim.state.seats[0].pos.x - touching).abs() <= 0.0001,
        "the walker stands against it"
    );
}
