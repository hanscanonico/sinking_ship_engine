//! Moving water moves things (Currents): a wader is swept off once depth × speed hits topple_hv.

use crate::common;

use common::{deck, matches, sims, sinking};
use sim::brawl_rules::BrawlRules;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::ship_prop::ShipProp;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_schedule::{SinkSchedule, SinkScheduleHooks};
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::FloodCell;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A rule's field, what sets it wrong, the problem told.
type Spoiled = (&'static str, fn(&mut BrawlRules), &'static str);

#[test]
fn the_rules_reject_a_negative_reach_share_or_topple_limit() {
    let rules = matches::rules();
    assert!(rules.problems().is_empty(), "the shipped numbers hold");
    let checks: [Spoiled; 5] = [
        (
            "current_reach",
            |bad| bad.current_reach = -1.0,
            "brawl rules: current_reach must be positive",
        ),
        (
            "current_wade_share",
            |bad| bad.current_wade_share = -1.0,
            "brawl rules: current_wade_share must be within 0…1",
        ),
        (
            "topple_hv",
            |bad| bad.topple_hv = -1.0,
            "brawl rules: topple_hv must be positive",
        ),
        (
            "current_least",
            |bad| bad.current_least = -1.0,
            "brawl rules: current_least must not be negative",
        ),
        (
            "current_least_flow",
            |bad| bad.current_least_flow = -1.0,
            "brawl rules: current_least_flow must not be negative",
        ),
    ];
    for (field, set, problem) in checks {
        let mut bad = rules.clone();
        set(&mut bad);
        assert_eq!(bad.problems(), vec![problem.to_string()], "{field}");
    }
}

/// Metres.
const DOOR_WIDE: f64 = 1.0;
const DOOR_TALL: f64 = 2.0;

/// A calm deck's poses (`base`) with set water levels (world heights) and flows.
struct Flowing {
    base: SinkSchedule,
    cells: Arc<CellMap>,
    levels: Vec<f64>,
    names: Vec<String>,
    flows: Vec<f64>,
}

impl SinkScheduleHooks for Flowing {
    fn posed(&self, _schedule: &SinkSchedule, tick: i32) -> Option<ShipPose> {
        let mut pose = self.base.posed(tick);
        pose.cells = Some(Arc::clone(&self.cells));
        pose.levels = self.levels.clone();
        pose.passages = self.names.clone();
        pose.flows = self.flows.clone();
        Some(pose)
    }
}

fn cell(cell_name: &str, low: Vec3, high: Vec3) -> FloodCell {
    FloodCell {
        name: cell_name.to_string(),
        low,
        high,
        ..FloodCell::default()
    }
}

fn opening(
    opening_name: &str,
    kind: OpeningKind,
    joins: &[&str],
    centre: Vec3,
    size: Vec3,
) -> ShipOpening {
    ShipOpening {
        name: opening_name.to_string(),
        kind,
        joins: joins.iter().map(|join| join.to_string()).collect(),
        centre,
        size,
        ..ShipOpening::default()
    }
}

/// Its door "to the sky" lies under the sea here, as her decks' do in the plunge.
fn structure() -> ShipStructure {
    let mut made = ShipStructure::default();
    made.cells = vec![
        cell("aft", Vec3::new(-15.0, 0.0, -4.0), Vec3::new(0.0, 3.0, 4.0)),
        cell("fore", Vec3::new(0.0, 0.0, -4.0), Vec3::new(15.0, 3.0, 4.0)),
        cell(
            "hold",
            Vec3::new(-15.0, -6.0, -4.0),
            Vec3::new(0.0, 0.0, 4.0),
        ),
    ];
    made.openings = vec![
        opening(
            "door",
            OpeningKind::Door,
            &["aft", "fore"],
            Vec3::new(0.0, DOOR_TALL * 0.5, 0.0),
            Vec3::new(0.0, DOOR_TALL, DOOR_WIDE),
        ),
        opening(
            "gash",
            OpeningKind::Gash,
            &["hold", ShipOpening::SEA],
            Vec3::new(-5.0, -4.0, -4.0),
            Vec3::new(2.0, 1.0, 0.0),
        ),
        opening(
            "sky_door",
            OpeningKind::Door,
            &["hold", ShipOpening::SKY],
            Vec3::new(-5.0, -4.0, 4.0),
            Vec3::new(2.0, 1.0, 0.0),
        ),
        opening(
            "stair",
            OpeningKind::Stairwell,
            &["hold", "aft"],
            Vec3::new(-8.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 2.0),
        ),
    ];
    made
}

/// Depths over floors (aft, fore, hold); flows through door, gash and sky in m³/s.
fn flow_sim(
    seats: i32,
    depths: Vec3,
    door: f64,
    gash: f64,
    props: Vec<ShipProp>,
    sky: f64,
) -> MatchSim {
    flowing_sim(seats, depths, vec![door, gash, sky, 0.0], props)
}

/// Flows through door, gash, sky and stair in m³/s.
fn flowing_sim(seats: i32, depths: Vec3, flows: Vec<f64>, props: Vec<ShipProp>) -> MatchSim {
    let layout = if props.is_empty() {
        deck::layout("flat_deck")
    } else {
        deck::crated(props, None)
    };
    flowing_in(layout, seats, depths, flows)
}

fn flowing_in(mut layout: ShipLayout, seats: i32, depths: Vec3, flows: Vec<f64>) -> MatchSim {
    let built = Arc::new(structure());
    layout.structure = Some(Arc::clone(&built));
    let deck = layout.freeboard;
    let levels = vec![deck + depths.x, deck + depths.y, deck - 6.0 + depths.z];
    let config = sims::config(seats, Some(sinking::calm()), 1, Some(layout));
    let made = config.schedule_as(Arc::new(
        move |scenario, freeboard, stream, structure, sea, chosen, data_root| {
            let schedule = || {
                SinkSchedule::new(
                    Arc::clone(scenario),
                    freeboard,
                    stream.cloned(),
                    structure.cloned(),
                    sea.cloned(),
                    chosen.cloned(),
                    data_root.map(str::to_string),
                )
            };
            schedule().with_hooks(Arc::new(Flowing {
                base: schedule(),
                cells: Arc::new(CellMap::new(Arc::clone(&built))),
                levels: levels.clone(),
                names: ["door", "gash", "sky_door", "stair"]
                    .map(String::from)
                    .into(),
                flows: flows.clone(),
            }))
        },
    ));
    assert!(made.is_some(), "the schedule made as asked");
    MatchSim::create(&Arc::new(config))
}

fn idle(seat: i32) -> sim::input_frame::InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

/// x/z after a second of pressing nothing.
fn drift(sim: &mut MatchSim, seat: i32) -> Vec2 {
    sims::step_frame(sim, idle(seat), Ticks::RATE);
    let player = &sim.state.seats[seat as usize];
    Vec2::new(player.pos.x, player.pos.z).held()
}

/// On her deck where the water is shallower than a swimmer floats.
fn swim(sim: &mut MatchSim, seat: i32, pos: Vec3) {
    sims::swim(sim, seat, pos, 0.0);
    let player = &mut sim.state.seats[seat as usize];
    player.pos = player.pos.with_y(SimMath::max(player.pos.y, pos.y)).held();
}

fn entered_water(events: &[SimEvent], seat: i32) -> bool {
    events
        .iter()
        .any(|event| event.kind == EventKind::EnteredWater && event.seat == seat)
}

#[test]
fn an_idle_swimmer_upstream_of_a_doorway_drifts_toward_it_faster_nearer() {
    let depths = Vec3::new(1.2, 0.6, 0.0);
    let mut far = flow_sim(1, depths, 2.4, 0.0, Vec::new(), 0.0);
    swim(&mut far, 0, Vec3::new(-3.0, 0.0, 0.0));
    let mut near = flow_sim(1, depths, 2.4, 0.0, Vec::new(), 0.0);
    swim(&mut near, 0, Vec3::new(-1.5, 0.0, 0.0));
    let mut still = flow_sim(1, depths, 0.0, 0.0, Vec::new(), 0.0);
    swim(&mut still, 0, Vec3::new(-1.5, 0.0, 0.0));
    let went_far = (drift(&mut far, 0) - Vec2::new(-3.0, 0.0)).held();
    let went_near = (drift(&mut near, 0) - Vec2::new(-1.5, 0.0)).held();
    assert_eq!(far.state.seats[0].body, PlayerBody::Swimming);
    assert!(went_far.x > 0.1, "drawn toward the doorway");
    sims::within(went_far.y, 0.0, 0.001, "straight at it");
    assert!(went_near.x > went_far.x, "faster nearer");
    assert_eq!(
        drift(&mut still, 0),
        Vec2::new(-1.5, 0.0),
        "with no flow it stays put"
    );
}

#[test]
fn a_swimmer_leaves_a_stairs_hole_the_water_falls_through() {
    let depths = Vec3::new(2.4, 0.0, 1.0);
    let drains = vec![0.0, 0.0, 0.0, 16.0];
    let mut sim = flowing_sim(2, depths, drains, Vec::new());
    swim(&mut sim, 0, Vec3::new(-7.05, 0.0, 0.0));
    swim(&mut sim, 1, Vec3::new(-10.5, 0.0, 0.0));
    let away = sims::frame(0, Vec2::new(1.0, 0.0), 0, f64::NAN);
    let mut farthest = -7.05;
    for _ in 0..Ticks::RATE {
        sims::step(&mut sim, Some(&sims::frames(&[away, idle(1)])), 1);
        let x = sim.state.seats[0].pos.x;
        assert!(
            x >= farthest,
            "thrown back over its edge: {farthest} to {x}"
        );
        farthest = x;
    }
    assert!(farthest > -6.3, "held at its edge: {farthest}");
    let drawn = sim.state.seats[1].pos.x;
    assert!(drawn > -10.2, "still drawn toward it, idle: {drawn}");
}

/// Metres seat 0 is sent back in the last of `seconds` pressing along x, by `way`.
fn sent_back(sim: &mut MatchSim, way: f64, seconds: i32) -> f64 {
    let press = sims::frame(0, Vec2::new(way, 0.0), 0, f64::NAN);
    sims::step_frame(sim, press, (seconds - 1) * Ticks::RATE);
    let mut back = 0.0;
    for _ in 0..Ticks::RATE {
        let was = sim.state.seats[0].pos.x;
        sims::step_frame(sim, press, 1);
        back += SimMath::max((was - sim.state.seats[0].pos.x) * way, 0.0);
    }
    assert_eq!(sim.state.seats[0].body, PlayerBody::Swimming);
    back
}

#[test]
fn a_swimmer_pressing_at_a_jet_it_cannot_swim_up_is_held_and_not_shaken() {
    let mut sim = flow_sim(1, Vec3::new(2.4, 1.0, 0.0), 10.0, 0.0, Vec::new(), 0.0);
    swim(&mut sim, 0, Vec3::new(8.5, 0.0, 0.0));
    let back = sent_back(&mut sim, -1.0, 4);
    let x = sim.state.seats[0].pos.x;
    assert!(x > 2.0, "swum up the jet: {x}");
    assert!(back < 0.05, "thrown back at its end: {back} m");
}

#[test]
fn a_swimmer_that_cannot_leave_a_stairs_hole_is_held_at_its_edge_and_not_shaken() {
    let drains = vec![0.0, 0.0, 0.0, 60.0];
    let mut sim = flowing_sim(1, Vec3::new(2.4, 0.0, 1.0), drains, Vec::new());
    swim(&mut sim, 0, Vec3::new(-7.5, 0.0, 0.0));
    let back = sent_back(&mut sim, 1.0, 3);
    let x = sim.state.seats[0].pos.x;
    assert!((-7.3..-6.5).contains(&x), "at its edge: {x}");
    assert!(back < 0.1, "thrown back over it: {back} m");
}

#[test]
fn a_swimmer_held_by_what_lower_water_no_longer_lifts_it_over_is_not_shaken() {
    // Over its top by the water aft, not by the water fore, a step on.
    let mut layout = deck::layout("flat_deck");
    let block = |from: f64, bottom: f64, top: f64| ShipBlocker {
        shape: BlockerShape::Box,
        area: Rect2::from_xywh(from, 1.0, 2.0, 3.0),
        bottom,
        top,
        ..ShipBlocker::default()
    };
    // The second leaves no room to climb out onto the first.
    layout.blockers.push(block(0.1, 0.0, 1.95));
    layout.blockers.push(block(0.45, 2.7, 9.0));
    let mut sim = flowing_in(layout, 1, Vec3::new(2.4, 1.0, 0.0), vec![0.0; 4]);
    swim(&mut sim, 0, Vec3::new(-2.0, 0.0, 2.5));
    let back = sent_back(&mut sim, 1.0, 3);
    let x = sim.state.seats[0].pos.x;
    assert!((-0.8..0.1).contains(&x), "come up to it: {x}");
    assert!(back < 0.05, "thrown back from it: {back} m");
}

#[test]
fn a_swimmer_in_the_jet_is_carried_along_its_normal_and_one_beside_it_is_not() {
    let mut sim = flow_sim(2, Vec3::new(1.2, 0.6, 0.0), 2.4, 0.0, Vec::new(), 0.0);
    swim(&mut sim, 0, Vec3::new(2.0, 0.0, 0.0));
    swim(&mut sim, 1, Vec3::new(2.0, 0.0, 2.5));
    sims::step(
        &mut sim,
        Some(&sims::frames(&[idle(0), idle(1)])),
        Ticks::RATE,
    );
    let jet = &sim.state.seats[0];
    let beside = &sim.state.seats[1];
    assert!(
        jet.pos.x > 3.0,
        "carried away from the doorway along its normal"
    );
    sims::within(jet.pos.z, 0.0, 0.001, "along it");
    assert_eq!(
        Vec2::new(beside.pos.x, beside.pos.z).held(),
        Vec2::new(2.0, 2.5),
        "beside the jet: still"
    );
}

#[test]
fn a_swimmer_beside_a_gash_taking_water_is_drawn_toward_her_side() {
    let mut sim = flow_sim(2, Vec3::new(0.0, 0.0, 1.0), 0.0, 6.0, Vec::new(), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(-5.0, 0.0, -6.0), 0.0);
    sims::swim(&mut sim, 1, Vec3::new(-5.0, 0.0, -14.0), 0.0);
    sims::step(
        &mut sim,
        Some(&sims::frames(&[idle(0), idle(1)])),
        Ticks::RATE,
    );
    let near = &sim.state.seats[0];
    let far = &sim.state.seats[1];
    assert!(near.pos.z > -5.9, "drawn toward her side");
    sims::within(near.pos.x, -5.0, 0.01, "square to the gash");
    assert_eq!(
        Vec2::new(far.pos.x, far.pos.z).held(),
        Vec2::new(-5.0, -14.0),
        "beyond current_reach: still"
    );
}

#[test]
fn a_swimmer_beside_a_door_named_to_the_sky_under_the_sea_is_drawn_toward_it() {
    let mut sim = flow_sim(2, Vec3::new(0.0, 0.0, 1.0), 0.0, 0.0, Vec::new(), 6.0);
    sims::swim(&mut sim, 0, Vec3::new(-5.0, 0.0, 6.0), 0.0);
    sims::swim(&mut sim, 1, Vec3::new(-5.0, 0.0, 14.0), 0.0);
    sims::step(
        &mut sim,
        Some(&sims::frames(&[idle(0), idle(1)])),
        Ticks::RATE,
    );
    let near = &sim.state.seats[0];
    let far = &sim.state.seats[1];
    assert!(
        near.pos.z < 5.9,
        "the sea drawn in through her deckhouse door draws it in"
    );
    sims::within(near.pos.x, -5.0, 0.01, "square to the door");
    assert_eq!(
        Vec2::new(far.pos.x, far.pos.z).held(),
        Vec2::new(-5.0, 14.0),
        "beyond current_reach: still"
    );
}

#[test]
fn a_wader_in_shallow_flowing_water_is_pushed_downstream() {
    let mut sim = flow_sim(1, Vec3::new(0.1, 0.0, 0.0), 0.3, 0.0, Vec::new(), 0.0);
    sims::place(&mut sim, 0, Vec3::new(-2.0, 0.0, 0.0), 0.0);
    let events = sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    let wader = &sim.state.seats[0];
    assert_eq!(wader.body, PlayerBody::Grounded, "still on its feet");
    assert!(
        wader.pos.x > -1.97,
        "pushed toward the doorway the water goes through"
    );
    assert!(!entered_water(&events, 0));
}

#[test]
fn a_wader_where_depth_times_speed_reaches_the_limit_is_swept_off_its_feet() {
    let mut sim = flow_sim(1, Vec3::new(0.29, 0.0, 0.0), 2.0, 0.0, Vec::new(), 0.0);
    sims::place(&mut sim, 0, Vec3::new(-0.8, 0.0, 0.0), 0.0);
    let events = sims::step_frame(&mut sim, idle(0), 1);
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Swimming,
        "swept off its feet"
    );
    assert!(entered_water(&events, 0), "into the water, as any fall in");
    sims::step_frame(&mut sim, idle(0), 1);
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Swimming,
        "no footing where it was swept"
    );
}

#[test]
fn a_prop_afloat_drifts_with_the_current() {
    let props = || vec![deck::crate_at(Vec3::new(-2.0, 0.0, 0.0))];
    let depths = Vec3::new(0.6, 0.3, 0.0);
    let mut flowing = flow_sim(1, depths, 1.0, 0.0, props(), 0.0);
    let mut still = flow_sim(1, depths, 0.0, 0.0, props(), 0.0);
    for sim in [&mut flowing, &mut still] {
        sims::place(sim, 0, Vec3::new(10.0, 0.0, 3.0), 0.0);
        sims::step_frame(sim, idle(0), Ticks::RATE * 3);
        assert_eq!(sim.state.props[0].body, PropBody::Floating, "afloat");
    }

    let drifted = flowing.state.props[0].pos;
    let stayed = still.state.props[0].pos;
    assert!(drifted.x > stayed.x + 0.1, "carried toward the doorway");
    sims::within(drifted.z, stayed.z, 0.001, "straight at it");
}
