//! C#'s AwashDeckEdgeTests, test for test (from the Godot
//! tests/unit/core/test_awash_deck_edge.gd). A deck the sea stands over deep enough to swim in
//! is a floor to a swimmer coming in over its edge from the open sea: it floats over the edge
//! and onto the deck. The water still rising under it — as it does all through a sinking — it
//! was put its own height under that deck instead, the deck it had just come onto read as the
//! ceiling over its head, and swam on under the deck: through her side, where the deck's edge
//! is all that stands between the sea and the space under it.

mod common;

use common::{bots, deck, matches, sims};
use indexmap::IndexMap;
use sim::match_sim::MatchSim;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use sim::sink_schedule::{SinkSchedule, SinkScheduleHooks};
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const TOWARD_PORT: Vec2 = Vec2 { x: 0.0, y: -1.0 };

/// The flat deck's starboard edge, and the tug's towing deck's.
const EDGE_Z: f64 = 4.0;

/// Where the tug's starboard ladder stands along her (x -10 to -9), her towing deck there a
/// slab from z -4 to 4 over her engine room, whose side wall stands inboard at z 2.6 to 2.8.
const LADDER_X: f64 = -9.5;

/// How far over the deck the sea stands as a test begins, and how fast it rises, m/s: the
/// tug's own, 57 s into seed 3's fast sinking.
const AWASH: f64 = 0.6;
const RISING: f64 = 0.15;

/// A sinking of a layout's held level, the sea RISING from AWASH over her main deck, the cells
/// named in flooded filled to it: test data, as bots::held_schedule is.
struct RisingSea {
    layout: ShipLayout,
    flooded: Vec<String>,
}

impl SinkScheduleHooks for RisingSea {
    fn posed(&self, _schedule: &SinkSchedule, tick: i32) -> Option<ShipPose> {
        let sea = AWASH + (RISING * f64::from(tick) * Ticks::SECONDS_PER_TICK);
        let mut waters = IndexMap::new();
        for cell in &self.flooded {
            waters.insert(cell.as_str(), vec![sea]);
        }

        Some((*bots::flooded(&self.layout, sea, &waters)).clone())
    }
}

fn rising_sea(layout: &ShipLayout, flooded: &[&str]) -> SinkSchedule {
    SinkSchedule::new(
        Arc::new(sims::calm()),
        0.0,
        Some(SimRng::new(0)),
        None,
        None,
        None,
        None,
    )
    .with_hooks(Arc::new(RisingSea {
        layout: layout.clone(),
        flooded: flooded.iter().map(|cell| cell.to_string()).collect(),
    }))
}

/// The tug, two seats, her sea RisingSea's over her towing deck, seat 1 standing high and dry.
fn tug_sim() -> (ShipLayout, MatchSim) {
    let tug = deck::layout("tug");
    let mut sim = sims::sim(2, None, Some(tug.clone()));
    sim.schedule = Arc::new(rising_sea(&tug, &["towing_deck"]));
    let pose = sim.pose();
    sim.surfaces.borrow_mut().honour(&pose, None, None, false);
    sims::place(&mut sim, 1, Vec3::new(8.0, 2.4, 0.0), 0.0);
    (tug, sim)
}

/// Steps a sim 3 s with seat 0 pressing a way, a swimmer come to the edge at EDGE_Z of a deck
/// at height 0 from the sea to starboard of it: at every tick it is in the sea beside the deck
/// or on the deck, never under it; and it ends on the deck, its whole circle past the edge.
/// `place` names the case.
fn boards(sim: &mut MatchSim, press: Vec2, place: &str) {
    let rules = matches::rules();
    sim.state.seats[0].cold = 100.0;
    let mut under = 0;
    let mut lowest = f64::INFINITY;
    for tick in 0..3 * Ticks::RATE {
        let before = sim.state.seats[0].pos.y;
        sims::step_frame(sim, sims::frame(0, press, 0, f64::NAN), 1);
        let swimmer = &sim.state.seats[0];
        if swimmer.pos.z <= EDGE_Z && swimmer.pos.y < -0.001 {
            under += 1;
            lowest = SimMath::min(lowest, swimmer.pos.y);
        }

        assert!(
            swimmer.pos.y > before - rules.step_height,
            "{place}, tick {tick}: no drop"
        );
    }

    let swimmer = &sim.state.seats[0];
    assert_eq!(under, 0, "{place}: never under the deck (lowest {lowest})");
    assert!(
        swimmer.pos.z < EDGE_Z - rules.body_radius,
        "{place}: over the edge"
    );
    sims::within(swimmer.pos.y, 0.0, 0.0001, &format!("{place}: on the deck"));
    assert!(!swimmer.is_out(), "{place}: still in");
}

#[test]
fn a_swimmer_steering_into_an_awash_deck_s_edge_comes_onto_the_deck() {
    // The flat deck as the top of a solid hull, and as a slab over a hold: the sea over it and
    // rising, a swimmer at the surface beside it steers into its edge.
    let layouts = [
        ("a solid hull", deck::layout("flat_deck")),
        ("a slab", sims::below_decks(1)),
    ];
    for (kind, layout) in layouts {
        let sea = layout.freeboard + AWASH;
        let rising = sims::scenario_of(
            &[[0.0, sea, 0.0, 0.0], [3.0, sea + (3.0 * RISING), 0.0, 0.0]],
            0.0,
        );
        let mut sim = sims::sim(1, Some(rising), Some(layout));
        sims::swim(&mut sim, 0, Vec3::new(LADDER_X, 0.0, EDGE_Z + 0.8), 0.0);
        boards(&mut sim, TOWARD_PORT, kind);
    }
}

/// The tug as she is 57 s into seed 3's fast sinking, level: the sea 0.6 m over her towing
/// deck and rising, the deck's own cell full to it, a swimmer alongside at her starboard ladder
/// pressing in. Nothing of hers stands between the sea and the space under that deck's edge:
/// put under the deck, it swam in to her engine room's wall and was held there.
#[test]
fn a_swimmer_at_the_tug_s_awash_towing_deck_comes_aboard() {
    let rules = matches::rules();
    let (tug, mut sim) = tug_sim();
    sims::swim(&mut sim, 0, Vec3::new(LADDER_X, 0.0, EDGE_Z + 0.8), 0.0);
    sims::within(
        sim.state.seats[0].pos.y,
        AWASH - rules.swim_depth,
        0.0001,
        "afloat in the sea",
    );
    boards(&mut sim, TOWARD_PORT, "the tug's towing deck");
    let towing = deck::platform_named(&tug, "towing deck");
    let on = sim
        .surfaces
        .borrow()
        .under(sim.state.seats[0].pos, rules.step_height, Surfaces::NONE);
    assert_eq!(on, towing, "on her towing deck");
}

/// What #792 took out stays out: a swimmer deep under the tug's towing deck, or sunk half
/// through it, is thrown to none of its edges — no farther in a tick than it swims — with the
/// sea rising over the deck as above.
#[test]
fn a_swimmer_under_or_sunk_through_the_awash_deck_is_not_thrown_sideways() {
    let rules = matches::rules();
    let places = [
        ("deep under the deck", Vec3::new(LADDER_X, -2.0, 3.4)),
        ("its head through the deck", Vec3::new(LADDER_X, -1.0, 3.4)),
        ("sunk half through the deck", Vec3::new(-10.5, -0.5, 1.0)),
    ];
    let stride = (rules.swim_speed * Ticks::SECONDS_PER_TICK) + 0.001;
    for (name, at) in places {
        for press in [Vec2::ZERO, TOWARD_PORT] {
            let (_, mut sim) = tug_sim();
            sims::swim(&mut sim, 0, at, 0.0);
            let swimmer = &mut sim.state.seats[0];
            swimmer.pos = swimmer.pos.with_y(at.y).held();
            swimmer.cold = 100.0;
            let place = format!("{name}, pressing {press}");
            for tick in 0..Ticks::RATE {
                let before = sim.state.seats[0].pos;
                sims::step_frame(&mut sim, sims::frame(0, press, 0, f64::NAN), 1);
                let now = sim.state.seats[0].pos;
                let moved = SimMath::round_to_single(
                    Vec2::new(now.x - before.x, now.z - before.z)
                        .held()
                        .length(),
                );
                assert!(
                    moved <= stride,
                    "{place}, tick {tick}: never thrown sideways"
                );
            }

            assert!(
                sim.state.seats[0].pos.z.abs() < EDGE_Z,
                "{place}: inside her deck's edges still"
            );
        }
    }
}
