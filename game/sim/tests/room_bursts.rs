//! A room bursting in a match (ADR 0311): told of first, then it throws whoever stands before it.

use crate::common;

use std::sync::Arc;

use common::{matches, sims};
use sim::match_config::MatchConfig;
use sim::match_jump::MatchJump;
use sim::match_sim::MatchSim;
use sim::room_burst::RoomBurst;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::ticks::Ticks;
use sim::vec3::Vec3;

const SHIP: &str = "trawler";
const SEED: i64 = 1;

/// Her starboard side passage, stove in from the sea while she still floats.
const BURST: &str = "burst_hold_wing_s_s";

/// On the passage's floor, before the side that bursts; and across the wall, in the fish hold.
const BEFORE_IT: Vec3 = Vec3 {
    x: 1.1,
    y: -1.875,
    z: 2.85,
};
const NEXT_DOOR: Vec3 = Vec3 {
    x: 1.1,
    y: -2.2,
    z: 0.0,
};

fn config() -> Arc<MatchConfig> {
    let rules = matches::match_rules("default");
    Arc::new(MatchConfig::from_rules(&rules, SEED, 2, SHIP, None))
}

fn the_burst(config: &Arc<MatchConfig>) -> RoomBurst {
    let schedule = config.schedule();
    let found = schedule
        .bursts()
        .iter()
        .find(|burst| burst.opening.name == BURST);
    found.expect("her passage bursts").clone()
}

/// Two seats as it is about to burst, seat 1 through the wall from seat 0.
fn on_its_tick(config: &Arc<MatchConfig>, burst: &RoomBurst) -> MatchSim {
    let snapshot = MatchJump::snapshot(config, burst.at);
    let mut sim = MatchSim::from_snapshot(&snapshot, config);
    sims::place(&mut sim, 0, BEFORE_IT, 90.0);
    sims::place(&mut sim, 1, NEXT_DOOR, 90.0);
    sim
}

fn knocked(events: &[SimEvent]) -> Vec<i32> {
    let down = sims::of(events, EventKind::KnockedDown);
    down.iter().map(|event| event.seat).collect()
}

#[test]
fn it_throws_a_body_before_it_and_none_through_the_wall() {
    let config = config();
    let burst = the_burst(&config);
    let mut sim = on_its_tick(&config, &burst);
    let events = sims::step_ticks(&mut sim, 1);
    let told = sims::of(&events, EventKind::RoomBurst);
    assert_eq!(told.len(), 1, "told of on its tick");
    assert_eq!(told[0].cell, BURST);
    assert_eq!(knocked(&events), vec![0], "the one before it alone");
    let thrown = &sim.state.seats[0];
    assert!(
        sims::sent(thrown).y < -3.0,
        "off her side: {:?}",
        sims::sent(thrown)
    );
    let stagger = Ticks::from_seconds(config.rules.burst_stagger);
    assert!(thrown.stagger_ticks >= stagger - 1, "off its feet");
    assert_eq!(sim.state.seats[1].stagger_ticks, 0);
}

#[test]
fn a_brace_toward_it_keeps_its_feet() {
    let config = config();
    let burst = the_burst(&config);
    let mut thrown = on_its_tick(&config, &burst);
    let mut braced = on_its_tick(&config, &burst);
    let into_it = burst.toward(&config.schedule().structure_of(burst.piece)) * -1.0;
    let facing = SimMath::rad_to_deg(SimMath::atan2(into_it.z, into_it.x));
    sims::place(&mut braced, 0, BEFORE_IT, facing);
    let brace = sims::frame(
        0,
        sim::vec2::Vec2::ZERO,
        sim::input_frame::InputFrame::BRACE,
        facing,
    );
    let events = sims::step_frame(&mut braced, brace, 1);
    sims::step_ticks(&mut thrown, 1);
    assert_eq!(knocked(&events), Vec::<i32>::new(), "it keeps its feet");
    let speed = |sim: &MatchSim| sims::sent(&sim.state.seats[0]).length();
    assert!(
        speed(&braced) < speed(&thrown),
        "pushed less: {} against {}",
        speed(&braced),
        speed(&thrown)
    );
}

#[test]
fn it_sends_loose_wares_off_before_it_and_none_next_door() {
    let config = config();
    let burst = the_burst(&config);
    let mut sim = on_its_tick(&config, &burst);
    let props = &sim.state.props;
    let loose: Vec<usize> = (0..props.len())
        .filter(|&index| props[index].is_loose() && sim.config.ship.props[index].height < 1.5)
        .take(2)
        .collect();
    let (near, far) = (loose[0], loose[1]);
    // Past its end, to be sent along the passage and not into its wall.
    sim.state.props[near].pos = BEFORE_IT.with_x(burst.opening.centre.x - 2.5);
    sim.state.props[far].pos = NEXT_DOOR;
    let sped = |sim: &MatchSim, index: usize| -sim.state.props[index].vel.x;
    sims::step_ticks(&mut sim, 1);
    assert!(sped(&sim, near) > 0.7, "sent off: {}", sped(&sim, near));
    assert!(
        sped(&sim, far).abs() < 0.5,
        "through a wall: {}",
        sped(&sim, far)
    );
}

#[test]
fn it_strains_before_every_burst_for_as_long_as_the_sea_asks() {
    let config = config();
    let schedule = config.schedule();
    let least = Ticks::from_seconds(config.sea().burst_warning);
    assert!(least > 0, "a warning is asked");
    assert!(!schedule.bursts().is_empty(), "rooms burst");
    for burst in schedule.bursts() {
        let name = &burst.opening.name;
        assert!(
            burst.at - burst.warned_at >= least,
            "{name}: warned in time"
        );
        let strains = schedule.events_at(burst.warned_at);
        assert!(
            strains
                .iter()
                .any(|event| event.kind == EventKind::RoomStraining && &event.cell == name),
            "{name}: told of as it begins to strain"
        );
        assert!(burst.strains(burst.warned_at) && burst.strains(burst.at - 1));
        assert!(
            !burst.strains(burst.at),
            "{name}: burst, it strains no more"
        );
    }
}

#[test]
fn a_warning_is_neither_too_short_nor_too_long() {
    let least = 3.0;
    let seconds = Ticks::from_seconds;
    let at = seconds(100.0);
    let warned = |strains: f64| RoomBurst::warned_at(seconds(strains), at, least);
    assert_eq!(warned(99.0), seconds(97.0), "at least three seconds");
    assert_eq!(warned(92.0), seconds(92.0), "as it began");
    let longest = at - seconds(RoomBurst::LONGEST_STRAIN);
    assert_eq!(warned(10.0), longest, "and not for ever");
    assert_eq!(
        RoomBurst::warned_at(0, 10, least),
        0,
        "never before the match"
    );
}

/// Metres a body in the freighter's hold is carried in half a second, a second after the burst.
fn in_her_hold(out: f64, aside: f64, buttons: i32) -> f64 {
    let rules = matches::match_rules("default");
    let config = Arc::new(MatchConfig::from_rules(&rules, 1, 2, "freighter", None));
    let schedule = config.schedule();
    let mut bursts = schedule.bursts().iter();
    let burst = bursts.find(|burst| burst.opening.name == "burst_hold_2_p");
    let burst = burst.expect("her hold bursts");
    let structure = schedule.structure_of(burst.piece);
    let toward = burst.toward(&structure);
    let at = burst.at + Ticks::from_seconds(1.0);
    let mut sim = MatchSim::from_snapshot(&MatchJump::snapshot(&config, at), &config);
    let hole = burst.opening.centre;
    let hold = structure.cell_named(&burst.opening.opens_toward);
    let floor = structure.cells[hold as usize].low.y;
    let stands = Vec3::new(hole.x + aside, floor, hole.z) + toward * out;
    let facing = SimMath::rad_to_deg(SimMath::atan2(-toward.z, -toward.x));
    sims::place(&mut sim, 0, stands, facing);
    assert!(
        sim.pose().water_height(stands) < stands.y,
        "her planks are dry there yet"
    );
    let frame = sims::frame(0, sim::vec2::Vec2::ZERO, buttons, facing);
    let from = sim.state.seats[0].pos;
    sims::step_frame(&mut sim, frame, 15);
    (sim.state.seats[0].pos - from).dot(toward)
}

#[test]
fn its_water_carries_off_who_stands_in_its_way_on_dry_planks() {
    let (near, farther) = (in_her_hold(1.0, 0.0, 0), in_her_hold(2.0, 0.0, 0));
    assert!(near > farther && farther > 0.7, "{near} m, {farther} m");
    assert_eq!(in_her_hold(2.0, 4.0, 0), 0.0, "beside it");
    assert_eq!(in_her_hold(4.0, 0.0, 0), 0.0, "past where it lands");
    let braced = in_her_hold(2.0, 0.0, sim::input_frame::InputFrame::BRACE);
    assert!(braced < farther * 0.5, "a brace holds most of it: {braced}");
}
