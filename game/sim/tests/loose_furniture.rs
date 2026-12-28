//! Her loose furniture (ADR 0255): boxes of her data made props that never turn.

use crate::common;

use common::{deck, matches, sims};
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::prop_kinds::PropKinds;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_prop::ShipProp;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::sink_scenario::SinkScenario;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const HIGH: f64 = 0.9;

fn boxed(middle: Vec2, size: Vec2, loose: bool) -> ShipBlocker {
    ShipBlocker {
        area: Rect2::new(middle - size * 0.5, size),
        bottom: 0.0,
        top: HIGH,
        loose,
        ..ShipBlocker::default()
    }
}

/// The flat deck with these boxes on it, the loose ones (middle, size) made props.
fn furnished(loose: &[(Vec2, Vec2)], fixed: &[(Vec2, Vec2)]) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    for &(middle, size) in fixed {
        layout.blockers.push(boxed(middle, size, false));
    }
    for &(middle, size) in loose {
        layout.blockers.push(boxed(middle, size, true));
    }
    layout.loosen(&Arc::new(PropKinds::new(&matches::root())));
    layout
}

/// A prop's box in her plane as it stands now.
fn stands(sim: &MatchSim, prop: usize) -> Rect2 {
    let span = sim.config.ship.props[prop].span();
    let pos = sim.state.props[prop].pos;
    Rect2::new(Vec2::new(pos.x, pos.z) - span, span * 2.0)
}

/// How far a point is outside a box; nought inside.
fn clear_of(area: Rect2, point: Vec2) -> f64 {
    let end = area.position + area.size;
    let (before, past) = (area.position - point, point - end);
    let x = SimMath::max(SimMath::max(before.x, past.x), 0.0);
    let z = SimMath::max(SimMath::max(before.y, past.y), 0.0);
    Vec2::new(x, z).length()
}

fn rising(metres: f64, seconds: f64) -> SinkScenario {
    let edge = deck::layout("flat_deck").freeboard;
    sims::scenario_of(
        &[[0.0, edge, 0.0, 0.0], [seconds, edge + metres, 0.0, 0.0]],
        0.0,
    )
}

#[test]
fn her_loose_boxes_become_her_last_props() {
    let settee = (Vec2::new(-3.0, 1.0), Vec2::new(1.8, 0.7));
    let counter = (Vec2::new(5.0, -2.0), Vec2::new(2.0, 0.6));
    let layout = furnished(&[settee], &[counter]);
    assert_eq!(
        layout.blockers.len(),
        2,
        "her boxes are kept as her data has them"
    );
    assert!(layout.blockers[0].is_solid(), "the counter stays solid");
    assert_eq!(layout.blockers[0].prop, -1);
    assert!(
        !layout.blockers[1].is_solid(),
        "a prop stands for the settee"
    );
    assert_eq!(layout.blockers[1].prop, 0);
    let size = layout.blockers[1].area.size;
    sims::within(size.x, settee.1.x, 1e-6, "its length");
    let prop = &layout.props[0];
    let kind = PropKinds::new(&matches::root())
        .named(ShipLayout::FURNITURE)
        .expect("the kind");
    assert!(kind.problems().is_empty(), "{:?}", kind.problems());
    assert_eq!(prop.kind, ShipLayout::FURNITURE);
    assert_eq!(prop.span(), size * 0.5, "as wide as her data's box");
    assert_eq!(prop.height, HIGH);
    assert!(prop.radius > 0.0 && prop.radius <= kind.loosened.corner);
    sims::within(
        prop.mass,
        kind.loosened.density * 1.8 * 0.7 * HIGH,
        1e-4,
        "weighed by its size",
    );
    assert!(layout.problems(1).is_empty(), "{:?}", layout.problems(1));

    let mut plain = deck::layout("flat_deck");
    plain.blockers.push(boxed(settee.0, settee.1, false));
    plain.loosen(&Arc::new(PropKinds::new(&matches::root())));
    assert!(plain.props.is_empty() && plain.blockers[0].is_solid());
}

#[test]
fn a_seat_walking_into_a_settee_pushes_it_by_its_side() {
    // 0.8 m off its middle: the circle within its short side would be walked past.
    let layout = furnished(&[(Vec2::new(0.0, 1.5), Vec2::new(1.8, 0.7))], &[]);
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(0.8, 0.0, 0.0), 90.0);
    let rules = matches::rules();
    let walk = sims::frame(0, Vec2::new(0.0, 1.0), 0, f64::NAN);
    let from = sim.state.props[0].pos;
    for _ in 0..Ticks::from_seconds(0.5) {
        sims::step_frame(&mut sim, walk, 1);
        let seat = sim.state.seats[0].pos;
        let gap = clear_of(stands(&sim, 0), Vec2::new(seat.x, seat.z));
        assert!(
            gap > rules.body_radius - rules.body_give - 0.02,
            "never inside it: {gap} at {seat:?}"
        );
    }
    let now = sim.state.props[0].pos;
    assert!(now.z > from.z + 0.5, "pushed along: {from:?} to {now:?}");
    assert!(
        sim.state.seats[0].pos.z > 0.5,
        "the seat walks on behind it"
    );
    assert_eq!(sim.state.props[0].body, PropBody::Grounded);
}

#[test]
fn a_seat_walking_into_a_bench_a_wall_holds_is_held_not_struck() {
    let rules = matches::rules();
    // Its light seat board before its heavy back, as her benches are boxed, a wall behind them.
    let board = (Vec2::new(0.0, 1.5), Vec2::new(2.84, 0.18));
    let back = (Vec2::new(0.0, 1.83), Vec2::new(2.84, 0.44));
    let wall = (Vec2::new(0.0, 2.5), Vec2::new(6.0, 0.4));
    let layout = furnished(&[board, back], &[wall]);
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -2.0), 90.0);
    let walk = sims::frame(0, Vec2::new(0.0, 1.0), 0, f64::NAN);
    let mut fastest: f64 = 0.0;
    let mut hits = 0;
    for _ in 0..Ticks::from_seconds(3.0) {
        let events = sims::step_frame(&mut sim, walk, 1);
        hits += sims::of(&events, EventKind::PropHit).len();
        let seat = &sim.state.seats[0];
        fastest = SimMath::max(fastest, seat.vel.z);
        assert!(seat.vel.z > -0.5, "thrown back: {:?}", seat.vel);
    }

    assert!(
        fastest >= rules.crate_impact_speed,
        "it walked in fast enough for a blow: {fastest}"
    );
    assert_eq!(hits, 0, "a bench it pushed onto a wall strikes nobody");
    let seat = &sim.state.seats[0];
    assert_eq!(seat.stagger_ticks, 0, "nor staggers anyone");
    let reach = clear_of(stands(&sim, 0), Vec2::new(seat.pos.x, seat.pos.z));
    assert!(
        (reach - rules.body_radius).abs() < 0.07,
        "leaning on it: {reach} at {:?}",
        seat.pos
    );
}

/// ADR 0280: a light box in the corner of two walls, a seat walking into it along one.
#[test]
fn a_seat_pushing_a_box_onto_what_backs_it_stands_still_against_it() {
    let walked = |reach: f64| {
        let chest = (Vec2::new(0.74, 1.5), Vec2::new(0.3, 0.48));
        let behind = (Vec2::new(0.0, 1.95), Vec2::new(6.0, 0.4));
        let beside = (Vec2::new(1.1, 0.0), Vec2::new(0.4, 6.0));
        let layout = furnished(&[chest], &[behind, beside]);
        let mut sim = sims::sim_with(layout, |rules| rules.backed_reach = reach);
        sims::place(&mut sim, 0, Vec3::new(0.2, 0.0, -1.0), 90.0);
        let walk = sims::frame(0, Vec2::new(1.0, 1.0), 0, f64::NAN);
        sims::step_frame(&mut sim, walk, Ticks::from_seconds(1.5));
        let mut metres = 0.0;
        for _ in 0..Ticks::from_seconds(1.0) {
            let was = sim.state.seats[0].pos;
            sims::step_frame(&mut sim, walk, 1);
            metres += sim.state.seats[0].pos.distance_to(was);
        }
        metres
    };
    let (given, backed) = (walked(0.0), walked(matches::rules().backed_reach));
    assert!(
        given > 0.3,
        "let in after it and put back: {given} m in a second"
    );
    assert!(
        backed < 0.001,
        "held as her wall holds: {backed} m in a second"
    );
}

#[test]
fn a_sliding_table_stops_flat_against_a_wall() {
    let wall = (Vec2::new(0.0, 3.0), Vec2::new(6.0, 0.4));
    let layout = furnished(&[(Vec2::new(1.0, 0.0), Vec2::new(1.2, 0.8))], &[wall]);
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sim.state.props[0].vel = Vec3::new(0.0, 0.0, 7.5).held();
    let face = wall.0.y - wall.1.y * 0.5;
    let mut nearest = f64::MAX;
    for _ in 0..Ticks::from_seconds(3.0) {
        sims::step_ticks(&mut sim, 1);
        let area = stands(&sim, 0);
        nearest = SimMath::min(nearest, face - (area.position.y + area.size.y));
    }
    assert!(nearest > -0.02, "never through the wall: {nearest}");
    assert!(nearest < 0.05, "it reached the wall: {nearest}");
    let speed = sim.state.props[0].vel;
    assert!(speed.length() < 0.05, "at rest: {speed:?}");
}

#[test]
fn a_sliding_bench_shunts_the_one_it_meets_and_they_stay_apart() {
    let size = Vec2::new(0.6, 2.0);
    let layout = furnished(
        &[(Vec2::new(-2.0, 0.0), size), (Vec2::new(0.0, 0.9), size)],
        &[],
    );
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 3.0), 0.0);
    sim.state.props[0].vel = Vec3::new(7.0, 0.0, 0.0).held();
    let from = sim.state.props[1].pos;
    for _ in 0..Ticks::from_seconds(3.0) {
        sims::step_ticks(&mut sim, 1);
        let (first, second) = (stands(&sim, 0), stands(&sim, 1));
        let gap = second.position.x - (first.position.x + first.size.x);
        assert!(gap > -0.03, "never one in the other: {gap}");
    }
    // Their middles 0.9 m apart across: two circles of their short sides would have missed.
    assert!(
        sim.state.props[1].pos.x > from.x + 0.1,
        "the second was shunted: {:?}",
        sim.state.props[1].pos
    );
}

#[test]
fn her_rail_holds_a_box_by_its_side() {
    // Slower than breaks her rail.
    let layout = furnished(&[(Vec2::new(-6.0, 3.4), Vec2::new(2.0, 0.8))], &[]);
    let rail = 4.0;
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(10.0, 0.0, 0.0), 0.0);
    sim.state.props[0].vel = Vec3::new(0.0, 0.0, 2.0).held();
    for _ in 0..Ticks::from_seconds(3.0) {
        sims::step_ticks(&mut sim, 1);
        let area = stands(&sim, 0);
        let over = area.position.y + area.size.y - rail;
        assert!(over < 0.02, "never through her rail: {over}");
    }
    assert_eq!(sim.state.props[0].body, PropBody::Grounded);
    let area = stands(&sim, 0);
    assert!(
        area.position.y + area.size.y > rail - 0.3,
        "it reached her rail"
    );
}

#[test]
fn a_shove_lands_on_the_end_of_a_long_table() {
    // Its middle is 1.9 m off, past a shove's reach; its near end 0.5 m off.
    let layout = furnished(&[(Vec2::new(1.9, 0.0), Vec2::new(2.8, 0.8))], &[]);
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
    let mut fastest: f64 = 0.0;
    for tick in 0..Ticks::from_seconds(1.0) {
        let buttons = if tick == 0 { InputFrame::SHOVE } else { 0 };
        sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, buttons, f64::NAN), 1);
        fastest = SimMath::max(fastest, sim.state.props[0].vel.x);
    }
    assert!(fastest > 0.3, "shoved away: {fastest}");
}

#[test]
fn an_armchair_floats_once_most_of_it_is_under() {
    let at = Vec2::new(-8.0, 0.0);
    let mut layout = furnished(&[(at, Vec2::new(0.8, 0.8))], &[]);
    layout.platforms.push(sim::ship_platform::ShipPlatform {
        name: "roof".into(),
        area: Rect2::from_xywh(-2.0, -4.0, 4.0, 8.0),
        height: 2.5,
        ..sim::ship_platform::ShipPlatform::default()
    });
    let mut sim = sims::sim(1, Some(rising(1.2, 12.0)), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(1.5, 2.5, 3.5), 0.0);
    let kind = PropKinds::new(&matches::root())
        .named(ShipLayout::FURNITURE)
        .expect("the kind");
    let draft = HIGH * kind.loosened.sunk_share;
    let mut floated_at = None;
    for _ in 0..Ticks::from_seconds(12.0) {
        sims::step_ticks(&mut sim, 1);
        if floated_at.is_none() && sim.state.props[0].body == PropBody::Floating {
            let pose = sim.schedule.pose_at(sim.state.tick - 1);
            floated_at = Some(pose.water_height(Vec3::new(at.x, 0.0, at.y)));
        }
    }
    let depth = floated_at.expect("it floats");
    assert!(
        depth >= draft - 0.02 && depth < draft + 0.1,
        "lifted with {draft} m of it under: {depth}"
    );
}

#[test]
fn nothing_is_left_where_a_loose_box_stood() {
    let home = Vec2::new(0.0, 1.5);
    let layout = furnished(&[(home, Vec2::new(0.8, 0.8))], &[]);
    let mut sim = sims::sim(1, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 90.0);
    sim.state.props[0].pos = Vec3::new(-10.0, 0.0, -2.0).held();
    let walk = sims::frame(0, Vec2::new(0.0, 1.0), 0, f64::NAN);
    let mut fastest: f64 = 0.0;
    for _ in 0..Ticks::from_seconds(0.6) {
        sims::step_frame(&mut sim, walk, 1);
        let seat = &sim.state.seats[0];
        assert_eq!(seat.pos.y, 0.0, "on her deck, never on what is gone");
        assert_eq!(seat.pos.x, 0.0, "walking straight");
        fastest = SimMath::max(fastest, seat.vel.z);
    }
    let rules = matches::rules();
    assert!(sim.state.seats[0].pos.z > home.y + 0.4, "walked through");
    sims::within(fastest, rules.walk_speed, 0.01, "at a walk, unslowed");
    let step = rules.step_height;
    let under = (sim.surfaces.borrow()).under(Vec3::new(home.x, 0.0, home.y), step, -1);
    assert_eq!(under, 0, "her deck is what lies under where it stood");
}

/// Trimmed past her furniture's grip, and held there: she pulls it along her length.
fn trimmed(degrees: f64) -> SinkScenario {
    sims::scenario_of(
        &[[0.0, 0.0, degrees, 0.0], [sims::HELD, 0.0, degrees, 0.0]],
        0.0,
    )
}

#[test]
fn boxes_her_slope_holds_against_a_wall_rest_there_and_still_answer_a_push() {
    let size = Vec2::new(1.2, 0.8);
    let walls = [-4.0, 4.0].map(|x| (Vec2::new(x, 0.0), Vec2::new(0.4, 7.0)));
    let tables = [(Vec2::new(-0.8, 0.0), size), (Vec2::new(0.8, 0.0), size)];
    let layout = furnished(&tables, &walls);
    let mut sim = sims::sim(1, Some(trimmed(36.0)), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    for _ in 0..Ticks::from_seconds(8.0) {
        sims::step_ticks(&mut sim, 1);
        let (first, second) = (stands(&sim, 0), stands(&sim, 1));
        let gap = second.position.x - (first.position.x + first.size.x);
        assert!(gap > -0.01, "never one in the other: {gap}");
    }
    let low = if sim.state.props[0].pos.x < -1.0 {
        0
    } else {
        1
    };
    let held = stands(&sim, low);
    let to_wall = if low == 0 {
        held.position.x - (walls[0].0.x + 0.2)
    } else {
        (walls[1].0.x - 0.2) - (held.position.x + held.size.x)
    };
    sims::within(to_wall, 0.0, 0.01, "slid down to her wall");
    let at = [sim.state.props[0].pos, sim.state.props[1].pos];
    for _ in 0..Ticks::from_seconds(2.0) {
        sims::step_ticks(&mut sim, 1);
        for prop in 0..2 {
            let off = sim.state.props[prop].pos - at[prop];
            assert!(off.length() < 1e-5, "held, it stays: {off:?}");
            assert_eq!(sim.state.props[prop].vel, Vec3::ZERO);
        }
    }

    // Pushed along the wall between two looks at what holds it, it goes at once.
    sim.state.props[low].vel = Vec3::new(0.0, 0.0, 3.0).held();
    sims::step_ticks(&mut sim, 2);
    assert!(sim.state.props[low].pos.z > at[low].z + 0.05, "it went");
    sims::step_ticks(&mut sim, Ticks::from_seconds(3.0));
    let now = sim.state.props[low].pos;
    assert!(now.z > at[low].z + 0.3, "along the wall: {now:?}");
    sims::within(now.x, at[low].x, 0.01, "still against it");
    assert_eq!(sim.state.props[low].vel, Vec3::ZERO, "and rests again");
}

/// How far two boxes are into each other: the lesser of their overlaps along x and z.
fn into(a: Rect2, b: Rect2) -> f64 {
    let (a_end, b_end) = (a.position + a.size, b.position + b.size);
    let x = SimMath::min(a_end.x, b_end.x) - SimMath::max(a.position.x, b.position.x);
    let z = SimMath::min(a_end.y, b_end.y) - SimMath::max(a.position.y, b.position.y);
    SimMath::max(SimMath::min(x, z), 0.0)
}

#[test]
fn a_roomful_thrown_from_wall_to_wall_stays_in_the_room_and_apart() {
    let walls = [
        (Vec2::new(-4.2, 0.0), Vec2::new(0.4, 7.8)),
        (Vec2::new(4.2, 0.0), Vec2::new(0.4, 7.8)),
        (Vec2::new(0.0, -3.7), Vec2::new(8.8, 0.4)),
        (Vec2::new(0.0, 3.7), Vec2::new(8.8, 0.4)),
    ];
    let sizes = [
        Vec2::new(1.8, 0.7),
        Vec2::new(0.5, 0.5),
        Vec2::new(0.9, 0.9),
        Vec2::new(0.7, 1.4),
    ];
    let mut loose = Vec::new();
    for row in 0..3 {
        for column in 0..4 {
            let middle = Vec2::new(-3.0 + column as f64 * 2.0, -2.2 + row as f64 * 2.2);
            loose.push((middle, sizes[(row + column) % sizes.len()]));
        }
    }
    let layout = furnished(&loose, &walls);
    // Down by the bow, over to port, by the stern, to starboard: each held four seconds.
    let leans = [[30.0, 0.0], [0.0, 30.0], [-30.0, 0.0], [0.0, -30.0]];
    let mut rows = Vec::new();
    for (at, lean) in leans.iter().enumerate() {
        let from = at as f64 * 6.0;
        rows.push([from, 0.0, lean[0], lean[1]]);
        rows.push([from + 4.0, 0.0, lean[0], lean[1]]);
    }
    rows.push([sims::HELD, 0.0, 0.0, 0.0]);
    let mut sim = sims::sim(1, Some(sims::scenario_of(&rows, 0.0)), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let room: Vec<Rect2> = walls
        .iter()
        .map(|&(middle, size)| Rect2::new(middle - size * 0.5, size))
        .collect();
    let mut furthest: f64 = 0.0;
    for _ in 0..Ticks::from_seconds(26.0) {
        sims::step_ticks(&mut sim, 1);
        for prop in 0..loose.len() {
            let stood = stands(&sim, prop);
            assert_eq!(sim.state.props[prop].body, PropBody::Grounded);
            for wall in &room {
                let deep = into(stood, *wall);
                assert!(deep < 0.03, "{prop} in her wall by {deep}");
            }
            for other in prop + 1..loose.len() {
                let deep = into(stood, stands(&sim, other));
                assert!(deep < 0.05, "{prop} in {other} by {deep}");
            }
            let from = sim.config.ship.props[prop].pos;
            let moved = sim.state.props[prop].pos - from;
            furthest = SimMath::max(furthest, moved.length());
        }
    }
    assert!(furthest > 2.0, "they were thrown about: {furthest}");
}

/// A stair up to a roof whose edge stands on a wall, as her deckhouses' do, and a box on it.
fn staired(half: Vec2) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.platforms.push(ShipPlatform {
        name: "roof".into(),
        area: Rect2::from_xywh(2.8, -3.0, 10.0, 6.0),
        height: 2.3,
        ..ShipPlatform::default()
    });
    layout.ramps.push(ShipRamp {
        area: Rect2::from_xywh(0.0, -0.55, 2.8, 1.1),
        axis: RampAxis::X,
        start_height: 0.0,
        end_height: 2.3,
        ..ShipRamp::default()
    });
    layout.blockers.push(ShipBlocker {
        area: Rect2::from_xywh(2.8, -3.0, 0.2, 6.0),
        bottom: 0.0,
        top: 2.3,
        ..ShipBlocker::default()
    });
    layout.props.push(ShipProp {
        kinds: Some(Arc::new(PropKinds::new(&matches::root()))),
        kind: ShipLayout::FURNITURE.to_string(),
        pos: Vec3::new(1.2, 2.3 * 1.2 / 2.8, 0.0),
        radius: 0.05,
        half,
        height: 0.49,
        mass: 30.0,
        grip_angle_deg: 60.0,
        friction: 8.0,
        ..ShipProp::default()
    });
    layout
}

/// It met the wall under the roof by its near end, a stride lower than the wall's top.
#[test]
fn a_long_box_is_pushed_up_a_stair_onto_the_deck_at_its_head() {
    for half in [Vec2::new(0.55, 0.19), Vec2::new(0.19, 0.19)] {
        let mut sim = sims::sim(1, None, Some(staired(half)));
        sims::place(&mut sim, 0, Vec3::new(-1.0, 0.0, 0.0), 0.0);
        let walk = sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN);
        sims::step_frame(&mut sim, walk, Ticks::from_seconds(2.0));
        let (seat, prop) = (&sim.state.seats[0], &sim.state.props[0]);
        assert!(
            prop.pos.x > 4.0 && (prop.pos.y - 2.3).abs() < 1e-6,
            "{half:?}: the box at {:?}, the seat at {:?}",
            prop.pos,
            seat.pos
        );
    }
}

fn crated(prop: ShipProp, roof: bool) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    if roof {
        layout.platforms.push(ShipPlatform {
            name: "roof".into(),
            area: Rect2::from_xywh(0.0, -3.0, 10.0, 6.0),
            height: 1.8,
            ..ShipPlatform::default()
        });
    }

    layout.props.push(ShipProp {
        kinds: Some(Arc::new(PropKinds::new(&matches::root()))),
        height: 0.8,
        mass: 200.0,
        grip_angle_deg: 8.0,
        friction: 2.5,
        ..prop
    });
    layout
}

/// A flat foot met the crate's side whole a tick after leaving its top: 0.3 m in that tick.
#[test]
fn a_seat_walks_off_a_crates_top_and_is_pushed_from_it_by_no_stride() {
    let crate_ = ShipProp {
        kind: "cargo".into(),
        radius: 0.45,
        ..ShipProp::default()
    };
    let mut sim = sims::sim(1, None, Some(crated(crate_, false)));
    sims::step(&mut sim, None, 1);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.8, 0.0), 0.0);
    let walk = sims::frame(0, Vec2::new(0.4, 0.0), 0, f64::NAN);
    let mut before = sim.state.seats[0].pos;
    for tick in 0..45 {
        sims::step_frame(&mut sim, walk, 1);
        let seat = &sim.state.seats[0];
        let gone = Vec2::new(seat.pos.x - before.x, seat.pos.z - before.z).length();
        let owed = Vec2::new(seat.vel.x, seat.vel.z).length() * Ticks::SECONDS_PER_TICK;
        assert!(
            gone < owed + 0.12,
            "tick {tick}: {gone} m where {owed} is its own, at {:?}",
            seat.pos
        );
        before = seat.pos;
    }

    let seat = &sim.state.seats[0];
    assert!(seat.pos.x > 0.85 && seat.pos.y == 0.0, "{:?}", seat.pos);
}

/// A metre's fall ends a rounding under 0.8: over the crate a tick later, it fell into it.
#[test]
fn a_seat_falling_to_a_crates_top_as_it_comes_over_it_lands_on_it() {
    for step in 0..80 {
        let east = -1.2 - 0.01 * f64::from(step);
        let crate_ = ShipProp {
            kind: ShipLayout::FURNITURE.to_string(),
            pos: Vec3::new(east - 0.65, 0.0, 0.0),
            radius: 0.05,
            half: Vec2::new(0.6, 0.6),
            ..ShipProp::default()
        };
        let mut sim = sims::sim(1, None, Some(crated(crate_, true)));
        sims::place(&mut sim, 0, Vec3::new(1.0, 1.8, 0.0), 180.0);
        let walk = sims::frame(0, Vec2::new(-1.0, 0.0), 0, f64::NAN);
        for tick in 0..40 {
            sims::step_frame(&mut sim, walk, 1);
            let (seat, middle) = (&sim.state.seats[0], sim.state.props[0].pos.x);
            let over = (seat.pos.x - middle).abs() < 0.55;
            assert!(
                !(over && seat.pos.y < 0.8 - 1e-3),
                "its edge at {east}, tick {tick}: in the crate at {:?}",
                seat.pos
            );
        }
    }
}

/// The stair rose over where its feet were before it landed; fallen under it, it was put back.
#[test]
fn a_seat_falling_onto_a_stair_that_rises_before_it_lands_on_it() {
    for step in 0..70 {
        let edge = -1.6 + 0.02 * f64::from(step);
        let mut layout = staired(Vec2::new(0.19, 0.19));
        layout.props.clear();
        layout.platforms.push(ShipPlatform {
            name: "ledge".into(),
            area: Rect2::from_xywh(-6.0, -3.0, 6.0 + edge, 6.0),
            height: 1.5,
            ..ShipPlatform::default()
        });
        let mut sim = sims::sim(1, None, Some(layout));
        sims::place(&mut sim, 0, Vec3::new(edge - 1.5, 1.5, 0.0), 0.0);
        let run = sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN);
        let mut before = sim.state.seats[0].pos;
        for tick in 0..40 {
            sims::step_frame(&mut sim, run, 1);
            let seat = &sim.state.seats[0];
            let gone = Vec2::new(seat.pos.x - before.x, seat.pos.z - before.z);
            let own = Vec2::new(seat.vel.x, seat.vel.z) * Ticks::SECONDS_PER_TICK;
            assert!(
                (gone - own).length() < 0.2,
                "the ledge to {edge}, tick {tick}: {gone:?} where {own:?} is its own, at {:?}",
                seat.pos
            );
            before = seat.pos;
        }
    }
}

/// Stopped by the deck at the stair's head the tick it lands, it fell through the steps (ADR 0598).
#[test]
fn a_seat_thrown_up_a_stair_at_the_deck_over_it_lands_on_the_stair() {
    let (foot, head) = (Vec3::new(-10.4, -2.5, -2.55), Vec3::new(-7.4, 0.0, -2.55));
    let tread = |x: f64| foot.y + (x - foot.x) * (head.y - foot.y) / (head.x - foot.x);
    for step in 0..60 {
        let x = -8.4 + 0.01 * f64::from(step);
        let from = Vec3::new(x, tread(x) + 0.01, foot.z);
        let mut sim = sims::sim(1, None, Some(deck::layout("barque")));
        sims::fly(&mut sim, 0, from, Vec3::new(7.8, -4.66, 0.0));
        for tick in 0..10 {
            sims::step_ticks(&mut sim, 1);
            let at = sim.state.seats[0].pos;
            assert!(
                at.x < foot.x || at.x > head.x || at.y > tread(at.x) - 1e-3,
                "thrown from {:.2}, tick {tick}: under the steps at {at:.2?}",
                from.x
            );
        }
    }
}

/// Hung a head over the deck below, it let a body low on the stair lean out under it.
#[test]
fn a_stairs_rail_holds_a_seat_on_the_stair_from_its_first_panel_and_throws_it_nowhere() {
    for step in 0..13 {
        let from = -0.4 + 0.05 * f64::from(step);
        let mut layout = staired(Vec2::new(0.19, 0.19));
        layout.props.clear();
        for (start, top) in [(0.3, 2.27), (1.55, 3.3)] {
            layout.blockers.push(ShipBlocker {
                area: Rect2::from_xywh(start, 0.55, 1.25, 0.1),
                bottom: 1.71,
                top,
                ..ShipBlocker::default()
            });
        }

        let mut sim = sims::sim(1, None, Some(layout));
        sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, from), 0.0);
        let walk = sims::frame(0, Vec2::new(0.92, 0.38), 0, f64::NAN);
        let mut before = sim.state.seats[0].pos;
        for tick in 0..45 {
            sims::step_frame(&mut sim, walk, 1);
            let seat = &sim.state.seats[0];
            let gone = Vec2::new(seat.pos.x - before.x, seat.pos.z - before.z);
            let own = Vec2::new(seat.vel.x, seat.vel.z) * Ticks::SECONDS_PER_TICK;
            assert!(
                (gone - own).length() < 0.2,
                "from z {from}, tick {tick}: {gone:?} where {own:?} is its own, at {:?}",
                seat.pos
            );
            before = seat.pos;
        }

        let seat = &sim.state.seats[0];
        assert!(
            seat.pos.y > 2.0,
            "from z {from}: not up the stair, at {:?}",
            seat.pos
        );
    }
}

/// Under the gallery's edge at the stair's foot, its head came up into it and it was thrown clear.
#[test]
fn a_decks_edge_along_a_stair_turns_a_climbing_seat_out_from_under_it_and_throws_it_nowhere() {
    for step in 0..6 {
        let from = 0.55 - 0.4 + 0.06 * f64::from(step);
        let mut layout = staired(Vec2::new(0.19, 0.19));
        layout.props.clear();
        layout.platforms.push(ShipPlatform {
            name: "gallery".into(),
            area: Rect2::from_xywh(-3.0, 0.55, 5.8, 3.0),
            height: 2.3,
            ..ShipPlatform::default()
        });
        let mut sim = sims::sim(1, None, Some(layout));
        sims::place(&mut sim, 0, Vec3::new(-0.5, 0.0, from), 0.0);
        let walk = sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN);
        let mut before = sim.state.seats[0].pos;
        for tick in 0..40 {
            sims::step_frame(&mut sim, walk, 1);
            let seat = &sim.state.seats[0];
            let gone = Vec2::new(seat.pos.x - before.x, seat.pos.z - before.z);
            let own = Vec2::new(seat.vel.x, seat.vel.z) * Ticks::SECONDS_PER_TICK;
            assert!(
                (gone - own).length() < 0.12,
                "from z {from}, tick {tick}: {gone:?} where {own:?} is its own, at {:?}",
                seat.pos
            );
            before = seat.pos;
        }

        let seat = &sim.state.seats[0];
        assert!(
            seat.pos.y > 2.0 && seat.pos.z < 0.55 - 0.35,
            "from z {from}: not up the stair clear of the gallery, at {:?}",
            seat.pos
        );
    }
}

/// A wall across the deck at x 2; seat 1 stands 0.7 m short of it with seat 0 behind.
fn walled() -> ShipLayout {
    let mut layout = furnished(&[], &[(Vec2::new(2.25, 0.0), Vec2::new(0.5, 6.0))]);
    layout.props.clear();
    layout
}

/// Seat 0 shoves seat 1 at the wall; the events of the 20 ticks after.
fn shoved_at_the_wall(slam_speed: f64) -> Vec<sim::sim_event::SimEvent> {
    let gap = (deck::rules().body_radius * 2.0) + 0.3;
    let mut made = sims::config(2, None, 1, Some(walled()));
    let mut rules = (*made.rules).clone();
    rules.slam_speed = slam_speed;
    made.rules = Arc::new(rules);
    let mut sim = MatchSim::create(&Arc::new(made));
    sims::place(&mut sim, 0, Vec3::new(0.9 - gap, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.9, 0.0, 0.0), 0.0);
    let shove = sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN);
    let idle = sims::frame(0, Vec2::ZERO, 0, f64::NAN);
    let mut events = sims::step_frame(&mut sim, shove, 1);
    events.extend(sims::step_frame(&mut sim, idle, 20));
    assert!(!sims::of(&events, EventKind::ShoveLanded).is_empty());
    events
}

#[test]
fn a_seat_shoved_into_a_wall_is_told_as_slammed_and_one_that_walks_into_it_is_not() {
    let events = shoved_at_the_wall(deck::rules().slam_speed);
    let slams = sims::of(&events, EventKind::Slammed);
    assert_eq!(slams.len(), 1, "once, as it meets the wall");
    assert_eq!(slams[0].seat, 1);

    let mut sim = sims::sim(1, None, Some(walled()));
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
    let walk = sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN);
    let events = sims::step_frame(&mut sim, walk, 30);
    assert!(sim.state.seats[0].pos.x > 1.5, "it reached the wall");
    assert!(sims::of(&events, EventKind::Slammed).is_empty());
}

#[test]
fn under_the_references_rules_no_seat_is_told_as_slammed() {
    let events = shoved_at_the_wall(0.0);
    assert!(sims::of(&events, EventKind::Slammed).is_empty());
}

/// A seat against a hatch, or `run` back from it at a walk, jumps at it: where it is 1 s on.
fn jumped_at_a_hatch(top: f64, run: f64, mount_control: f64) -> Vec3 {
    let mut layout = deck::layout("flat_deck");
    layout.blockers.push(ShipBlocker {
        area: Rect2::from_xywh(1.0, -1.0, 4.0, 2.0),
        top,
        ..ShipBlocker::default()
    });
    let mut made = sims::config(1, None, 1, Some(layout));
    let mut rules = (*made.rules).clone();
    rules.mount_control = mount_control;
    made.rules = Arc::new(rules);
    let mut sim = MatchSim::create(&Arc::new(made));
    let radius = deck::rules().body_radius;
    sims::place(&mut sim, 0, Vec3::new(1.0 - radius - run, 0.0, 0.0), 0.0);
    let on = Vec2::new(1.0, 0.0);
    let walk = SimMath::ceil_to_int(run / deck::rules().walk_speed * Ticks::RATE as f64);
    sims::step_frame(&mut sim, sims::frame(0, on, 0, f64::NAN), walk + 3);
    sims::step_frame(&mut sim, sims::frame(0, on, InputFrame::JUMP, f64::NAN), 1);
    sims::step_frame(&mut sim, sims::frame(0, on, 0, f64::NAN), Ticks::RATE);
    sim.state.seats[0].pos
}

#[test]
fn a_seat_jumping_at_a_hatch_lands_on_it() {
    let ours = deck::rules().mount_control;
    assert!(ours > deck::rules().air_control);
    for (top, run) in [(0.8, 0.0), (0.6, 0.0), (0.8, 1.5)] {
        let at = jumped_at_a_hatch(top, run, ours);
        assert!(
            (at.y - top).abs() < 1e-6 && at.x > 1.0,
            "a hatch {top} m high, from {run} m back: at {at:?}"
        );
    }
}

#[test]
fn under_the_references_rules_a_seat_jumping_at_a_hatch_falls_back_beside_it() {
    for (top, run) in [(0.8, 0.0), (0.6, 0.0), (0.8, 1.5)] {
        let at = jumped_at_a_hatch(top, run, 0.0);
        assert_eq!(
            at.y, 0.0,
            "a hatch {top} m high, from {run} m back: at {at:?}"
        );
    }
}

#[test]
fn a_seat_jumping_on_an_open_deck_steers_as_in_the_air() {
    let flown = |mount_control: f64| {
        let mut made = sims::config(1, None, 1, None);
        let mut rules = (*made.rules).clone();
        rules.mount_control = mount_control;
        made.rules = Arc::new(rules);
        let mut sim = MatchSim::create(&Arc::new(made));
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::ZERO, InputFrame::JUMP, f64::NAN),
            1,
        );
        sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN),
            Ticks::RATE,
        );
        sim.state.seats[0].pos
    };
    assert_eq!(flown(deck::rules().mount_control), flown(0.0));
}

/// Seat 0 shoves once at a prop 0.8 m before it on a bare deck; the match a second on.
fn shoved_once(prop: ShipProp, fall_over_speed: f64) -> MatchSim {
    let mut layout = deck::layout("flat_deck");
    layout.props.push(prop);
    let mut sim = sims::sim_with(layout, |rules| rules.fall_over_speed = fall_over_speed);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
    let shove = sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN);
    sims::step_frame(&mut sim, shove, 1);
    let idle = sims::frame(0, Vec2::ZERO, 0, f64::NAN);
    sims::step_frame(&mut sim, idle, Ticks::from_seconds(1.0));
    sim
}

#[test]
fn a_shoved_chair_falls_over_the_way_it_is_sent_and_lies_low() {
    let chair = sims::chair(Vec3::new(0.8, 0.0, 0.0), 0.0);
    let (tall, lying) = (chair.height, chair.lying(0));
    assert!(
        lying > 0.0 && lying < tall,
        "a chair lies lower: {lying} of {tall}"
    );
    let sim = shoved_once(chair, deck::rules().fall_over_speed);
    let fallen = &sim.state.props[0];
    assert_eq!(fallen.fell, 1, "toward her x, the way the shove went");
    assert!(fallen.fell_at >= 0 && fallen.fell_at < Ticks::from_seconds(0.5));
    assert!(fallen.pos.x > 1.0, "and it was sent: {}", fallen.pos.x);
    let surfaces = sim.surfaces.borrow();
    let top = surfaces.stands.top(0);
    assert!(
        (top - lying).abs() < 1e-9,
        "it stands as high as it lies: {top}"
    );
    // Half its height along the way it fell, its own width across.
    let (x, z) = (fallen.pos.x, fallen.pos.z);
    assert!(surfaces.stands.covers(0, x + 0.44, z) && !surfaces.stands.covers(0, x + 0.46, z));
    assert!(surfaces.stands.covers(0, x, z + 0.24) && !surfaces.stands.covers(0, x, z + 0.26));
}

/// Seat 0 at `seat_x` shoves the chair at `chair_x` once, a second played after.
fn shoved_from_beside(layout: ShipLayout, seat_x: f64, chair_x: f64, falls: bool) -> MatchSim {
    let mut layout = layout;
    layout
        .props
        .push(sims::chair(Vec3::new(chair_x, 0.0, 0.0), 0.0));
    let mut sim = sims::sim_with(layout, |rules| {
        if !falls {
            rules.fall_over_speed = 0.0;
        }
    });
    sims::place(&mut sim, 0, Vec3::new(seat_x, 0.0, 0.0), 0.0);
    let shove = sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN);
    sims::step_frame(&mut sim, shove, 1);
    let idle = sims::frame(0, Vec2::ZERO, 0, f64::NAN);
    sims::step_frame(&mut sim, idle, Ticks::from_seconds(1.0));
    sim
}

#[test]
fn a_chair_shoved_from_against_it_goes_over_about_its_feet_and_moves_the_seat_nowhere() {
    let touching = deck::rules().body_radius + 0.25 + 0.01;
    let fell = shoved_from_beside(deck::layout("flat_deck"), 0.0, touching, true);
    let stood = shoved_from_beside(deck::layout("flat_deck"), 0.0, touching, false);
    assert_eq!(
        (fell.state.props[0].fell, stood.state.props[0].fell),
        (1, 0)
    );
    assert_eq!(
        fell.state.seats[0].pos, stood.state.seats[0].pos,
        "the box it lies in was laid into the seat"
    );
}

#[test]
fn a_chair_shoved_where_it_could_lie_only_into_her_wall_or_the_seat_stands() {
    let sim = shoved_from_beside(walled(), 0.9, 1.65, true);
    let chair = &sim.state.props[0];
    assert!((chair.pos.x - 1.65).abs() > 0.05, "sent: {}", chair.pos.x);
    assert_eq!(chair.fell, 0, "and held up between her wall and the seat");
}

/// A chair on the flat deck as the sea rises 0.9 m over it in 9 s: it and the tick it floated.
fn lifted(fall_over_speed: f64) -> (sim::prop_state::PropState, i32, f64) {
    let mut layout = deck::layout("flat_deck");
    layout
        .props
        .push(sims::chair(Vec3::new(-8.0, 0.0, 0.0), 0.0));
    let mut config = sims::config(1, Some(rising(0.9, 9.0)), 1, Some(layout));
    let mut rules = (*config.rules).clone();
    rules.fall_over_speed = fall_over_speed;
    config.rules = Arc::new(rules);
    let mut sim = MatchSim::create(&Arc::new(config));
    let mut floated = -1;
    for _ in 0..Ticks::from_seconds(9.0) {
        sims::step_ticks(&mut sim, 1);
        if floated < 0 && sim.state.props[0].body == PropBody::Floating {
            floated = sim.state.tick - 1;
        }
    }
    let chair = sim.state.props[0].clone();
    let water = sim
        .schedule
        .pose_at(sim.state.tick - 1)
        .water_height(chair.pos);
    (chair, floated, water)
}

#[test]
fn a_chair_the_water_lifts_lies_over_and_floats_awash() {
    let (chair, floated, water) = lifted(deck::rules().fall_over_speed);
    assert_eq!(chair.body, PropBody::Floating, "afloat");
    assert!(chair.fell != 0, "afloat it lies");
    assert_eq!(chair.fell_at, floated, "from the tick the water lifted it");
    let lying = sims::chair(Vec3::ZERO, 0.0).laid(chair.fell).1;
    let over = chair.pos.y + lying - water;
    assert!(over > 0.0 && over < 0.15, "awash, its side {over} m out");

    let (stood, ..) = lifted(0.0);
    assert_eq!(
        stood.fell, 0,
        "under the reference's rules it floats upright"
    );
}

#[test]
fn a_seat_walking_into_a_chair_pushes_it_and_it_stands() {
    let mut layout = deck::layout("flat_deck");
    layout
        .props
        .push(sims::chair(Vec3::new(1.5, 0.0, 0.0), 0.0));
    let mut sim = sims::sim_with(layout, |_| {});
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
    let walk = sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN);
    sims::step_frame(&mut sim, walk, Ticks::from_seconds(1.0));
    assert!(sim.state.props[0].pos.x > 2.0, "pushed along");
    assert_eq!(sim.state.props[0].fell, 0);
}

#[test]
fn a_shoved_table_is_too_squat_to_fall_over() {
    let table = sims::table(Vec3::new(1.0, 0.0, 0.0));
    assert_eq!((table.lying(0), table.lying(1)), (0.0, 0.0));
    let sim = shoved_once(table, deck::rules().fall_over_speed);
    assert!(sim.state.props[0].pos.x > 1.2, "sent all the same");
    assert_eq!(sim.state.props[0].fell, 0);
}

#[test]
fn under_the_references_rules_a_shoved_chair_stands() {
    let sim = shoved_once(sims::chair(Vec3::new(0.8, 0.0, 0.0), 0.0), 0.0);
    assert_eq!(sim.state.props[0].fell, 0);
    assert!(sim.state.props[0].pos.x > 1.0, "sent all the same");
}

#[test]
fn a_stack_of_luggage_falls_over_its_narrow_way_only() {
    let kinds = Arc::new(PropKinds::new(&matches::root()));
    let luggage = ShipProp {
        kinds: Some(Arc::clone(&kinds)),
        kind: "luggage".into(),
        pos: Vec3::new(0.0, 0.0, 0.9),
        radius: 0.05,
        half: Vec2::new(0.45, 0.2),
        height: 0.92,
        mass: 40.0,
        grip_angle_deg: 20.0,
        friction: 6.5,
        ..ShipProp::default()
    };
    assert_eq!(
        luggage.lying(0),
        0.0,
        "a metre wide along her x: too squat that way"
    );
    assert!((luggage.lying(1) - 0.5).abs() < 1e-9);
    let (half, height) = luggage.laid(3);
    assert!((half - Vec2::new(0.45, 0.41)).length() < 1e-9 && (height - 0.5).abs() < 1e-9);
    // Shoved along her x, the way it cannot fall; turned a quarter, the way it can.
    let mut along = luggage;
    along.pos = Vec3::new(1.2, 0.0, 0.0);
    let mut across = along.clone();
    (across.half, across.pos.x) = (Vec2::new(0.2, 0.45), 0.9);
    let speed = deck::rules().fall_over_speed;
    assert_eq!(shoved_once(along, speed).state.props[0].fell, 0);
    assert_eq!(shoved_once(across, speed).state.props[0].fell, 1);
}

/// A chair and a table on a bare deck she trims so far and holds; the two props 3 s on.
fn on_a_trimmed_deck(degrees: f64) -> MatchSim {
    let mut layout = deck::layout("flat_deck");
    layout
        .props
        .push(sims::chair(Vec3::new(0.0, 0.0, 0.0), 0.0));
    layout.props.push(sims::table(Vec3::new(0.0, 0.0, 2.0)));
    let mut sim = sims::sim(1, Some(trimmed(degrees)), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -3.0), 0.0);
    sims::step_ticks(&mut sim, Ticks::from_seconds(3.0));
    sim
}

#[test]
fn a_chair_falls_downhill_once_her_slope_is_past_what_its_width_holds() {
    // 0.5 m wide and 0.9 high: it holds to 29 degrees, and slides from 20.
    let slid = on_a_trimmed_deck(25.0);
    let chair = &slid.state.props[0];
    assert!(chair.pos.x.abs() > 0.5, "it slid: {}", chair.pos.x);
    let afloat = chair.body == PropBody::Floating;
    assert!(
        chair.fell == 0 || afloat,
        "and stood till the sea lifted it"
    );

    let steep = on_a_trimmed_deck(36.0);
    let chair = &steep.state.props[0];
    let downhill = if chair.pos.x > 0.0 { 1 } else { 2 };
    assert_eq!(chair.fell, downhill, "over the way it slides");
    assert!(
        chair.fell_at < Ticks::from_seconds(0.5),
        "as soon as she is so steep"
    );
    assert_eq!(steep.state.props[1].fell, 0, "her table is too squat");
}

#[test]
fn chairs_going_over_among_chairs_at_rest_continue_exactly_from_a_snapshot() {
    // Nine chairs 5 cm apart: one lying is longer than the gap, so it wakes what rests by it.
    let mut layout = deck::layout("flat_deck");
    for at in 0..9 {
        let (row, column) = (f64::from(at / 3), f64::from(at % 3));
        let stood = Vec3::new(column * 0.55, 0.0, row * 0.55);
        let mut chair = sims::chair(stood, 0.0);
        // Gripping past the slope it goes over at: it rests until it does.
        chair.grip_angle_deg = 60.0;
        layout.props.push(chair);
    }
    let rows = [
        [0.0, 0.0, 0.0, 0.0],
        [4.0, 0.0, 40.0, 0.0],
        [sims::HELD, 0.0, 40.0, 0.0],
    ];
    let config = Arc::new(sims::config(
        1,
        Some(sims::scenario_of(&rows, 0.0)),
        1,
        Some(layout),
    ));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -4.0), 0.0);
    let mut played = vec![sim.snapshot()];
    for _ in 0..Ticks::from_seconds(6.0) {
        sims::step_ticks(&mut sim, 1);
        played.push(sim.snapshot());
    }
    let fell: Vec<i32> = sim.state.props.iter().map(|prop| prop.fell_at).collect();
    assert!(
        fell.iter().all(|&at| at > 0),
        "every chair went over: {fell:?}"
    );
    let (first, last) = (*fell.iter().min().unwrap(), *fell.iter().max().unwrap());
    assert!(last > first, "one after another: {fell:?}");
    for start in [first - 1, first, (first + last) / 2, last] {
        let mut resumed = MatchSim::from_snapshot(&played[start as usize], &config);
        for tick in start as usize..(start as usize + 45).min(played.len() - 1) {
            sims::step_ticks(&mut resumed, 1);
            let same = common::snapshots::same(&resumed.snapshot(), &played[tick + 1]);
            assert!(same, "from {start}, tick {}", tick + 1);
        }
    }
}
