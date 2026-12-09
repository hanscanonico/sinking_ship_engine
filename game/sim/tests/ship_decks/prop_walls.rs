//! C#'s PropWallsTests, from the Godot tests/unit/core/test_prop_walls.gd, test for test: a
//! body a crate runs into or presses on is held by her walls as a walking or shoved one is, and
//! the crate stops against it as against the wall, given no speed by what the wall holds back.

use crate::common::{deck, sims};
use sim::match_sim::MatchSim;
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::sim_event::{EventKind, SimEvent};
use sim::{SimMath, SimText, Ticks, Vec2, Vec3};

/// The wall: a thin bulkhead across the flat deck, its near face at WALL_X.
const WALL_X: f64 = 2.0;
const WALL_THICK: f64 = 0.2;

/// A second wall, for a corner: along the deck up to the first, its near face at CORNER_Z.
const CORNER_Z: f64 = 1.0;

/// What no rounding of a contact reaches across.
const TOLERANCE: f64 = 0.001;

fn crate_radius() -> f64 {
    deck::crate_at(Vec3::ZERO).radius
}

fn wall(area: Rect2) -> ShipBlocker {
    ShipBlocker {
        area,
        top: 2.3,
        ..ShipBlocker::default()
    }
}

/// The flat deck with the wall across it — and, cornered, a second wall making a corner — one
/// crate at a point, trimmed slope_deg down toward the wall and heeled heel_deg along it, and
/// seat 0 standing against the wall's near face at seat_z.
fn against_the_wall(
    crate_at: Vec3,
    slope_deg: f64,
    heel_deg: f64,
    seat_z: f64,
    cornered: bool,
) -> MatchSim {
    let mut blockers = vec![wall(Rect2::from_xywh(WALL_X, -2.0, WALL_THICK, 4.0))];
    if cornered {
        blockers.push(wall(Rect2::from_xywh(
            WALL_X - 4.0,
            CORNER_Z,
            4.0,
            WALL_THICK,
        )));
    }

    let mut layout = deck::layout("flat_deck");
    layout.blockers = blockers;
    let crates = vec![deck::crate_at(crate_at)];
    let mut sim = sims::sim(
        1,
        Some(sims::tilted(slope_deg, heel_deg)),
        Some(deck::crated(crates, Some(layout))),
    );
    let radius = deck::rules().body_radius;
    sims::place(&mut sim, 0, Vec3::new(WALL_X - radius, 0.0, seat_z), 0.0);
    sim
}

/// Steps a sim so many ticks, seat 0 idle, asserting after each that the seat is on the wall's
/// near side and no further into it than TOLERANCE — and, cornered, the same of the second
/// wall. Returns the events.
fn held_through(sim: &mut MatchSim, ticks: i32, cornered: bool) -> Vec<SimEvent> {
    let radius = deck::rules().body_radius;
    let nearest = WALL_X - radius;
    let nearest_z = if cornered {
        CORNER_Z - radius
    } else {
        f64::INFINITY
    };
    let mut events = Vec::new();
    for tick in 0..ticks {
        events.extend(sims::step_ticks(sim, 1));
        let pos = sim.state.seats[0].pos;
        assert!(
            !(pos.x > nearest + TOLERANCE || pos.z > nearest_z + TOLERANCE),
            "tick {tick}: the seat at ({}, {}) is in a wall, or past it (held at {}, {nearest_z})",
            SimText::fixed(pos.x, 3),
            SimText::fixed(pos.z, 3),
            SimText::fixed(nearest, 3)
        );
    }

    events
}

#[test]
fn a_crate_s_hit_knocks_no_body_through_a_wall() {
    let rules = deck::rules();
    let mut sim = against_the_wall(Vec3::new(WALL_X - 2.5, 0.0, 0.0), 12.0, 0.0, 0.0, false);
    sim.state.props[0].vel = Vec3::new(rules.crate_impact_speed + 2.0, 0.0, 0.0).held();
    let events = held_through(&mut sim, 4 * Ticks::RATE, false);
    let hits = sims::of(&events, EventKind::PropHit);
    assert!(!hits.is_empty(), "the crate hits the seat");
    let player = &sim.state.seats[0];
    sims::within(
        player.pos.x,
        WALL_X - rules.body_radius,
        TOLERANCE,
        "held by the wall",
    );
    assert!(
        sim.state.props[0].pos.x <= player.pos.x - rules.body_radius - crate_radius() + TOLERANCE,
        "and the crate is held by the seat"
    );
}

#[test]
fn a_crate_s_hit_knocks_no_body_in_the_air_through_a_wall() {
    let rules = deck::rules();
    let reach = rules.body_radius + crate_radius();
    let at = WALL_X - rules.body_radius;
    let mut sim = against_the_wall(Vec3::new(at - reach - 0.3, 0.0, 0.0), 12.0, 0.0, 0.0, false);

    // The seat falling by the wall, the crate reaching it before it lands.
    sims::fly(&mut sim, 0, Vec3::new(at, 0.25, 0.0), Vec3::ZERO);
    sim.state.props[0].vel = Vec3::new(rules.crate_impact_speed + 2.0, 0.0, 0.0).held();
    let events = held_through(&mut sim, 2 * Ticks::RATE, false);
    let kinds: Vec<EventKind> = events.iter().map(|sim_event| sim_event.kind).collect();
    let index_of = |kind: EventKind| {
        kinds
            .iter()
            .position(|&each| each == kind)
            .map_or(-1, |at| at as i32)
    };
    let hit = index_of(EventKind::PropHit);
    assert_ne!(hit, -1, "the crate hits the seat");
    assert!(hit < index_of(EventKind::Landed), "before it lands");
    sims::within(sim.state.seats[0].pos.x, at, TOLERANCE, "held by the wall");
}

#[test]
fn a_crate_pressing_a_body_on_a_wall_puts_it_into_none() {
    let rules = deck::rules();
    let reach = rules.body_radius + crate_radius();

    // The crate starts touching the seat, and her heel leans it on: a push, never a hit.
    let crate_at = Vec3::new(WALL_X - rules.body_radius - reach, 0.0, 0.0);
    let mut sim = against_the_wall(crate_at, 12.0, 0.0, 0.0, false);
    let events = held_through(&mut sim, 4 * Ticks::RATE, false);
    let hits = sims::of(&events, EventKind::PropHit);
    assert!(hits.is_empty(), "a push, no hit");
    let player = &sim.state.seats[0];
    let crate_ = &sim.state.props[0];
    sims::within(
        player.pos.x,
        WALL_X - rules.body_radius,
        TOLERANCE,
        "held by the wall",
    );
    assert!(
        crate_.pos.x <= player.pos.x - reach + TOLERANCE,
        "the crate held by the seat"
    );
    sims::within(
        crate_.vel.x,
        0.0,
        TOLERANCE,
        "and stopped, as against the wall",
    );
}

#[test]
fn a_crate_pressing_a_body_into_a_corner_puts_it_through_neither_wall() {
    let rules = deck::rules();
    let reach = rules.body_radius + crate_radius();
    let corner = Vec3::new(
        WALL_X - rules.body_radius,
        0.0,
        CORNER_Z - rules.body_radius,
    )
    .held();

    // The crate touching the seat from the open quarter, her trim and her heel leaning it on.
    let crate_at = (corner - (Vec3::new(1.0, 0.0, 1.0).normalized().held() * reach).held()).held();
    let mut sim = against_the_wall(crate_at, 12.0, 12.0, corner.z, true);
    held_through(&mut sim, 4 * Ticks::RATE, true);
    let player = &sim.state.seats[0];
    sims::within(player.pos.x, corner.x, TOLERANCE, "held by the one wall");
    sims::within(player.pos.z, corner.z, TOLERANCE, "and by the other");
}

#[test]
fn a_crate_still_pushes_a_body_along_a_wall() {
    let rules = deck::rules();
    let reach = rules.body_radius + crate_radius();
    let at = WALL_X - rules.body_radius;

    // The crate behind the seat along the wall, her heel leaning it on, the seat's side touching
    // the wall all the way.
    let mut sim = against_the_wall(Vec3::new(at, 0.0, -1.0 - reach), 0.0, 12.0, -1.0, false);
    held_through(&mut sim, 2 * Ticks::RATE, false);
    assert!(
        sim.state.seats[0].pos.z > -1.0 + 0.2,
        "pushed on along the wall"
    );
    assert!(
        sim.state.props[0].pos.z > -1.0 - reach + 0.2,
        "the crate going on behind it"
    );
}

/// What the wall takes of a body's speed is no speed of the crate's: the seat is sent as a
/// shove sends it — staggered, its speed held through the hit-stop — along the wall toward the
/// side the crate leans on it from, and into the wall.
#[test]
fn a_body_sent_along_the_wall_at_the_crate_pressing_it_throws_no_crate() {
    let rules = deck::rules();
    let reach = rules.body_radius + crate_radius();
    let angle = SimMath::deg_to_rad(35.0);
    let from = Vec3::new(SimMath::cos(angle), 0.0, SimMath::sin(angle)).held();
    let seat_at = Vec3::new(WALL_X - rules.body_radius, 0.0, 0.0).held();
    let mut sim = against_the_wall(
        (seat_at - (from * reach).held()).held(),
        12.0,
        0.0,
        0.0,
        false,
    );
    held_through(&mut sim, 3, false);
    let turned = SimMath::deg_to_rad(30.0);
    let along = Vec3::new(SimMath::sin(turned), 0.0, -SimMath::cos(turned)).held();
    {
        let player = &mut sim.state.seats[0];
        player.stagger_ticks = Ticks::from_seconds(rules.stagger);
        player.freeze(
            (along * rules.knockback).held(),
            Ticks::from_seconds(rules.hitstop),
        );
    }

    let mut fastest = 0.0;
    for _ in 0..Ticks::RATE {
        held_through(&mut sim, 1, false);
        let vel = sim.state.props[0].vel;
        let speed = SimMath::round_to_single(Vec2::new(vel.x, vel.z).length());
        fastest = SimMath::max(fastest, speed);
    }

    assert!(
        fastest < rules.crate_impact_speed,
        "the crate is thrown at nobody"
    );
}
