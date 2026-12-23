//! SqueezesTests (Godot test_squeezes.gd): a body goes only where it fits (#591).

use crate::common;

use sim::surfaces::Foot;
use sim::surfaces::ObstacleBody;
use sim::surfaces::RailBody;
use std::sync::Arc;

use common::{deck, sims};
use sim::body_hold::BodyHold;
use sim::match_sim::MatchSim;
use sim::movement::Movement;
use sim::player_state::PlayerBody;
use sim::prop_state::PropState;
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
    // Ours (ADR 0275): the railing's free end lets it in as far as the strip has room for it.
    for (bevel, z) in bevels()
        .into_iter()
        .flat_map(|b| [0.32, 0.36, 0.4].map(|z| (b, z)))
    {
        let rules = bevelled(bevel);
        let room = (STRIP - rules.body_radius + rules.body_give) * bevel / rules.body_radius;
        let mut sim = sim_under(strip_layout(), rules.clone());
        sims::place(&mut sim, 0, Vec3::new(1.2, 0.0, z), 0.0);
        for tick in 0..2 * Ticks::RATE {
            sims::step_frame(&mut sim, sims::frame(0, Vec2::LEFT, 0, f64::NAN), 1);
            let player = &sim.state.seats[0];
            let at = format!("bevel {bevel}, from z {z}, tick {tick} at {:?}", player.pos);
            assert_clear(&sim, &rules, &at);
            assert!(player.pos.x >= -room - PRESSED, "{at}: never in the strip");
        }

        let player = &sim.state.seats[0];
        let named = format!("bevel {bevel}, from z {z}");
        assert_eq!(player.body, PlayerBody::Grounded, "{named}: on its feet");
        if bevel == 0.0 {
            assert_eq!(
                player.surface, 0,
                "{named}: on the deck at the strip's mouth"
            );
        }
    }
}

#[test]
fn a_body_never_squeezes_between_a_stairs_side_and_a_wall() {
    // Ours (ADR 0275): the stair's side holds it by less at first, as far in as the pocket has room.
    for (bevel, x) in bevels()
        .into_iter()
        .flat_map(|b| [0.11, 0.2, 0.3].map(|x| (b, x)))
    {
        let rules = bevelled(bevel);
        let room = (POCKET - rules.body_radius + rules.body_give) * bevel / rules.body_radius;
        let mut sim = sim_under(pocket_layout(), rules.clone());
        sims::place(&mut sim, 0, Vec3::new(x, 0.0, 0.25), 0.0);
        let mut deepest: f64 = 0.0;
        for tick in 0..2 * Ticks::RATE {
            sims::step_frame(&mut sim, sims::frame(0, Vec2::UP, 0, f64::NAN), 1);
            let player = &sim.state.seats[0];
            assert_clear(
                &sim,
                &rules,
                &format!("bevel {bevel}, from x {x}, tick {tick} at {:?}", player.pos),
            );
            deepest = SimMath::min(deepest, player.pos.z);
        }

        let player = &sim.state.seats[0];
        assert_eq!(player.body, PlayerBody::Grounded, "from x {x}: on its feet");
        assert_eq!(player.surface, 0, "from x {x}: on the deck");

        // The stair's solid side stands a step over the deck where its height does.
        let mouth = -rules.step_height / RISE * 3.25;
        assert!(
            deepest > mouth - room - PRESSED,
            "bevel {bevel}, from x {x}: never past the pocket's mouth"
        );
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
    let foot = Foot {
        bevel: rules.end_bevel,
        ..Foot::FLAT
    };
    let mut held = surfaces.footed_contacts(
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
        foot,
    );
    // As it stands there: come from where it is, a body a free end let in is held by less.
    held.extend(surfaces.rail_contacts(
        &RailBody {
            ship_point: player.pos,
            radius: rules.body_radius,
            surface: player.surface,
            step: rules.step_height,
            railing_height: rules.railing_height,
            near: false,
            bevel: rules.end_bevel,
        },
        Some(Vec2::new(player.pos.x, player.pos.z)),
        None,
    ));
    let mut deepest = 0.0;
    for contact in &held {
        deepest = SimMath::max(deepest, contact.depth);
    }

    // Ours narrows to a point: there a body gives as between two walls.
    let give = if rules.end_bevel > 0.0 {
        rules.body_give
    } else {
        0.0
    };
    assert!(
        deepest <= give + PRESSED,
        "{at}: pressed {} m in",
        SimText::fixed(deepest, 3)
    );
}

/// The reference's square ends, then ours.
fn bevels() -> [f64; 2] {
    [0.0, deck::rules().end_bevel]
}

fn bevelled(bevel: f64) -> BrawlRules {
    let mut rules = deck::rules();
    rules.end_bevel = bevel;
    rules
}

/// The reference's: held whole at once, by no bevel and put no step a tick (ADR 0332).
fn held_at_once() -> BrawlRules {
    let mut rules = bevelled(0.0);
    rules.foot_round = 0.0;
    rules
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

#[test]
fn a_body_wedged_beside_a_stair_rests_there() {
    // Between two of the Titanic's stairs on D deck: `contacts -- titanic --trace` (ADR 0389).
    let start = Vec3::new(97.0312, -1.25, 5.25);
    let way = Vec2::new(-0.3827, 0.9239);
    let stirred = |rest: f64| {
        let mut rules = deck::rules();
        rules.corner_rest = rest;
        let mut sim = sim_under(deck::layout("titanic"), rules);
        stir(&walked(&mut sim, start, way, 3))
    };
    assert_eq!(stirred(deck::rules().corner_rest), 0.0, "still");
    let shaken = stirred(0.045);
    assert!(shaken > 0.1, "thrown back over and over: {shaken}");
}

#[test]
fn a_wall_a_box_presses_a_body_at_puts_it_in_no_railing() {
    let rules = Arc::new(deck::rules());
    let sim = sim(strip_layout());
    let start = Vec3::new(-2.0, 0.0, STRIP - rules.body_radius);
    let mut player = sim.state.seats[0].clone();
    player.body = PlayerBody::Grounded;
    player.surface = 1;
    player.pos = start;
    let half = Vec2::new(0.3, 0.3);
    let mut pressing = PropState::new(0);
    pressing.pos = start - Vec3::new(0.7, 0.0, 0.0);
    let surfaces = sim.surfaces.borrow();
    let reach = rules.body_radius;
    let most = Movement::PART_STEP;
    BodyHold::walled(
        &surfaces,
        &rules,
        &mut player,
        &mut pressing,
        (half, reach),
        most,
    );
    let off = (player.pos - start).length();
    assert!(off < PRESSED, "put {off} m off the railing it stood at");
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

/// The furthest a tick moved seat 0 by no stride of its own, walked `way` from `start` a second.
fn thrown(sim: &mut MatchSim, start: Vec3, way: Vec2) -> (f64, Vec<Vec3>) {
    let stride = sim.config.rules.walk_speed * Ticks::SECONDS_PER_TICK;
    let track = walked(sim, start, way, 1);
    let mut before = start;
    let mut most: f64 = 0.0;
    for at in &track {
        let moved = Vec2::new(at.x - before.x, at.z - before.z);
        let own = way * SimMath::clamp(moved.dot(way), 0.0, stride);
        most = SimMath::max(most, (moved - own).length());
        before = *at;
    }

    (most, track)
}

/// Two floors side by side along z = 0, a railing between them from x = 0 to 4: both its ends free.
fn gate_layout() -> ShipLayout {
    let mut made = layout(
        &[
            Rect2::from_xywh(-5.0, 0.0, 10.0, 3.0),
            Rect2::from_xywh(-5.0, -3.0, 10.0, 3.0),
        ],
        &[0.0, 0.0],
        &[],
    );
    made.railings = vec![ShipRailing {
        platform: 0,
        from: Vec2::new(0.0, 0.0),
        to: Vec2::new(4.0, 0.0),
    }];
    made
}

#[test]
fn a_railings_free_end_lets_in_a_body_that_comes_in_by_it() {
    let rules = deck::rules();
    assert!(rules.end_bevel > 0.0, "ours");
    let beside = Vec3::new(-1.0, 0.0, 0.1);
    let (ours, track) = thrown(&mut sim(gate_layout()), beside, Vec2::RIGHT);
    assert!(ours < 0.2, "let in a little a tick: {ours}");
    let last = track[track.len() - 1];
    sims::within(last.z, rules.body_radius, PRESSED, "then held whole");

    // Walked into her from her own floor, a hair from her end: held whole, as the reference holds.
    let within = Vec3::new(0.1, 0.0, 1.0);
    let track = walked(&mut sim(gate_layout()), within, Vec2::UP, 1);
    let last = track[track.len() - 1];
    sims::within(last.z, rules.body_radius, PRESSED, "held whole by her end");

    // The reference's: a body past her end, then in her span, is put a radius off her at once.
    let (theirs, _) = thrown(
        &mut sim_under(gate_layout(), held_at_once()),
        beside,
        Vec2::RIGHT,
    );
    assert!(theirs > 0.25, "the reference throws it: {theirs}");
}

/// A well's floor in the corner x, z > 0 of two railings from the origin, floors round it.
fn well_layout() -> ShipLayout {
    let mut made = layout(
        &[
            Rect2::from_xywh(-5.0, -5.0, 10.0, 5.0),
            Rect2::from_xywh(-5.0, 0.0, 5.0, 5.0),
            Rect2::from_xywh(0.0, 0.0, 5.0, 5.0),
        ],
        &[0.0, 0.0, 0.0],
        &[],
    );
    made.railings = [Vec2::new(4.0, 0.0), Vec2::new(0.0, 4.0)]
        .into_iter()
        .map(|to| ShipRailing {
            platform: 2,
            from: Vec2::ZERO,
            to,
        })
        .collect();
    made
}

#[test]
fn a_corner_of_two_railings_is_round() {
    let rules = deck::rules();
    assert!(rules.end_bevel > 0.0 && rules.rail_near, "ours");
    let start = Vec3::new(-1.0, 0.0, -1.1);
    let way = Vec2::new(1.0, 1.0).normalized();
    let (ours, track) = thrown(&mut sim(well_layout()), start, way);
    assert!(ours < 0.2, "walked round it: {ours}");
    for at in &track {
        let from_corner = Vec2::new(at.x, at.z).length();
        assert!(
            from_corner > rules.body_radius - PRESSED,
            "a radius off the corner: {at:?}"
        );
        assert!(at.x < 0.0 || at.z < 0.0, "never in the well: {at:?}");
    }

    // The reference's: walked through the corner into both spans, thrown back out of them.
    let (theirs, _) = thrown(&mut sim_under(well_layout(), held_at_once()), start, way);
    assert!(theirs > 0.25, "the reference throws it: {theirs}");
}

/// The pocket's stair with no wall beside it.
fn stair_layout() -> ShipLayout {
    let mut made = pocket_layout();
    made.blockers.clear();
    made
}

#[test]
fn a_stairs_side_holds_a_body_by_less_where_it_tops_a_step() {
    let rules = deck::rules();
    assert!(rules.end_bevel > 0.0, "ours");
    let beside = Vec3::new(0.11, 0.0, 0.25);
    let (ours, track) = thrown(&mut sim(stair_layout()), beside, Vec2::UP);
    assert!(ours < 0.2, "put out of it a little a tick: {ours}");
    let last = track[track.len() - 1];
    sims::within(last.x, rules.body_radius, PRESSED, "then held whole");

    // The reference's: a wall from where it tops a step, a body beside its low end put out at once.
    let (theirs, _) = thrown(
        &mut sim_under(stair_layout(), held_at_once()),
        beside,
        Vec2::UP,
    );
    assert!(theirs > 0.25, "the reference throws it: {theirs}");
}

/// A stair a metre wide down through her deck, a wall under the deck's edge along each side.
fn open_well_layout() -> ShipLayout {
    let mut made = layout(
        &[
            Rect2::from_xywh(-5.0, -2.0, 5.0, 4.0),
            Rect2::from_xywh(0.0, 0.5, 3.0, 1.5),
            Rect2::from_xywh(0.0, -2.0, 3.0, 1.5),
            Rect2::from_xywh(3.0, -2.0, 7.0, 4.0),
        ],
        &[0.0, 0.0, 0.0, -RISE],
        &[],
    );
    made.ramps = vec![ShipRamp {
        area: Rect2::from_xywh(0.0, -0.5, 3.0, 1.0),
        axis: RampAxis::X,
        start_height: 0.0,
        end_height: -RISE,
        ..ShipRamp::default()
    }];
    made.blockers = [-0.6, 0.5]
        .into_iter()
        .map(|z| ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(0.0, z, 3.0, 0.1),
            bottom: -RISE,
            top: 0.0,
            ..ShipBlocker::default()
        })
        .collect();
    made
}

/// What of her holds a body on the well's stair half a metre down its run, 0.2 m off its wall.
fn held_on_the_wells_stair(layout: ShipLayout) -> Vec<f64> {
    let rules = deck::rules();
    let sim = sim(layout);
    let surfaces = sim.surfaces.borrow();
    let foot = Foot {
        bevel: rules.end_bevel,
        ..Foot::FLAT
    };
    let body = ObstacleBody {
        ship_point: Vec3::new(0.5, -RISE * 0.5 / 3.0, 0.3),
        radius: rules.body_radius,
        body_height: rules.body_height,
        step: rules.step_height,
        except_prop: Surfaces::NONE,
        crawl_height: rules.crawl_height,
        crawl_reach: -1.0,
        there: false,
    };
    let held = surfaces.footed_contacts(&body, foot);
    held.iter().map(|contact| contact.depth).collect()
}

#[test]
fn a_wall_under_her_decks_edge_takes_hold_of_a_body_going_down_by_it_bit_by_bit() {
    let rules = deck::rules();
    assert!(rules.end_bevel > 0.0, "ours");
    let start = Vec3::new(-0.3, 0.0, 0.4);
    let (ours, track) = thrown(&mut sim(open_well_layout()), start, Vec2::RIGHT);
    assert!(ours < 0.2, "put out of it a little a tick: {ours}");
    let last = track[track.len() - 1];
    assert!(last.y < -RISE + 0.01, "down the stair: {}", last.y);
    sims::within(last.z, 0.5 - rules.body_radius, 0.01, "then held whole");

    // The reference's: a wall from where the stair is a step under its top, put out at once.
    let (theirs, _) = thrown(
        &mut sim_under(open_well_layout(), held_at_once()),
        start,
        Vec2::RIGHT,
    );
    assert!(theirs > 0.25, "the reference throws it: {theirs}");
}

/// Seat 0 a second after it was in the air in the well's deck, its feet 0.08 m under the top.
fn in_the_air_in_her_deck(rules: BrawlRules) -> Vec3 {
    let mut sim = sim_under(open_well_layout(), rules);
    sims::place(&mut sim, 0, Vec3::new(-1.0, -0.08, 0.0), 0.0);
    let player = &mut sim.state.seats[0];
    player.body = PlayerBody::Airborne;
    player.surface = Surfaces::NONE;
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, 0, f64::NAN),
        Ticks::RATE,
    );
    let player = &sim.state.seats[0];
    assert_eq!(player.body, PlayerBody::Grounded);
    player.pos
}

#[test]
fn a_body_in_the_air_in_a_floor_under_a_step_from_its_top_stands_on_it() {
    let ours = in_the_air_in_her_deck(deck::rules());
    sims::within(ours.y, 0.0, 1e-9, "stepped up onto her deck");
    sims::within(ours.x, -1.0, 1e-9, "where it was");

    // The reference's: her deck puts it out by its nearest edge, a metre off and onto her stair.
    let mut theirs = deck::rules();
    theirs.foot_round = 0.0;
    let theirs = in_the_air_in_her_deck(theirs);
    assert!(
        theirs.x > 0.0 && theirs.y < -0.2,
        "the reference throws it: {theirs:?}"
    );
}

#[test]
fn a_railing_on_her_decks_edge_keeps_the_wall_under_it_whole() {
    let open = held_on_the_wells_stair(open_well_layout());
    assert!(open.is_empty(), "stood over at her deck: held yet by none");

    let mut railed = open_well_layout();
    railed.railings = vec![ShipRailing {
        platform: 1,
        from: Vec2::new(0.0, 0.5).held(),
        to: Vec2::new(3.0, 0.5).held(),
    }];
    let held = held_on_the_wells_stair(railed);
    assert_eq!(held.len(), 1, "her wall, whole: {held:?}");
    sims::within(held[0], 0.2, 1e-9, "by its radius");
}

/// Metres a wall holds a swimmer `off` its face, its top `over` what the swimmer swims over.
fn held_swimming(off: f64, over: f64, awash: f64) -> f64 {
    let rules = deck::rules();
    let wall = Rect2::from_xywh(1.0, -3.0, 0.2, 6.0);
    let sim = sim(layout(
        &[Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0)],
        &[0.0],
        &[wall],
    ));
    let surfaces = sim.surfaces.borrow();
    let body = ObstacleBody {
        ship_point: Vec3::new(1.0 - off, 0.0, 0.0),
        radius: rules.body_radius,
        body_height: rules.body_height,
        step: RISE - over,
        except_prop: Surfaces::NONE,
        crawl_height: f64::INFINITY,
        crawl_reach: -1.0,
        there: true,
    };
    let foot = Foot {
        awash,
        ..Foot::FLAT
    };
    let held = surfaces.footed_contacts(&body, foot);
    held.iter()
        .map(|contact| contact.depth)
        .fold(0.0, SimMath::max)
}

#[test]
fn a_top_just_over_what_a_swimmer_swims_over_holds_it_by_a_share() {
    let rules = deck::rules();
    let awash = sim::movement::Movement::AWASH;
    let radius = rules.body_radius;
    sims::within(
        held_swimming(0.2, awash, awash),
        radius - 0.2,
        1e-9,
        "whole",
    );
    sims::within(held_swimming(0.2, 2.0, awash), radius - 0.2, 1e-9, "whole");
    let half = radius * 0.5;
    sims::within(
        held_swimming(0.1, awash * 0.5, awash),
        half - 0.1,
        1e-9,
        "by half",
    );
    assert_eq!(
        held_swimming(half + 0.01, awash * 0.5, awash),
        0.0,
        "past its reach"
    );
    assert_eq!(held_swimming(0.01, 0.0, awash), 0.0, "swum over");

    // The reference's: whole from the first hair over, so a swimmer is put a radius out at once.
    sims::within(held_swimming(0.2, 0.001, 0.0), radius - 0.2, 1e-9, "theirs");
}

#[test]
fn a_panel_hung_by_a_bodys_side_is_over_its_head() {
    let rules = deck::rules();
    let deck = Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0);
    let mut hung = layout(&[deck], &[0.0], &[Rect2::from_xywh(1.0, -3.0, 0.1, 6.0)]);
    (hung.blockers[0].bottom, hung.blockers[0].top) = (1.71, 2.5);
    let sim = sim(hung);
    let surfaces = sim.surfaces.borrow();
    let clearance = rules.body_height - rules.step_height;
    let radius = rules.body_radius;
    let at = |x: f64| Vec3::new(x, 0.0, 0.0);
    let open = f64::INFINITY;
    assert_eq!(
        surfaces.ceiling(at(0.8), clearance),
        open,
        "not over its middle"
    );
    assert_eq!(
        surfaces.ceiling_by(at(0.8), clearance, radius),
        1.71,
        "by its side"
    );
    assert_eq!(
        surfaces.ceiling_by(at(1.05), clearance, radius),
        1.71,
        "over its middle"
    );
    assert_eq!(
        surfaces.ceiling_by(at(1.3), clearance, radius),
        1.71,
        "by its other side"
    );
    assert_eq!(
        surfaces.ceiling_by(at(0.5), clearance, radius),
        open,
        "past its radius"
    );
    assert_eq!(
        surfaces.ceiling_by(at(0.8), clearance, 0.0),
        open,
        "no radius: its middle's"
    );
}

/// How far seat 0 is moved each of six ticks, two seats stood still `apart` on an open deck.
fn parted(apart: f64, round: f64) -> Vec<f64> {
    let mut rules = deck::rules();
    rules.foot_round = round;
    let mut deck = layout(&[Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0)], &[0.0], &[]);
    deck.spawns.push(Vec3::new(-2.0, 0.0, 2.0));
    let mut config = sims::config(2, None, 1, Some(deck));
    config.rules = Arc::new(rules);
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::place(&mut sim, 0, Vec3::new(-apart / 2.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(apart / 2.0, 0.0, 0.0), 0.0);
    (0..6)
        .map(|_| {
            let was = sim.state.seats[0].pos.x;
            sims::step_ticks(&mut sim, 1);
            was - sim.state.seats[0].pos.x
        })
        .collect()
}

#[test]
fn what_takes_hold_of_a_body_puts_it_out_a_step_a_tick() {
    // Stood well within a railing's reach, as a body stepped up under a stair's rail is.
    let mut railed = open_well_layout();
    railed.blockers.clear();
    railed.railings = vec![ShipRailing {
        platform: 0,
        from: Vec2::new(-4.0, 0.0),
        to: Vec2::new(-1.0, 0.0),
    }];
    // Fallen within a wall's reach, as past a deck's edge.
    let walled = layout(
        &[Rect2::from_xywh(-5.0, -2.0, 5.0, 4.0)],
        &[0.0],
        &[Rect2::from_xywh(-4.0, -0.1, 3.0, 0.1)],
    );
    // Swum within the reach of one that stands in the sea, clear of the deck.
    let mut awash = walled.clone();
    awash.platforms[0].area = Rect2::from_xywh(-5.0, -6.0, 5.0, 4.0);
    awash.blockers[0].bottom = -2.0 * awash.freeboard;
    let first = |rules: BrawlRules, made: &ShipLayout, body: PlayerBody| {
        let mut sim = sim_under(made.clone(), rules);
        let at = Vec3::new(-2.5, 0.0, 0.05);
        match body {
            PlayerBody::Airborne => sims::fly(&mut sim, 0, at.with_y(0.5), Vec3::ZERO),
            PlayerBody::Swimming => sims::swim(&mut sim, 0, at, 0.0),
            _ => sims::place(&mut sim, 0, at, 0.0),
        }
        let mut most: f64 = 0.0;
        for _ in 0..6 {
            let was = sim.state.seats[0].pos;
            sims::step_ticks(&mut sim, 1);
            most = SimMath::max(most, (sim.state.seats[0].pos.z - was.z).abs());
        }
        (most, sim.state.seats[0].pos.z)
    };
    let radius = deck::rules().body_radius;
    let step = sim::movement::Movement::PART_STEP;
    for (made, body) in [
        (&railed, PlayerBody::Grounded),
        (&walled, PlayerBody::Airborne),
        (&awash, PlayerBody::Swimming),
    ] {
        let (theirs, _) = first(held_at_once(), made, body);
        assert!(theirs > 0.3, "{body:?}, the reference's: at once, {theirs}");
        let (ours, last) = first(deck::rules(), made, body);
        assert!(ours < step + 1e-6, "{body:?}, a step a tick: {ours}");
        sims::within(last, radius, PRESSED, "then held whole");
    }
}

#[test]
fn a_crate_a_body_falls_within_reach_of_puts_it_out_a_step_a_tick() {
    let fallen = |rules: BrawlRules| {
        let open = layout(&[Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0)], &[0.0], &[]);
        let cargo = vec![deck::crate_at(Vec3::ZERO)];
        let mut sim = sim_under(deck::crated(cargo, Some(open)), rules);
        sims::fly(&mut sim, 0, Vec3::new(0.0, 0.5, 0.5), Vec3::ZERO);
        let mut most: f64 = 0.0;
        for _ in 0..Ticks::RATE {
            let was = sim.state.seats[0].pos;
            sims::step_ticks(&mut sim, 1);
            most = SimMath::max(most, (sim.state.seats[0].pos.z - was.z).abs());
        }
        let apart = sim.state.seats[0].pos - sim.state.props[0].pos;
        (most, Vec2::new(apart.x, apart.z).length())
    };
    let (theirs, _) = fallen(held_at_once());
    assert!(theirs > 0.2, "the reference's: at once, {theirs}");
    let (ours, apart) = fallen(deck::rules());
    let step = sim::movement::Movement::PART_STEP;
    assert!(ours < step + 1e-6, "a step a tick: {ours}");
    let clear = deck::rules().body_radius + deck::crate_at(Vec3::ZERO).radius;
    assert!(apart > clear - 0.01, "then clear of it: {apart} of {clear}");
}

#[test]
fn two_bodies_stood_in_one_another_part_a_step_a_tick() {
    let step = sim::movement::Movement::PART_STEP;
    let whole = parted(0.2, 0.0);
    assert!(
        (whole[0] - 0.3).abs() < 1e-6,
        "the reference's: at once, {whole:?}"
    );

    let eased = parted(0.2, deck::rules().foot_round);
    for (tick, moved) in eased.iter().take(3).enumerate() {
        assert!(
            (moved - step).abs() < 1e-6,
            "tick {tick}: a step, {eased:?}"
        );
    }
    assert!(eased[3].abs() < 1e-6, "then apart: {eased:?}");

    let touching = parted(0.76, deck::rules().foot_round);
    assert!(
        (touching[0] - 0.02).abs() < 1e-6,
        "under a step: at once, {touching:?}"
    );
}
