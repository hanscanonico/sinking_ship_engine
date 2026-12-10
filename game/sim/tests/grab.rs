//! GrabTests, from the Godot tests/unit/core/test_grab.gd: grabbing (#273): one Grab button takes
//! the nearest prop in reach that can be held, and pressed again lets it go. A prop's holder is
//! the one truth of who holds what.

use crate::common;

use std::sync::Arc;

use common::{deck, sims};
use sim::grab_reach::GrabReach;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::prop_kinds::PropKinds;
use sim::prop_state::PropBody;
use sim::sim_event::EventKind;
use sim::{InputFrame, MatchSim, ShipProp, Ticks, Vec2, Vec3};

const GRAB: i32 = InputFrame::GRAB;

/// A match of so many seats on the flat deck carrying some props and nothing else.
fn with(seats: i32, props: Vec<ShipProp>) -> MatchSim {
    sims::sim(seats, None, Some(deck::crated(props, None)))
}

fn ring(at: Vec3) -> ShipProp {
    deck::lifebuoy(at, -1)
}

fn grabbing(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, GRAB, f64::NAN)
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

fn near(got: Vec3, expected: Vec3, within: f64, what: &str) {
    assert!((got.x - expected.x).abs() <= within, "{what}");
    assert!((got.y - expected.y).abs() <= within, "{what}");
    assert!((got.z - expected.z).abs() <= within, "{what}");
}

#[test]
fn a_grab_press_takes_a_lifebuoy_in_reach() {
    let mut sim = with(1, vec![ring(Vec3::new(1.0, 0.0, 0.0))]);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    let ring = &sim.state.props[0];
    assert_eq!(ring.body, PropBody::Held, "in its hands");
    assert_eq!(ring.holder, 0);
    let grabbed = sims::of(&events, EventKind::PropGrabbed);
    assert_eq!(grabbed.len(), 1);
    assert_eq!(grabbed[0].seat, 0);
    assert_eq!(grabbed[0].prop, 0);
}

#[test]
fn grab_pressed_again_lets_go_at_the_feet() {
    let mut sim = with(1, vec![ring(Vec3::new(1.0, 0.0, 0.0))]);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut sim, grabbing(0), 1);
    sims::step_frame(&mut sim, idle(0), 1);
    sims::place(&mut sim, 0, Vec3::new(-5.0, 0.0, 1.0), 0.0);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.props[0].holder, -1, "out of its hands");
    let let_go = sims::of(&events, EventKind::PropLetGo);
    assert_eq!(let_go.len(), 1);
    assert_eq!(let_go[0].seat, 0);
    assert_eq!(let_go[0].prop, 0);
    sims::step_frame(&mut sim, idle(0), 3);
    let ring = &sim.state.props[0];
    assert_eq!(ring.body, PropBody::Grounded, "on the deck");
    near(ring.pos, Vec3::new(-5.0, 0.0, 1.0), 0.001, "where it stood");
    assert!(
        sims::of(&events, EventKind::PropGrabbed).is_empty(),
        "no grab on a let-go"
    );
}

/// A prop that is not solid is no surface and no blocker, and a shove never lands on it: bodies
/// walk through it.
#[test]
fn a_lifebuoy_on_the_deck_is_walked_through_and_never_shoved() {
    let mut sim = with(1, vec![ring(Vec3::ZERO)]);
    sims::place(&mut sim, 0, Vec3::new(-2.0, 0.0, 0.0), 0.0);
    let mut events = Vec::new();
    for _ in 0..Ticks::RATE {
        events.extend(sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
            1,
        ));
        assert_eq!(
            sim.state.seats[0].surface, 0,
            "never on its lid: on the deck"
        );
    }

    assert!(sim.state.seats[0].pos.x > 2.0, "walked on through it");
    assert!(sims::of(&events, EventKind::PropHit).is_empty());
    assert_eq!(sim.state.props[0].pos, Vec3::ZERO, "where it lay");
    sims::place(&mut sim, 0, Vec3::new(-1.0, 0.0, 0.0), 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    assert_eq!(
        sim.state.props[0].pos,
        Vec3::ZERO,
        "a shove never lands on it"
    );
    assert_eq!(sim.state.props[0].shoved_by, -1);
}

/// Two seats pressing Grab at one prop on one tick: the nearer takes it, the other nothing; of two
/// as near, the lower seat.
#[test]
fn the_nearer_brawler_wins_a_tied_grab_then_the_lower_seat() {
    let mut sim = with(2, vec![ring(Vec3::ZERO)]);
    sims::place(&mut sim, 0, Vec3::new(-1.05, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.95, 0.0, 0.0), 180.0);
    let events = sims::step(
        &mut sim,
        Some(&sims::frames(&[grabbing(0), grabbing(1)])),
        1,
    );
    assert_eq!(sim.state.props[0].holder, 1, "the nearer one");
    assert_eq!(
        sims::of(&events, EventKind::PropGrabbed).len(),
        1,
        "and only it"
    );

    let mut even = with(2, vec![ring(Vec3::ZERO)]);
    sims::place(&mut even, 0, Vec3::new(-1.0, 0.0, 0.0), 0.0);
    sims::place(&mut even, 1, Vec3::new(1.0, 0.0, 0.0), 180.0);
    sims::step(
        &mut even,
        Some(&sims::frames(&[grabbing(1), grabbing(0)])),
        1,
    );
    assert_eq!(even.state.props[0].holder, 0, "as near: the lower seat");
}

/// Of two props as near, a press takes the lower; one is all a body holds.
#[test]
fn a_press_takes_the_nearer_prop_then_the_lower_and_only_one() {
    let mut sim = with(
        1,
        vec![
            ring(Vec3::new(0.9, 0.0, 0.3)),
            ring(Vec3::new(0.9, 0.0, -0.1)),
        ],
    );
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.props[1].holder, 0, "the nearer of two");
    assert_eq!(
        sim.state.props[0].body,
        PropBody::Grounded,
        "and not the other"
    );

    let mut twin = with(
        1,
        vec![
            ring(Vec3::new(0.9, 0.0, 0.2)),
            ring(Vec3::new(0.9, 0.0, -0.2)),
        ],
    );
    sims::place(&mut twin, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut twin, grabbing(0), 1);
    assert_eq!(twin.state.props[0].holder, 0, "as near: the lower prop");
    assert_eq!(twin.state.props[1].holder, -1);
}

#[test]
fn a_grab_needs_the_prop_in_reach_in_front_and_at_hand_height() {
    let rules = deck::rules();
    let ring_radius = PropKinds::new(&deck::root())
        .named("lifebuoy")
        .expect("the lifebuoy kind")
        .radius;
    let edge = rules.body_radius + ring_radius + rules.grab_reach;
    let cases = [
        (
            Vec3::new(edge - 0.01, 0.0, 0.0),
            0.0,
            0,
            "within grab_reach of both edges",
        ),
        (Vec3::new(edge + 0.01, 0.0, 0.0), 0.0, -1, "beyond it"),
        (Vec3::new(-1.0, 0.0, 0.0), 0.0, -1, "behind"),
        (
            Vec3::new(1.0, 0.0, 0.0),
            rules.grab_cone_deg - 1.0,
            0,
            "inside the cone",
        ),
        (
            Vec3::new(1.0, 0.0, 0.0),
            rules.grab_cone_deg + 1.0,
            -1,
            "outside it",
        ),
        (
            Vec3::new(1.0, rules.body_height + 0.01, 0.0),
            0.0,
            -1,
            "over its head",
        ),
    ];
    for (place, facing, holder, case) in cases {
        let mut sim = with(1, vec![ring(place)]);
        sims::place(&mut sim, 0, Vec3::ZERO, facing);
        sim.state.props[0].body = PropBody::Hung;
        sims::step_frame(&mut sim, grabbing(0), 1);
        assert_eq!(sim.state.props[0].holder, holder, "{case}");
    }
}

/// Grabbing is never a way out of a hit, a swim or a shove.
#[test]
fn no_grab_while_staggered_frozen_swimming_or_shoving() {
    let whats = [
        "staggered",
        "frozen",
        "in the air",
        "swimming",
        "climbing",
        "winding up",
        "recovering",
    ];
    for what in whats {
        let mut sim = with(1, vec![ring(Vec3::new(1.0, 0.0, 0.0))]);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        let player = &mut sim.state.seats[0];
        match what {
            "staggered" => player.stagger_ticks = 5,
            "frozen" => player.hitstop = 5,
            "in the air" => player.body = PlayerBody::Airborne,
            "swimming" => player.body = PlayerBody::Swimming,
            "climbing" => {
                player.body = PlayerBody::Swimming;
                player.climb_left = 5;
            }
            "winding up" => player.action = PlayerAction::Windup,
            _ => player.action = PlayerAction::Recovery,
        }

        sims::step_frame(&mut sim, grabbing(0), 1);
        assert_eq!(sim.state.props[0].holder, -1, "{what}");
    }
}

/// The HUD's prompt asks GrabReach.WouldPress of the snapshot it draws: the prop it names is the
/// one the next press takes, and with the hands full it names none to take but the one to let go
/// of.
#[test]
fn the_reach_query_names_what_the_next_press_takes() {
    let places = [Vec3::ZERO, Vec3::new(-2.0, 0.0, 0.0), Vec3::ZERO];
    let facings = [0.0, 180.0, 90.0];
    for index in 0..places.len() {
        let props = vec![
            ring(Vec3::new(1.0, 0.0, 0.6)),
            ring(Vec3::new(1.0, 0.0, -0.4)),
            ring(Vec3::new(-3.0, 0.0, 0.0)),
        ];
        let layout = deck::crated(props, None);
        let reach = GrabReach::new(Arc::new(layout.clone()), Arc::new(deck::rules()), None);
        let mut sim = sims::sim(1, None, Some(layout));
        sims::place(&mut sim, 0, places[index], facings[index]);
        sims::step_frame(&mut sim, idle(0), 1);
        let snapshot = sim.snapshot();
        let named = reach.would_press(&snapshot, 0, &sim.surfaces.borrow());
        sims::step_frame(&mut sim, grabbing(0), 1);
        let taken = sim
            .state
            .props
            .iter()
            .rfind(|crate_| crate_.holder == 0)
            .map_or(-1, |crate_| crate_.prop);
        assert_eq!(
            named.prop, taken,
            "at {:?} facing {}",
            places[index], facings[index]
        );
        if taken != -1 {
            let snapshot = sim.snapshot();
            let full = reach.would_press(&snapshot, 0, &sim.surfaces.borrow());
            assert_eq!(full.prop, -1, "its hands full: it lets go");
            assert_eq!(full.let_go, taken, "its hands full: it lets go");
        }
    }
}

/// A ring afloat at hand — knocked loose where the water rises — is taken off the water by a body
/// standing beside it, as one lying on the deck is.
#[test]
fn a_grab_takes_a_floating_ring_at_hand() {
    let mut sim = with(1, vec![ring(Vec3::new(1.0, 0.0, 0.0))]);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sim.state.props[0].body = PropBody::Floating;
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.props[0].holder, 0);
}
