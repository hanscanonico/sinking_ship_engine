//! BotReckoningTests: where a bot reckons its body stands now, from where its view last saw it
//! and the walks it has sent since (BotReckoning): stepped as the sim steps a body, a railing
//! holds the reckoned body as it holds the body (#557, #589).
//!
//! `ABodyHeldByARailingIsReckonedWhereTheSimHoldsIt` steps a MatchSim to compare, and waits
//! for MatchConfig (P4); the other three are here.

mod common;

use std::sync::Arc;

use common::deck;
use indexmap::IndexMap;
use sim::ai::{BotFooting, BotProfile, BotReckoning, WalkGraph};
use sim::player_state::PlayerBody;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::{InputFrame, Rect2, Shared, ShipLayout, ShipPlatform, ShipRailing, Surfaces, Vec2, Vec3};

const TANK_TOP: f64 = -18.1875;

/// The Titanic's tank top by the manhole, east of railing 1242's strip.
fn by_the_manhole() -> Vec3 {
    Vec3::new(58.05, TANK_TOP, -0.85).held()
}

const RAILING_1242_X: f64 = 57.66;

/// The steamer's hatch stair: its head, and its side.
const HATCH_HEAD: f64 = -12.85;
const HATCH_SIDE: f64 = 0.55;
const SEEN_TICK: i32 = 300;

fn bot() -> Arc<BotProfile> {
    let root = deck::root();
    Arc::new(
        BotProfile::for_tier(&root, "normal")
            .unwrap()
            .expect("normal"),
    )
}

fn graph_of(layout: ShipLayout) -> Shared<WalkGraph> {
    let layout = Arc::new(layout);
    let surfaces = Shared::new(deck::surfaces(&layout));
    Shared::new(WalkGraph::new(layout, surfaces, Arc::new(deck::rules())))
}

fn under(graph: &Shared<WalkGraph>, at: Vec3) -> i32 {
    let surfaces = graph.borrow().surfaces();
    let step = deck::rules().step_height;
    let on = surfaces.borrow().under(at, step, Surfaces::NONE);
    on
}

/// A reckoning standing on a graph's floors, having sent a walk every tick from SeenTick on.
fn reckoning(graph: &Shared<WalkGraph>, walk: Vec2) -> BotReckoning {
    let rules = Arc::new(deck::rules());
    let profile = bot();
    let mut reckoning = BotReckoning::new(Arc::clone(&profile), Arc::clone(&rules));
    let surfaces = graph.borrow().surfaces();
    let footing = BotFooting::new(
        surfaces.clone(),
        graph.clone(),
        Arc::clone(&rules),
        profile.edge_margin_m,
        0.0,
    );
    reckoning.stand_on(Shared::new(footing), surfaces);
    for tick in SEEN_TICK..SEEN_TICK + profile.reaction_ticks {
        let look = InputFrame::quantize_yaw(walk.angle());
        reckoning.sent(InputFrame {
            seat: 0,
            tick,
            move_: InputFrame::quantize(walk),
            look_yaw: look,
            buttons: 0,
        });
    }

    reckoning
}

/// A seat as a view saw it: at a point on a surface, at rest, on its feet.
fn seen(pos: Vec3, surface: i32) -> Snapshot {
    let mut me = IndexMap::new();
    me.insert("pos".to_string(), SnapValue::Vec3(pos));
    me.insert("vel".to_string(), SnapValue::Vec3(Vec3::ZERO));
    me.insert("surface".to_string(), SnapValue::Int(surface));
    me.insert(
        "state".to_string(),
        SnapValue::Int(PlayerBody::Grounded as i32),
    );
    me.insert("stagger".to_string(), SnapValue::Int(0));
    me.insert("hitstop".to_string(), SnapValue::Int(0));
    me
}

#[test]
fn a_walk_into_the_railing_of_the_floor_beside_it_is_not_carried() {
    let graph = graph_of(deck::layout("titanic"));
    let floor = under(&graph, by_the_manhole());
    let strip = under(
        &graph,
        Vec3::new(RAILING_1242_X + 0.07, TANK_TOP, -0.85).held(),
    );
    assert_ne!(
        floor, strip,
        "seen on the floor east of the railing's strip"
    );
    let me = seen(by_the_manhole(), floor);
    for walk in [Vec2::LEFT, Vec2::new(-1.0, 0.2).normalized()] {
        let reckoning = reckoning(&graph, walk);

        // Stepped as the sim steps its body: into the strip, and pushed back out of the
        // railing once its middle is over the strip, never past it (#557).
        let stepped = reckoning.by_steps(&me, SEEN_TICK, by_the_manhole());
        assert!(
            stepped.x > RAILING_1242_X,
            "{walk}: stepped, held by the railing"
        );
        assert_eq!(
            stepped.y, TANK_TOP,
            "{walk}: stepped, still on the tank top"
        );

        // Walked at full pace, held the same way (#589).
        let walked = reckoning.by_walks(&me, SEEN_TICK, by_the_manhole());
        assert!(
            walked.x > RAILING_1242_X,
            "{walk}: walked, held by the railing"
        );
        assert_eq!(walked.y, TANK_TOP, "{walk}: walked, still on the tank top");
    }

    // Pressing away from the railing, nothing stands across the walk.
    let away = reckoning(&graph, Vec2::RIGHT).by_steps(&me, SEEN_TICK, by_the_manhole());
    assert!(
        away.x > by_the_manhole().x + 0.5,
        "away from it: carried on"
    );
}

#[test]
fn a_walk_off_a_stairs_side_through_its_railing_is_not_carried() {
    let graph = graph_of(deck::layout("steamer"));
    let rules = deck::rules();
    let surfaces = graph.borrow().surfaces();
    let stair = under(&graph, Vec3::new(HATCH_HEAD + 0.05, 0.0, 0.0).held());
    assert!(surfaces.borrow().is_ramp(stair), "the hatch");
    let mut at = Vec3::new(HATCH_HEAD + 0.25, 0.0, HATCH_SIDE - rules.body_radius).held();
    at = at.with_y(surfaces.borrow().height_at(stair, at)).held();
    let me = seen(at, stair);
    let stepped = reckoning(&graph, Vec2::DOWN).by_steps(&me, SEEN_TICK, at);
    assert_eq!(
        stepped.held(),
        at,
        "held by the main deck's railing along the stair's side"
    );

    // Down the stair, nothing stands across the walk.
    let down = reckoning(&graph, Vec2::RIGHT).by_steps(&me, SEEN_TICK, at);
    assert!(down.x > at.x + 0.5, "down the stair: carried on");
}

/// #589's five cases on ramp 38's head drawn small: by its walks taken at full pace, its body is
/// held by the railing tick by tick as BySteps holds it. Held, it goes round the end only once
/// its middle is past it.
#[test]
fn a_walk_held_by_a_railing_is_reckoned_on_the_side_it_came_from() {
    let graph = graph_of(railed_floor());
    let cases = [
        (
            Vec3::new(-0.57, 0.0, 0.19),
            Vec3::new(2.76, 0.0, 0.43),
            Vec2::new(0.97, -0.24),
        ),
        (
            Vec3::new(-0.40, 0.0, 0.15),
            Vec3::ZERO,
            Vec2::new(0.53, -0.85),
        ),
        (
            Vec3::new(-0.40, 0.0, 0.15),
            Vec3::ZERO,
            Vec2::new(0.85, -0.53),
        ),
        (
            Vec3::new(-0.60, 0.0, 0.50),
            Vec3::new(3.0, 0.0, 0.0),
            Vec2::new(0.86, -0.51),
        ),
        (
            Vec3::new(-0.06, 0.0, -0.04),
            Vec3::new(3.0, 0.0, 0.3),
            Vec2::new(0.29, 0.96),
        ),
    ];
    for (pos, vel, pressed) in cases {
        let mut me = seen(pos.held(), 0);
        me.insert("vel".to_string(), SnapValue::Vec3(vel.held()));
        let reckoning = reckoning(&graph, pressed.held().normalized().held());
        let walked = reckoning.by_walks(&me, SEEN_TICK, reckoning.reckon(&me));
        let beside = walked.z >= 0.0 && walked.z <= 3.0;
        assert!(
            !(beside && walked.x > 0.0),
            "seen at {pos} going {vel}, pressing {pressed}: {walked}: not through the railing"
        );
    }
}

/// Ramp 38's head on the Titanic's D deck, drawn small: the floor west of the stair's well,
/// railed along the well from its head at z 0 on, and east of the railing the floor a body would
/// stand on past it.
fn railed_floor() -> ShipLayout {
    let mut layout = ShipLayout {
        freeboard: 3.0,
        ..ShipLayout::default()
    };
    for area in [
        Rect2::from_xywh(-2.0, -2.0, 2.0, 5.0),
        Rect2::from_xywh(0.0, -2.0, 1.0, 5.0),
    ] {
        layout.platforms.push(ShipPlatform {
            area,
            ..ShipPlatform::default()
        });
    }

    layout.railings = vec![ShipRailing {
        platform: 0,
        from: Vec2::new(0.0, 0.0),
        to: Vec2::new(0.0, 3.0),
    }];
    layout.spawns = vec![Vec3::new(-1.0, 0.0, 2.0)];
    layout
}
