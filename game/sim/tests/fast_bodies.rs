//! Bodies at speeds no limit bounds (ADR 0110): however fast a stack of Sprints or High jumps or
//! a shove sends a body, it never ends up through a wall, a floor, a deck over it or a railing.

use crate::common;

use common::{deck, matches, sims};
use sim::bonus_kind::BonusKind;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::ShipLayout;
use std::sync::Arc;

fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

/// The flat deck with one wall across it, x `at` to `at + thick`, z −3…3, 3 m high.
fn walled(at: f64, thick: f64) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.blockers = vec![ShipBlocker {
        area: Rect2::new(Vec2::new(at, -3.0), Vec2::new(thick, 6.0)),
        bottom: 0.0,
        top: 3.0,
        ..ShipBlocker::default()
    }];
    layout
}

/// A match on a layout, seat 0 holding `count` of a kind.
fn stacked(kind: Arc<BonusKind>, count: usize, layout: ShipLayout) -> MatchSim {
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(vec![kind]));
    let mut made = sims::bonus_sim(Some(rules), 1, Some(layout), None);
    made.state.seats[0].bonuses = vec![0; count];
    made
}

/// Speeds from a walk to far past anything the rules give, metres a second.
const SPEEDS: [f64; 12] = [
    5.0, 11.8, 12.0, 23.5, 24.0, 40.0, 75.0, 120.0, 233.0, 480.0, 1000.0, 3000.0,
];

#[test]
fn a_body_sent_at_any_speed_never_passes_a_thin_wall() {
    // The thinnest walls her layouts have, 1.2 cm and 10 cm, met from afar or touching.
    for thick in [0.0122, 0.1] {
        for &speed in &SPEEDS {
            for start in [-2.0, 2.0, 2.37, 2.6] {
                let mut sim = sims::sim(1, None, Some(walled(3.0, thick)));
                sims::place(&mut sim, 0, Vec3::new(start, 0.0, 0.0), 0.0);
                let player = &mut sim.state.seats[0];
                player.vel = Vec3::new(speed, 0.0, 0.0);
                player.stagger_ticks = Ticks::RATE * 10;
                sims::step_ticks(&mut sim, 3);
                let player = &sim.state.seats[0];
                assert!(
                    player.pos.x < 3.0,
                    "{speed} m/s from {start} at a {thick} m wall: through to {}",
                    player.pos.x
                );
            }
        }
    }
}

#[test]
fn twenty_sprints_run_into_a_wall_and_a_railing_and_go_through_neither() {
    let sprint = matches::bonus_kind_named("sprint");
    let mut walled_in = stacked(Arc::clone(&sprint), 20, walled(3.0, 0.1));
    sims::place(&mut walled_in, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::step_frame(&mut walled_in, frame(0, Vec2::RIGHT, 0), Ticks::RATE);
    assert!(walled_in.state.seats[0].pos.x < 3.0, "short of the wall");

    let mut railed = stacked(sprint, 20, deck::layout("flat_deck"));
    sims::place(&mut railed, 0, Vec3::new(-8.0, 0.0, -3.0), 90.0);
    sims::step_frame(&mut railed, frame(0, Vec2::new(0.0, 1.0), 0), Ticks::RATE);
    let player = &railed.state.seats[0];
    assert_eq!(player.body, PlayerBody::Grounded, "aboard");
    assert!(player.pos.z < 4.0, "inside the rail: {}", player.pos.z);
}

#[test]
fn twenty_high_jumps_never_put_a_head_through_a_deck_nor_feet_through_a_floor() {
    let rules = matches::rules();
    let high = matches::bonus_kind_named("high_jump");

    // Under the steamer's main deck, on her lower deck 2.6 m down.
    let mut below = stacked(Arc::clone(&high), 20, deck::layout("steamer"));
    sims::place(&mut below, 0, Vec3::new(-9.0, -2.6, 0.0), 0.0);
    let jump = frame(0, Vec2::ZERO, InputFrame::JUMP);
    sims::step_frame(&mut below, jump, 1);
    for _ in 0..Ticks::RATE * 3 {
        sims::step_frame(&mut below, frame(0, Vec2::ZERO, 0), 1);
        let feet = below.state.seats[0].pos.y;
        assert!(
            feet <= -rules.body_height + 1e-6,
            "head through the deck: {feet}"
        );
        assert!(feet >= -2.6 - 1e-6, "feet through the floor: {feet}");
    }

    // On the open deck: up some 13 m and back, onto the deck and not through it, running fore.
    let mut open = stacked(high, 20, deck::layout("flat_deck"));
    sims::place(&mut open, 0, Vec3::new(-12.0, 0.0, 0.0), 0.0);
    sims::step_frame(&mut open, frame(0, Vec2::RIGHT, InputFrame::JUMP), 1);
    let mut apex: f64 = 0.0;
    for _ in 0..Ticks::RATE * 5 {
        sims::step_frame(&mut open, frame(0, Vec2::RIGHT, 0), 1);
        let player = &open.state.seats[0];
        apex = SimMath::max(apex, player.pos.y);
        assert!(player.pos.y >= -1e-6, "through the deck: {}", player.pos.y);
    }

    assert!(apex > 10.0, "up some 13 m: {apex}");
    assert_eq!(open.state.seats[0].body, PlayerBody::Grounded, "landed");
}

#[test]
fn a_fall_at_any_speed_lands_on_a_top_it_crosses() {
    // A box 0.8 m high at x 4…14: thrown down at it on a slant that crosses its top over it,
    // at metres a tick, a body lands on the top (and slides on at its speed), never passing
    // into or through it.
    let mut layout = deck::layout("flat_deck");
    layout.blockers = vec![ShipBlocker {
        area: Rect2::new(Vec2::new(4.0, -2.0), Vec2::new(10.0, 4.0)),
        bottom: 0.0,
        top: 0.8,
        ..ShipBlocker::default()
    }];
    for &speed in &[30.0, 120.0, 300.0, 600.0, 1200.0] {
        let mut sim = sims::sim(1, None, Some(layout.clone()));
        sims::fly(
            &mut sim,
            0,
            Vec3::new(3.0, 1.0, 0.0),
            Vec3::new(speed, -speed / 20.0, 0.0),
        );
        let mut events = Vec::new();
        for _ in 0..Ticks::RATE {
            events.extend(sims::step_ticks(&mut sim, 1));
            let player = &sim.state.seats[0];
            let inside = (4.0 - 0.4..14.0 + 0.4).contains(&player.pos.x)
                && player.pos.z.abs() < 2.0 + 0.4
                && player.pos.y < 0.8 - 1e-6
                && player.pos.y > -1.7;
            assert!(!inside, "{speed} m/s: inside the box at {:?}", player.pos);
        }

        let landed = sims::of(&events, EventKind::Landed);
        assert!(!landed.is_empty(), "{speed} m/s: landed");
        let on = sim
            .surfaces
            .borrow()
            .height_at(landed[0].surface, Vec3::new(9.0, 0.0, 0.0));
        assert!(
            (on - 0.8).abs() < 1e-6,
            "{speed} m/s: first on the top, not {on}"
        );
    }
}
