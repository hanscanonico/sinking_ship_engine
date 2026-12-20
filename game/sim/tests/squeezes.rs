//! SqueezesTests (Godot test_squeezes.gd): a body goes only where it fits (#591).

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

/// C deck's strip drawn small: its railing along z STRIP, a partition JUT past its end.
const STRIP: f64 = 0.72;
const JUT: f64 = 0.03;

/// E deck's pocket drawn small: a wall this far east of a stair's side.
const POCKET: f64 = 0.595;
const RISE: f64 = 2.75;

/// Ramp 53's well drawn small: its width between the walls.
const FLIGHT: f64 = 0.75;

/// Metres a body held against a wall may read into it: what its position rounds to.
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
    // 0.75 m between the walls, a body 0.8 m wide: as on main, and as her crew did.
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
            near: false,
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

fn sim(layout: ShipLayout) -> MatchSim {
    MatchSim::create(&Arc::new(sims::config(1, None, 1, Some(layout))))
}

fn sim_under(layout: ShipLayout, rules: BrawlRules) -> MatchSim {
    let mut config = sims::config(1, None, 1, Some(layout));
    config.rules = Arc::new(rules);
    MatchSim::create(&Arc::new(config))
}

/// One deck in two pieces, a railing of the west piece standing across the east one's middle.
fn railed_layout() -> ShipLayout {
    let mut made = layout(
        &[
            Rect2::from_xywh(0.0, -3.0, 4.0, 6.0),
            Rect2::from_xywh(-4.0, -3.0, 4.0, 6.0),
        ],
        &[0.0, 0.0],
        &[],
    );
    made.railings = vec![ShipRailing {
        platform: 1,
        from: Vec2::new(2.0, -1.0).held(),
        to: Vec2::new(2.0, 1.0).held(),
    }];
    made
}

/// Where seat 0 stands each tick of `seconds` walking along `way` from `start`.
fn walked(sim: &mut MatchSim, start: Vec3, way: Vec2, seconds: i32) -> Vec<Vec3> {
    sims::place(sim, 0, start, 0.0);
    let mut track = Vec::new();
    for _ in 0..seconds * Ticks::RATE {
        sims::step_frame(sim, sims::frame(0, way, 0, f64::NAN), 1);
        track.push(sim.state.seats[0].pos);
    }

    track
}

#[test]
fn a_railing_holds_a_body_of_any_piece_of_its_deck() {
    let rules = deck::rules();
    assert!(rules.rail_near, "ours");
    let reach = 2.0 - rules.body_radius;
    let track = walked(&mut sim(railed_layout()), Vec3::ZERO, Vec2::RIGHT, 2);
    let furthest = track.iter().map(|at| at.x).fold(0.0, SimMath::max);
    assert!(
        furthest <= reach + PRESSED,
        "never past its railing: {furthest}"
    );
    let last = track[track.len() - 1];
    assert!((last.x - reach).abs() <= PRESSED, "leaning on it: {last:?}");

    // The reference's: met only once its middle is over the line, then thrown back a radius.
    let mut theirs = rules;
    theirs.rail_near = false;
    let mut sim = sim_under(railed_layout(), theirs);
    let track = walked(&mut sim, Vec3::ZERO, Vec2::RIGHT, 2);
    let furthest = track.iter().map(|at| at.x).fold(0.0, SimMath::max);
    assert!(
        furthest > reach + 0.1,
        "the reference lets it in: {furthest}"
    );
}

/// A stateroom's doorway drawn small: a jamb's end at the origin, a partition close past it.
fn jamb_layout() -> ShipLayout {
    layout(
        &[Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0)],
        &[0.0],
        &[
            Rect2::from_xywh(0.408, -0.06, 0.06, 0.855),
            Rect2::from_xywh(0.3, -0.06, 1.917, 0.06),
            Rect2::from_xywh(-5.14, -0.06, 4.34, 0.06),
        ],
    )
}

/// The longest step it took in its last second.
fn stir(track: &[Vec3]) -> f64 {
    let last = &track[track.len() - Ticks::RATE as usize..];
    let steps = last.windows(2).map(|pair| pair[0].distance_to(pair[1]));
    steps.fold(0.0, SimMath::max)
}

#[test]
fn a_body_walked_into_a_corner_rests_there() {
    let rules = deck::rules();
    assert!(rules.corner_rest > 0.0, "ours");
    let start = Vec3::new(-3.844, 0.0, 1.938);
    let way = Vec2::new(0.9239, -0.3827);
    let track = walked(&mut sim(jamb_layout()), start, way, 4);
    assert_eq!(stir(&track), 0.0, "still, its last second");
    let last = track[track.len() - 1];
    assert!(last.x > -0.2 && last.z < 0.5, "in the corner: {last:?}");

    // The reference's: shaken there by the jamb and the partition in turn.
    let mut theirs = rules;
    theirs.corner_rest = 0.0;
    let track = walked(&mut sim_under(jamb_layout(), theirs), start, way, 4);
    assert!(
        stir(&track) > 0.001,
        "the reference shakes: {}",
        stir(&track)
    );
}

/// A deck 2 m over another, ending at x = 0 over it.
fn ledge_layout() -> ShipLayout {
    layout(
        &[
            Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0),
            Rect2::from_xywh(-6.0, -3.0, 6.0, 6.0),
        ],
        &[0.0, 2.0],
        &[],
    )
}

/// The furthest seat 0 went along x in a tick off its feet, walked slowly off the ledge.
fn thrown_off_the_ledge(sim: &mut MatchSim) -> f64 {
    let start = Vec3::new(-0.5, 2.0, 0.0);
    let mut track = vec![(start, PlayerBody::Grounded)];
    sims::place(sim, 0, start, 0.0);
    for _ in 0..3 * Ticks::RATE {
        sims::step_frame(sim, sims::frame(0, Vec2::new(0.3, 0.0), 0, f64::NAN), 1);
        track.push((sim.state.seats[0].pos, sim.state.seats[0].body));
    }

    let (last, _) = track[track.len() - 1];
    assert!(last.y == 0.0 && last.x >= 0.4, "down beside it: {last:?}");
    let falling = track
        .windows(2)
        .filter(|pair| pair[1].1 == PlayerBody::Airborne);
    falling
        .map(|pair| pair[1].0.x - pair[0].0.x)
        .fold(0.0, SimMath::max)
}

#[test]
fn a_body_slides_off_the_ledge_it_drops_past() {
    let rules = deck::rules();
    assert!(rules.foot_round > 0.0, "ours");
    let ours = thrown_off_the_ledge(&mut sim(ledge_layout()));
    assert!(ours < 0.2, "off its round foot, a little a tick: {ours}");

    // The reference's: flat-footed, put a radius out of the ledge in the tick it drops under it.
    let mut theirs = rules;
    theirs.foot_round = 0.0;
    let theirs = thrown_off_the_ledge(&mut sim_under(ledge_layout(), theirs));
    assert!(theirs > 0.3, "the reference throws it: {theirs}");
}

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

/// Box blockers over the walls from the first platform's height up a storey.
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
