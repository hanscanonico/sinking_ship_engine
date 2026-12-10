//! SqueezesTests (Godot test_squeezes.gd): a body goes only where it fits (#591). Pressed into
//! less room than its width by more than it gives (body_give), it goes back to where its step
//! began (Movement.Unsqueeze); a gap no narrower than its give lets it through, as 0.75 m flights.

use crate::common;

use sim::surfaces::ObstacleBody;
use sim::surfaces::RailBody;
use std::sync::Arc;

use common::{deck, sims};
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_platform::ShipPlatform;
use sim::ship_railing::ShipRailing;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::{BrawlRules, Rect2, ShipLayout, SimMath, SimText, Surfaces, Ticks, Vec2, Vec3};

/// C deck's strip drawn small: east of x 0 the deck a body walks in from; west of it the
/// strip's floor, its railing along z STRIP from x -4 to 0 beside a stair's well, and a
/// partition along its other side, z -0.06 to 0, its end JUT east of the railing's.
const STRIP: f64 = 0.72;
const JUT: f64 = 0.03;

/// E deck's pocket drawn small: a stair up along -z from its foot at z 0, x -1 to 0, over
/// the deck, and a wall POCKET east of its side.
const POCKET: f64 = 0.595;
const RISE: f64 = 2.75;

/// Ramp 53's well drawn small: a stair down along x from its head at x 0 to its foot at x 3,
/// FLIGHT wide between the walls along its sides.
const FLIGHT: f64 = 0.75;

/// How far into a wall a body held against it may read, in metres: what its position rounds
/// to, and no more.
const PRESSED: f64 = 0.001;

#[test]
fn a_body_never_squeezes_between_a_railing_and_a_wall() {
    let rules = deck::rules();
    for z in [0.32, 0.36, 0.4] {
        let mut sim = sim(strip_layout());
        sims::place(&mut sim, 0, Vec3::new(1.2, 0.0, z), 0.0);
        for tick in 0..2 * Ticks::RATE {
            sims::step_frame(&mut sim, sims::frame(0, Vec2::LEFT, 0, f64::NAN), 1);
            let player = &sim.state.seats[0];
            let at = format!("from z {z}, tick {tick} at {:?}", player.pos);
            assert_clear(&sim, &rules, &at);
            assert!(player.pos.x >= 0.0, "{at}: never in the strip");
        }

        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "from z {z}: on its feet");
        assert_eq!(
            player.surface, 0,
            "from z {z}: on the deck at the strip's mouth"
        );
    }
}

#[test]
fn a_body_never_squeezes_between_a_stairs_side_and_a_wall() {
    let rules = deck::rules();
    for x in [0.11, 0.2, 0.3] {
        let mut sim = sim(pocket_layout());
        sims::place(&mut sim, 0, Vec3::new(x, 0.0, 0.25), 0.0);
        let mut deepest: f64 = 0.0;
        for tick in 0..2 * Ticks::RATE {
            sims::step_frame(&mut sim, sims::frame(0, Vec2::UP, 0, f64::NAN), 1);
            let player = &sim.state.seats[0];
            assert_clear(
                &sim,
                &rules,
                &format!("from x {x}, tick {tick} at {:?}", player.pos),
            );
            deepest = SimMath::min(deepest, player.pos.z);
        }

        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "from x {x}: on its feet");
        assert_eq!(player.surface, 0, "from x {x}: on the deck");

        // The stair's solid side stands a step over the deck where its height does.
        let mouth = -rules.step_height / RISE * 3.25;
        assert!(deepest > mouth, "from x {x}: never past the pocket's mouth");
    }
}

#[test]
fn a_body_squeezes_down_a_flight_as_narrow_as_her_narrowest() {
    // Ramp 53 on her E deck drawn small: 0.75 m between the walls of its well, a body 0.8 m
    // wide, pressed into both, walks down it from the deck at its head to the deck at its
    // foot, and back up — as on main, and as her crew did.
    let rules = deck::rules();
    assert!(
        rules.body_give > (rules.body_radius * 2.0) - FLIGHT,
        "a body gives that much"
    );
    let mut sim = sim(flight_layout());
    sims::place(&mut sim, 0, Vec3::new(-1.0, 0.0, 0.0), 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
        Ticks::RATE * 3 / 2,
    );
    let player = &sim.state.seats[0];
    assert_eq!(player.surface, 1, "down at its foot: {:?}", player.pos);
    assert!(player.pos.x > 3.0 + rules.body_radius, "off its foot");
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::LEFT, 0, f64::NAN),
        2 * Ticks::RATE,
    );
    let player = &sim.state.seats[0];
    assert_eq!(player.surface, 0, "back up at its head: {:?}", player.pos);
    assert!(player.pos.x < -rules.body_radius, "off its head");
}

/// Asserts that seat 0 of a sim is pressed into no blocker and no railing by more than
/// PRESSED, at naming where.
fn assert_clear(sim: &MatchSim, rules: &BrawlRules, at: &str) {
    let player = &sim.state.seats[0];
    let surfaces = sim.surfaces.borrow();
    let mut held = surfaces.obstacle_contacts(
        &ObstacleBody {
            ship_point: player.pos,
            radius: rules.body_radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: rules.crawl_height,
            crawl_reach: -1.0,
            there: false,
        },
        None,
    );
    held.extend(surfaces.rail_contacts(
        &RailBody {
            ship_point: player.pos,
            radius: rules.body_radius,
            surface: player.surface,
            step: rules.step_height,
            railing_height: rules.railing_height,
        },
        None,
        None,
    ));
    let mut deepest = 0.0;
    for contact in &held {
        deepest = SimMath::max(deepest, contact.depth);
    }

    assert!(
        deepest <= PRESSED,
        "{at}: pressed {} m in",
        SimText::fixed(deepest, 3)
    );
}

/// A sim of a layout with one seat, calm.
fn sim(layout: ShipLayout) -> MatchSim {
    MatchSim::create(&Arc::new(sims::config(1, None, 1, Some(layout))))
}

/// C deck's strip drawn small: platform 0 the deck east of x 0, platform 1 the strip's floor
/// west of it, out to the railing.
fn strip_layout() -> ShipLayout {
    let mut made = layout(
        &[
            Rect2::from_xywh(0.0, -3.0, 4.0, 6.0),
            Rect2::from_xywh(-4.0, -3.0, 4.0, 3.0 + STRIP),
        ],
        &[0.0, 0.0],
        &[Rect2::from_xywh(-4.0, -0.06, 4.0 + JUT, 0.06)],
    );
    made.railings = vec![ShipRailing {
        platform: 1,
        from: Vec2::new(-4.0, STRIP).held(),
        to: Vec2::new(0.0, STRIP).held(),
    }];
    made
}

/// E deck's pocket drawn small: platform 0 the deck, the stair over it from its foot at z 0
/// up to platform 1 at its head, and the wall.
fn pocket_layout() -> ShipLayout {
    let mut made = layout(
        &[
            Rect2::from_xywh(-2.0, -4.0, 5.0, 7.0),
            Rect2::from_xywh(-1.0, -5.0, 1.0, 1.75),
        ],
        &[0.0, RISE],
        &[Rect2::from_xywh(POCKET, -4.0, 0.06, 4.5)],
    );
    made.ramps = vec![ShipRamp {
        area: Rect2::from_xywh(-1.0, -3.25, 1.0, 3.25),
        axis: RampAxis::Z,
        start_height: RISE,
        end_height: 0.0,
        ..ShipRamp::default()
    }];
    made
}

/// Ramp 53's well drawn small: platform 0 the deck at its head, west of x 0; platform 1 the
/// deck at its foot, a storey down, east of x 3; and the well's walls.
fn flight_layout() -> ShipLayout {
    let mut made = layout(
        &[
            Rect2::from_xywh(-5.0, -2.0, 5.0, 4.0),
            Rect2::from_xywh(3.0, -2.0, 7.0, 4.0),
        ],
        &[0.0, -RISE],
        &[],
    );
    made.ramps = vec![ShipRamp {
        area: Rect2::from_xywh(0.0, -FLIGHT * 0.5, 3.0, FLIGHT),
        axis: RampAxis::X,
        start_height: 0.0,
        end_height: -RISE,
        ..ShipRamp::default()
    }];
    made.blockers = [(-FLIGHT * 0.5) - 0.06, FLIGHT * 0.5]
        .into_iter()
        .map(|z| ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(0.0, z, 3.0, 0.06),
            bottom: -RISE,
            top: RISE,
            ..ShipBlocker::default()
        })
        .collect();
    made
}

/// A layout of the platforms over some areas at some heights, and box blockers over some
/// walls from the first platform's height up a storey.
fn layout(areas: &[Rect2], heights: &[f64], walls: &[Rect2]) -> ShipLayout {
    ShipLayout {
        freeboard: 3.0,
        platforms: areas
            .iter()
            .zip(heights)
            .map(|(&area, &height)| ShipPlatform {
                area,
                height,
                ..ShipPlatform::default()
            })
            .collect(),
        blockers: walls
            .iter()
            .map(|&area| ShipBlocker {
                shape: BlockerShape::Box,
                area,
                bottom: heights[0],
                top: heights[0] + RISE,
                ..ShipBlocker::default()
            })
            .collect(),
        spawns: vec![Vec3::new(2.0, 0.0, 2.0)],
        ..ShipLayout::default()
    }
}
