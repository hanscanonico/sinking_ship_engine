//! The C# `MovementTests`, from the Godot tests/unit/core/test_movement.gd, test for test.

use crate::common;

use common::{deck, matches, sims};
use sim::player_state::{Cause, PlayerBody, PlayerState};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

fn planar_speed(player: &PlayerState) -> f64 {
    Vec2::new(player.vel.x, player.vel.z).length()
}

fn walk(seat: i32, move_: Vec2) -> sim::input_frame::InputFrame {
    sims::frame(seat, move_, 0, f64::NAN)
}

#[test]
fn accelerates_to_walk_speed() {
    let rules = matches::rules();
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    let walk = walk(0, Vec2::new(1.0, 0.0));
    let to_full =
        SimMath::ceil_to_int(rules.walk_speed / (rules.ground_accel * Ticks::SECONDS_PER_TICK));
    let mut previous = 0.0;
    for _ in 0..to_full - 1 {
        sims::step_frame(&mut sim, walk, 1);
        let speed = planar_speed(&sim.state.seats[0]);
        assert!(speed > previous, "still speeding up");
        assert!(speed < rules.walk_speed);
        previous = speed;
    }

    sims::step_frame(&mut sim, walk, 10);
    assert!((planar_speed(&sim.state.seats[0]) - rules.walk_speed).abs() <= 0.0001);
    assert!(sim.state.seats[0].pos.x > 0.0, "toward the bow");
}

#[test]
fn stops_under_friction() {
    let rules = matches::rules();
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut sim, walk(0, Vec2::new(0.0, 1.0)), 15);
    assert!((planar_speed(&sim.state.seats[0]) - rules.walk_speed).abs() <= 0.0001);
    let to_rest =
        SimMath::ceil_to_int(rules.walk_speed / (rules.ground_friction * Ticks::SECONDS_PER_TICK));
    sims::step_frame(&mut sim, walk(0, Vec2::ZERO), to_rest - 1);
    assert!(
        planar_speed(&sim.state.seats[0]) > 0.0,
        "still sliding to a stop"
    );
    sims::step_frame(&mut sim, walk(0, Vec2::ZERO), 1);
    assert_eq!(planar_speed(&sim.state.seats[0]), 0.0);
    let resting = sim.state.seats[0].pos;
    sims::step_frame(&mut sim, walk(0, Vec2::ZERO), 5);
    assert_eq!(sim.state.seats[0].pos, resting);
}

#[test]
fn walking_off_the_deck_falls_into_the_sea() {
    let deck = deck::layout("flat_deck");
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);

    // Level with the gap in the starboard railing.
    let edge = deck.platforms[0].area.end().y;
    let gap = sims::rail_gap(edge);
    sims::place(&mut sim, 0, Vec3::new(gap.x, 0.0, 3.0), 0.0);
    let to_starboard = walk(0, Vec2::new(0.0, 1.0));
    let mut fell_at = -1;
    let mut events: Vec<SimEvent> = Vec::new();
    let ticks = sims::to_the_cold();
    for tick in 0..ticks {
        events.extend(sims::step_frame(&mut sim, to_starboard, 1));
        let player = &sim.state.seats[0];
        if fell_at == -1 && player.body == PlayerBody::Airborne {
            fell_at = tick;
            assert_eq!(player.surface, Surfaces::NONE);
            assert!(player.pos.z > edge);
        }

        if player.is_out() {
            break;
        }
    }

    let walker = &sim.state.seats[0];
    assert!(fell_at > -1, "walked off the edge");
    assert!(walker.is_out(), "and into the sea, where the cold took it");
    assert_eq!(walker.out_cause, Cause::Cold);
    assert!(walker.pos.y < 0.0, "fell below the deck first");
    assert!(walker.out_tick > fell_at);
    let kinds: Vec<EventKind> = events.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        vec![
            EventKind::Fell,
            EventKind::EnteredWater,
            EventKind::SeatOut,
            EventKind::MatchEnded,
        ],
        "it fell, swam and went out; the last one dry has won then (ADR 0107)"
    );
    assert_eq!([events[0].tick, events[0].seat], [fell_at, 0]);
    assert_eq!(events[1].seat, 0);
}

/// It stands over her boat deck with no railing round it.
fn steamer_bridge(layout: &ShipLayout) -> Rect2 {
    layout.platforms[deck::platform_named(layout, "bridge") as usize].area
}

/// Without her props: a ware stands under her bridge's edge (ADR 0280).
fn steamer_bare() -> ShipLayout {
    let mut layout = deck::layout("steamer");
    layout.props.clear();
    layout
}

fn height_of(layout: &ShipLayout, name: &str) -> f64 {
    layout.platforms[deck::platform_named(layout, name) as usize].height
}

#[test]
fn a_body_falling_into_a_deck_edge_is_held_off_it() {
    let rules = matches::rules();
    let layout = steamer_bare();
    let edge = steamer_bridge(&layout).position.x;
    let deck_height = height_of(&layout, "bridge");
    let below = height_of(&layout, "boat deck");
    let start = Vec3::new(edge - 0.6, deck_height - (rules.step_height * 0.4), 0.0);
    // Flat-footed as the reference, then on our round foot, which rides the edge (ADR 0271).
    for round in [0.0, rules.foot_round] {
        let mut sim = sims::sim_with(layout.clone(), |rules| rules.foot_round = round);
        sims::fly(&mut sim, 0, start, Vec3::new(2.0, 0.0, 0.0));
        let mut x = start.x;
        for tick in 0..30 {
            sims::step_ticks(&mut sim, 1);
            let body = &sim.state.seats[0];
            if round == 0.0 {
                assert!(body.pos.x >= x, "tick {tick}: on forward, never back out");
                assert!(
                    body.pos.x <= edge - rules.body_radius + 1e-4,
                    "tick {tick}: off the edge"
                );
            }
            assert!(
                body.pos.x < edge,
                "tick {tick}: its middle never over the edge"
            );
            x = body.pos.x;
        }

        let body = &sim.state.seats[0];
        assert_eq!(body.body, PlayerBody::Grounded, "landed");
        assert!(
            (body.pos.y - below).abs() <= 0.0001,
            "on the boat deck, not up on the bridge"
        );
        assert!(
            (body.pos.x - (edge - rules.body_radius)).abs() <= 0.0001,
            "against its edge"
        );
    }
}

/// Its middle off the bridge's edge, its circle over it, its feet a little under the deck (#472).
#[test]
fn a_body_dropping_past_a_deck_edge_moves_only_away_from_it() {
    let rules = matches::rules();
    let layout = steamer_bare();
    let edge = steamer_bridge(&layout).position.x;
    let deck_height = height_of(&layout, "bridge");
    let below = height_of(&layout, "boat deck");
    let mut sim = sims::sim(1, None, Some(layout));
    let start = Vec3::new(
        edge - (rules.body_radius * 0.5),
        deck_height - (rules.step_height * 0.4),
        0.0,
    );
    sims::fly(&mut sim, 0, start, Vec3::ZERO);
    let mut x = start.x;
    for tick in 0..30 {
        sims::step_ticks(&mut sim, 1);
        let body = &sim.state.seats[0];
        assert!(
            body.pos.x <= x,
            "tick {tick}: out of the edge, never into it"
        );
        x = body.pos.x;
    }

    let body = &sim.state.seats[0];
    assert_eq!(body.body, PlayerBody::Grounded, "landed");
    assert!(
        (body.pos.y - below).abs() <= 0.0001,
        "on the boat deck under it"
    );
    assert!(
        (body.pos.x - (edge - rules.body_radius)).abs() <= 0.0001,
        "clear of the bridge"
    );
}
