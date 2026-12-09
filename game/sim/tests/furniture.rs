//! C#'s FurnitureTests, test for test (from the Godot tests/unit/core/test_furniture.gd).
//! Furniture among her props (PropKind, Hazards): a dining table and a chair are crates of kinds
//! of their own — lifted by the water only at a draft of their own and riding that deep, afloat
//! aboard rather than lost, giving way to a body walking into them, a chair harmless and with no
//! lid — and no shove sends a prop faster than itself.

mod common;

use common::{deck, matches, sims};
use sim::brawl_rules::BrawlRules;
use sim::hazards::Hazards;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::prop_kind::PropKind;
use sim::prop_kinds::PropKinds;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_prop::ShipProp;
use sim::shove_resolver::Hit;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::sink_scenario::SinkScenario;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sims::within;
use std::sync::Arc;

#[test]
fn a_kind_of_furniture_is_checked() {
    let mut kind = PropKind {
        lid: true,
        gives_way: true,
        ..PropKind::default()
    };
    assert!(kind
        .problems()
        .contains(&"prop kind: only a solid one has a lid, gives way or is harmless".to_string()));
    kind.solid = true;
    kind.radius = 0.5;
    kind.height = 0.75;
    kind.draft = 0.8;
    assert!(kind
        .problems()
        .contains(&"prop kind: a draft is 0 or more, and no deeper than its height".to_string()));
    kind.draft = 0.6;
    assert!(kind.problems().is_empty());
    let kinds = PropKinds::new(&matches::root());
    for name in ["dining_table", "dining_chair"] {
        assert!(
            kinds.named(name).expect("a kind").problems().is_empty(),
            "{name}"
        );
    }
}

#[test]
fn an_aground_slack_as_deep_as_the_water_that_lifts_cargo_is_refused() {
    let mut rules = matches::rules();
    rules.crate_aground_slack = rules.crate_lift_depth;
    assert!(rules.problems().contains(
        &"brawl rules: crate_aground_slack must be less than crate_lift_depth".to_string()
    ));
}

const SHOVE: i32 = InputFrame::SHOVE;

fn rules() -> BrawlRules {
    matches::rules()
}

fn kind(name: &str) -> Arc<PropKind> {
    PropKinds::new(&matches::root())
        .named(name)
        .expect("a kind")
}

/// The sea from the flat deck's edge rising so many metres over it in some seconds, then held.
fn rising(metres: f64, seconds: f64) -> SinkScenario {
    let edge = deck::layout("flat_deck").freeboard;
    sims::scenario_of(
        &[[0.0, edge, 0.0, 0.0], [seconds, edge + metres, 0.0, 0.0]],
        0.0,
    )
}

/// The water over a point as a sim's last step had it.
fn water(sim: &MatchSim, point: Vec3) -> f64 {
    sim.schedule.pose_at(sim.state.tick - 1).water_height(point)
}

/// The flat deck carrying some props, with a roof so many metres over the deck from x -2 to 2
/// across her beam — none when it is negative: test data.
fn laid(props: Vec<ShipProp>, roof: f64) -> ShipLayout {
    let mut layout = deck::crated(props, None);
    if roof >= 0.0 {
        layout.platforms.push(ShipPlatform {
            name: "roof".into(),
            area: Rect2::from_xywh(-2.0, -4.0, 4.0, 8.0),
            height: roof,
            ..ShipPlatform::default()
        });
    }

    layout
}

fn laid_one(prop: ShipProp) -> ShipLayout {
    laid(vec![prop], -1.0)
}

/// A match on a layout under a sinking, its one seat standing dry on the roof (laid) so many
/// metres up, so the match goes on however deep the deck floods.
fn kept_dry(sinking: SinkScenario, layout: ShipLayout, roof: f64) -> MatchSim {
    let mut sim = sims::sim(1, Some(sinking), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(1.5, roof, 3.5), 0.0);
    sim
}

/// How fast a prop of a sim slides at its fastest over so many ticks from seat 0 pressing Shove
/// for one of them and letting go.
fn shoved(sim: &mut MatchSim, prop: usize, ticks: i32) -> f64 {
    let mut fastest: f64 = 0.0;
    for tick in 0..ticks {
        let buttons = if tick == 0 { SHOVE } else { 0 };
        sims::step_frame(sim, sims::frame(0, Vec2::ZERO, buttons, f64::NAN), 1);
        let vel = sim.state.props[prop].vel;
        fastest = SimMath::max(
            fastest,
            SimMath::round_to_single(Vec2::new(vel.x, vel.z).held().length()),
        );
    }

    fastest
}

#[test]
fn a_table_stands_in_the_water_until_it_floats() {
    let at = Vec3::new(-8.0, 0.0, 0.0);
    let mut sim = kept_dry(rising(1.2, 12.0), laid(vec![sims::table(at)], 2.5), 2.5);
    let draft = kind("dining_table").draft;
    assert!(
        draft > rules().crate_lift_depth,
        "a table rides deeper than cargo is lifted at"
    );
    sims::step_ticks(&mut sim, Ticks::from_seconds(5.0));
    let depth = water(&sim, at);
    assert!(
        depth >= rules().crate_lift_depth && depth <= draft,
        "deep enough to lift cargo: {depth}"
    );
    assert_eq!(
        sim.state.props[0].body,
        PropBody::Grounded,
        "the table still stands"
    );
    assert_eq!(sim.state.props[0].pos.y, 0.0);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(2.5));
    let table = &sim.state.props[0];
    assert_eq!(
        table.body,
        PropBody::Floating,
        "lifted once its draft is under water"
    );
    assert_eq!(sims::of(&events, EventKind::PropAfloat).len(), 1);
    within(
        table.pos.y,
        water(&sim, at) - draft,
        0.0001,
        "riding its draft deep",
    );
}

/// The sea over the flat deck risen to a chair's draft in 4 s, wavering 4 mm either side of it
/// — as a room's water does while she pitches — until so many seconds, then fallen so far under
/// the draft a second later and back at it a second after.
fn wavering(until: f64, fall: f64) -> SinkScenario {
    let edge = deck::layout("flat_deck").freeboard;
    let draft = kind("dining_chair").draft;
    let mut rows = vec![[0.0, edge, 0.0, 0.0], [4.0, edge + draft + 0.004, 0.0, 0.0]];
    let mut at = 4.2;
    let mut under = true;
    while at < until {
        rows.push([
            at,
            edge + draft + (if under { -0.004 } else { 0.004 }),
            0.0,
            0.0,
        ]);
        under = !under;
        at += 0.2;
    }

    rows.push([until + 1.0, edge + draft - fall, 0.0, 0.0]);
    rows.push([until + 2.0, edge + draft + 0.004, 0.0, 0.0]);
    sims::scenario_of(&rows, 0.0)
}

#[test]
fn a_chair_afloat_in_water_wavering_at_its_draft_is_announced_once() {
    let at = Vec3::new(-8.0, 0.0, 0.0);
    let slack = rules().crate_aground_slack;
    let mut sim = kept_dry(
        wavering(10.0, slack * 2.0),
        laid(vec![sims::chair(at, 0.0)], 2.5),
        2.5,
    );
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(4.1));
    assert_eq!(
        sim.state.props[0].body,
        PropBody::Floating,
        "lifted as the water reached its draft"
    );
    assert_eq!(sims::of(&events, EventKind::PropAfloat).len(), 1);
    let mut lowest = sim.state.props[0].pos.y;
    let mut highest = sim.state.props[0].pos.y;
    let mut stood = 0;
    let mut again = 0;
    let ticks = Ticks::from_seconds(5.9);
    for _ in 0..ticks {
        again += sims::of(&sims::step_ticks(&mut sim, 1), EventKind::PropAfloat).len();
        let chair = &sim.state.props[0];
        stood += i32::from(chair.body != PropBody::Floating);
        lowest = SimMath::min(lowest, chair.pos.y);
        highest = SimMath::max(highest, chair.pos.y);
    }

    assert_eq!(again, 0, "not announced again while it stays afloat");
    assert_eq!(
        stood, 0,
        "afloat all along, never set down and lifted by turns"
    );
    assert!(highest - lowest < 0.01, "its height steady");
    sims::step_ticks(&mut sim, Ticks::from_seconds(1.0));
    assert_eq!(
        sim.state.props[0].body,
        PropBody::Grounded,
        "set down once the water fell well short"
    );
    assert_eq!(sim.state.props[0].pos.y, 0.0);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(1.0));
    assert_eq!(
        sim.state.props[0].body,
        PropBody::Floating,
        "and lifted again at its draft"
    );
    assert_eq!(sims::of(&events, EventKind::PropAfloat).len(), 1);
}

#[test]
fn furniture_afloat_rides_pressed_under_a_roof_where_cargo_is_lost() {
    let props = vec![
        sims::table(Vec3::new(0.0, 0.0, -1.5)),
        deck::crate_at(Vec3::new(0.0, 0.0, 1.5)),
    ];
    let roof = 1.2;
    let mut sim = kept_dry(rising(1.1, 6.0), laid(props, roof), roof);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(7.0));
    within(water(&sim, Vec3::ZERO), 1.1, 0.0001, "the water");
    let table = &sim.state.props[0];
    let crate_ = &sim.state.props[1];
    assert_eq!(
        crate_.body,
        PropBody::Lost,
        "cargo is lost as its lid meets the roof"
    );
    assert_eq!(table.body, PropBody::Floating, "a table is kept afloat");
    let height = kind("dining_table").height;
    within(table.pos.y, roof - height, 0.0001, "pressed under the roof");
    let lost = sims::of(&events, EventKind::PropLost);
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].prop, 1);
}

#[test]
fn furniture_falling_into_the_water_comes_down_afloat_where_cargo_is_lost() {
    let props = vec![
        sims::chair(Vec3::new(-4.0, 0.0, 0.0), 0.0),
        deck::crate_at(Vec3::new(4.0, 0.0, 0.0)),
    ];
    let mut sim = kept_dry(rising(0.8, 1.0), laid(props, 2.5), 2.5);
    sims::step_ticks(&mut sim, Ticks::from_seconds(2.0));
    for crate_ in sim.state.props.iter_mut() {
        crate_.body = PropBody::Airborne;
        crate_.pos = crate_.pos.with_y(3.0);
        crate_.vel = Vec3::ZERO;
        crate_.surface = Surfaces::NONE;
    }

    sims::step_ticks(&mut sim, Ticks::from_seconds(1.5));
    let chair = &sim.state.props[0];
    assert_eq!(
        chair.body,
        PropBody::Floating,
        "the chair comes down afloat"
    );
    let draft = kind("dining_chair").draft;
    within(
        chair.pos.y,
        water(&sim, chair.pos) - draft,
        0.0001,
        "at its draft",
    );
    assert_eq!(
        sim.state.props[1].body,
        PropBody::Lost,
        "the crate goes into the sea"
    );
}

#[test]
fn a_walker_pushes_a_chair_before_it_and_leans_on_cargo() {
    let mut pushing = sims::sim(
        1,
        None,
        Some(laid_one(sims::chair(Vec3::new(0.0, 0.0, 0.0), 0.0))),
    );
    sims::place(&mut pushing, 0, Vec3::new(-1.0, 0.0, 0.0), 0.0);
    sims::step_frame(
        &mut pushing,
        sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN),
        Ticks::RATE,
    );
    let pushed = &pushing.state.props[0];
    assert!(pushed.pos.x > 2.0, "the chair goes on before the body");
    assert!(pushing.state.seats[0].pos.x > 1.0, "and the body after it");
    within(pushed.pos.z, 0.0, 0.0001, "straight on");

    let mut leaning = sims::sim(
        1,
        None,
        Some(laid_one(deck::crate_at(Vec3::new(0.0, 0.0, 0.0)))),
    );
    sims::place(&mut leaning, 0, Vec3::new(-1.0, 0.0, 0.0), 0.0);
    sims::step_frame(
        &mut leaning,
        sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN),
        Ticks::RATE,
    );
    assert_eq!(
        leaning.state.props[0].pos,
        Vec3::ZERO,
        "a laden crate does not give to a walk"
    );
    let reach = leaning.config.ship.props[0].radius + rules().body_radius;
    within(
        leaning.state.seats[0].pos.x,
        -reach,
        0.01,
        "the body leans on it",
    );
}

#[test]
fn a_shove_sends_a_light_prop_no_faster_than_itself() {
    let mut sim = sims::sim(
        1,
        None,
        Some(laid_one(sims::chair(Vec3::new(0.9, 0.0, 0.0), 0.0))),
    );
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    let fastest = shoved(&mut sim, 0, Ticks::RATE);
    let knockback = rules().knockback;
    let light = rules().body_mass / sim.config.ship.props[0].mass;
    assert!(
        light > 1.0,
        "lighter than a body: by the masses alone it would fly off faster"
    );
    assert!(
        fastest <= knockback + 0.0001,
        "never faster than the shove: {fastest}"
    );
    assert!(
        fastest > knockback * 0.8,
        "but sent at about its speed: {fastest}"
    );

    let mut heavy = sims::sim(
        1,
        None,
        Some(laid_one(deck::crate_at(Vec3::new(1.0, 0.0, 0.0)))),
    );
    sims::place(&mut heavy, 0, Vec3::ZERO, 0.0);
    let sent = shoved(&mut heavy, 0, Ticks::RATE);
    let weighed = knockback * rules().body_mass / heavy.config.ship.props[0].mass;
    within(
        sent,
        weighed,
        0.0001,
        "a laden crate still by the two masses",
    );
}

/// A Godot Vector2 times a number: each of its floats times the number's float.
fn times(vector: Vec2, scale: f64) -> Vec2 {
    (vector * SimMath::round_to_single(scale)).held()
}

/// A Godot Vector2 over a number: each of its floats over the number's float.
fn over(vector: Vec2, divisor: f64) -> Vec2 {
    (vector / SimMath::round_to_single(divisor)).held()
}

/// A platform's goldens hold its matches to the bit: a crate heavier than a body is sent as it
/// always was, the shove's speed times the body's mass over the crate's in that order — the
/// weight worked out first rounds apart for some shoves. The vectors of the Godot test are
/// worked here as its 32-bit ones are (times, over).
#[test]
fn a_laden_crate_is_sent_to_the_bit_as_before_furniture() {
    let mut sim = sims::sim(
        1,
        None,
        Some(laid_one(deck::crate_at(Vec3::new(1.0, 0.0, 0.0)))),
    );
    let hazards = Hazards::new(Arc::clone(&sim.config), sim.surfaces.clone(), 0, None, None);
    let body = rules().body_mass;
    let mass = sim.config.ship.props[0].mass;
    let speed = rules().knockback;
    assert!(mass > body, "laden");
    let mut direction = Vec2::RIGHT;
    for degrees in 0..360 {
        direction = Vec2::RIGHT
            .rotated(SimMath::deg_to_rad(degrees as f64 + 0.5))
            .held();
        if over(times(times(direction, speed), body), mass)
            != times(times(direction, speed), body / mass)
        {
            break;
        }
    }

    assert_ne!(
        over(times(times(direction, speed), body), mass),
        times(times(direction, speed), body / mass),
        "one apart"
    );
    hazards.shove(&mut sim.state, &Hit::new(0, 1, direction), 1, speed, 0);
    let vel = sim.state.props[0].vel;
    assert_eq!(
        Vec2::new(vel.x, vel.z).held(),
        over(times(times(direction, speed), body), mass)
    );
}

#[test]
fn a_chair_running_into_a_body_never_staggers_it_as_a_table_does() {
    for name in ["dining_chair", "dining_table"] {
        let start = Vec3::new(-1.8, 0.0, 0.0);
        let prop = if name == "dining_chair" {
            sims::chair(start, 0.0)
        } else {
            sims::table(start)
        };
        let mut sim = sims::sim(1, None, Some(laid_one(prop)));
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sim.state.props[0].vel = Vec3::new(6.0, 0.0, 0.0);
        let events = sims::step_ticks(&mut sim, Ticks::RATE / 2);
        let body = &sim.state.seats[0];
        if name == "dining_chair" {
            assert!(
                sims::of(&events, EventKind::PropHit).is_empty(),
                "a chair hits nobody"
            );
            assert_eq!(body.stagger_ticks, 0, "nor staggers anyone");
            assert!(body.pos.x > 0.001, "it nudges the body");
        } else {
            assert_eq!(
                sims::of(&events, EventKind::PropHit).len(),
                1,
                "a table hits the body"
            );
        }
    }
}

#[test]
fn a_table_has_a_lid_to_stand_on_and_a_chair_none() {
    let props = vec![
        sims::table(Vec3::new(-3.0, 0.0, 0.0)),
        sims::chair(Vec3::new(3.0, 0.0, 0.0), 0.0),
    ];
    let heights = [props[0].height, props[1].height];
    let mut sim = sims::sim(1, None, Some(laid(props, -1.0)));
    sims::place(&mut sim, 0, Vec3::new(10.0, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut sim, 1);
    let step = rules().step_height;
    let surfaces = sim.surfaces.borrow();
    let lids = surfaces.count();
    let table_top = Vec3::new(-3.0, heights[0], 0.0).held();
    assert_eq!(
        surfaces.under(table_top, step, Surfaces::NONE),
        lids,
        "a body stands on the table"
    );
    assert_eq!(
        surfaces.landing((table_top + Vec3::UP).held(), Surfaces::NONE),
        lids,
        "and lands on it"
    );
    let chair_top = Vec3::new(3.0, heights[1], 0.0).held();
    assert_eq!(
        surfaces.under(chair_top, step, Surfaces::NONE),
        Surfaces::NONE,
        "nothing to stand on over a chair"
    );
    assert_eq!(
        surfaces.landing((chair_top + Vec3::UP).held(), Surfaces::NONE),
        0,
        "a fall goes on to the deck"
    );
    let held = surfaces.obstacle_contacts(
        Vec3::new(2.5, 0.0, 0.0),
        0.4,
        1.7,
        step,
        Surfaces::NONE,
        f64::INFINITY,
        -1.0,
        false,
        None,
    );
    assert_eq!(held.len(), 1, "but the chair holds a body back");
    assert_eq!(held[0].prop, 1);
}
