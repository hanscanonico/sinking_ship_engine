//! C#'s FloatingCratesTests, test for test (from the Godot
//! tests/unit/core/test_floating_crates.gd). Crates afloat (SH10): as she heels and trims her
//! water runs to her low side and carries a floating crate there, whatever its height in her —
//! into her railings and walls, or off an open edge into the sea — a shove or a push sends one
//! farther than one standing, a body may stand on its lid, and all of it is in the snapshot (D5).

mod common;

use common::{deck, matches, sims, sinking, snapshots};
use sim::brawl_rules::BrawlRules;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_pose::ShipPose;
use sim::ship_prop::ShipProp;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sim_text::SimText;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sims::within;
use std::sync::Arc;

const SHOVE: i32 = InputFrame::SHOVE;

/// Clear of the flat deck's railing gaps on either side.
const RAILED_X: f64 = -8.0;

/// Where she turns about: her centre of mass, under her deck, as a ship's is.
const UNDER_DECK: f64 = -3.0;

fn rules() -> BrawlRules {
    matches::rules()
}

fn steamer_crate() -> ShipProp {
    deck::layout("steamer").props[0].clone()
}

fn flat_deck() -> ShipLayout {
    deck::layout("flat_deck")
}

fn idle() -> InputFrame {
    sims::frame(0, Vec2::ZERO, 0, f64::NAN)
}

/// The sea from the flat deck's edge rising so many metres over it in some seconds, then held.
fn rising(metres: f64, seconds: f64) -> SinkScenario {
    let edge = flat_deck().freeboard;
    sims::scenario_of(
        &[[0.0, edge, 0.0, 0.0], [seconds, edge + metres, 0.0, 0.0]],
        0.0,
    )
}

/// The water over a point as a sim's last step had it.
fn water(sim: &MatchSim, point: Vec3) -> f64 {
    sim.schedule.pose_at(sim.state.tick - 1).water_height(point)
}

/// The flat deck carrying one crate at a point (no roof: no test here gives one).
fn roofed(at: Vec3) -> ShipLayout {
    deck::crated(vec![deck::crate_at(at)], None)
}

/// Steps a sim a tick at a time, up to so many, until its crate 0 is in a state; the events of
/// every tick stepped.
fn until(sim: &mut MatchSim, body: PropBody, ticks: i32) -> Vec<SimEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        events.extend(sims::step_ticks(sim, 1));
        if sim.state.props[0].body == body {
            break;
        }
    }

    events
}

/// Rebuilds a sim from snapshots at a start and steps it up to a second on, fed no frames;
/// fails the test when it leaves the recorded snapshots.
fn continues(snapshots: &[Arc<Snapshot>], start: usize, config: &Arc<MatchConfig>) {
    let mut resumed = MatchSim::from_snapshot(&snapshots[start], config);
    let last = (Ticks::RATE as usize).min(snapshots.len() - 1 - start);
    for offset in 1..last + 1 {
        let tick = start + offset - 1;
        resumed.step(&[None]);
        assert!(
            snapshots::same(&resumed.snapshot(), &snapshots[start + offset]),
            "continuation from tick {start} diverged at tick {tick}"
        );
    }
}

/// The sea so many metres over the flat deck from the start, held, while she heels from level
/// to a heel and trims to a trim between two seconds about a point pivot_y metres over her deck
/// — under it, her centre of mass, unless given: test data.
fn heeling(
    metres: f64,
    heel_deg: f64,
    from: f64,
    to: f64,
    pivot_y: f64,
    trim_deg: f64,
) -> SinkScenario {
    let sea = flat_deck().freeboard + metres;
    let mut made = sims::scenario_of(
        &[
            [0.0, sea, 0.0, 0.0],
            [from, sea, 0.0, 0.0],
            [to, sea, trim_deg, heel_deg],
        ],
        0.0,
    );
    made.pivot = Vec3::new(0.0, pivot_y, 0.0);
    made
}

/// The flat deck carrying one crate at a point, the water so many metres over it and her
/// heeling 5° to starboard over a second from one second in, about pivot_y over her deck.
fn drifting(at: Vec3, metres: f64, pivot_y: f64) -> MatchSim {
    let mut sim = sims::sim(
        1,
        Some(heeling(metres, 5.0, 1.0, 2.0, pivot_y, 0.0)),
        Some(roofed(at)),
    );
    sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, -2.0), 0.0);
    sim
}

#[test]
fn a_floating_crate_drifts_to_the_low_side_as_she_heels_and_the_railing_holds_it() {
    let crate_def = steamer_crate();
    let edge = flat_deck().platforms[0].area.end().y;
    let start = Vec3::new(RAILED_X, 0.0, edge - crate_def.radius - 0.2).held();
    let mut sim = drifting(start, 0.45, UNDER_DECK);
    sims::step_ticks(&mut sim, Ticks::RATE / 2);
    let crate_ = &sim.state.props[0];
    assert_eq!(crate_.body, PropBody::Floating, "afloat before she heels");
    assert_eq!(
        Vec2::new(crate_.pos.x, crate_.pos.z).held(),
        Vec2::new(start.x, start.z),
        "still while level"
    );
    sims::step_ticks(&mut sim, 4 * Ticks::RATE);
    let crate_ = &sim.state.props[0];
    assert_eq!(
        crate_.body,
        PropBody::Floating,
        "aboard, the railing between it and the sea"
    );
    let low = ShipPose::low_side(sim.pose().heel_deg);
    assert_eq!(low, Vec2::new(0.0, 1.0), "she heels to starboard");
    assert!(
        crate_.pos.z > start.z + 0.1,
        "her water carried it nearer her low side"
    );
    assert!(
        crate_.pos.z <= edge - crate_def.radius + 0.0001,
        "no farther than her railing"
    );
    within(
        crate_.pos.x,
        start.x,
        0.0001,
        "a heel moves it athwartships only",
    );
}

#[test]
fn a_floating_crate_goes_downhill_whatever_its_height_against_her_turn() {
    // Over her centre of mass, as on an open deck, and under where she turns, as in a hold:
    // either way her water carries it down her heel and her trim.
    let start = Vec3::ZERO;
    for pivot_y in [UNDER_DECK, 12.0] {
        let scenario = heeling(0.6, 5.0, 1.0, 2.0, pivot_y, 3.0);
        let mut sim = sims::sim(1, Some(scenario), Some(roofed(start)));
        sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, -2.0), 0.0);
        sims::step_ticks(&mut sim, 3 * Ticks::RATE);
        let crate_ = &sim.state.props[0];
        let pivot = SimText::fixed(pivot_y, 1);
        assert_eq!(crate_.body, PropBody::Floating, "afloat, pivot {pivot}");
        assert!(
            crate_.pos.z > start.z + 0.1,
            "to starboard, she heeling so: {pivot}"
        );
        assert!(
            crate_.pos.x > start.x + 0.05,
            "forward, she down by the head: {pivot}"
        );
    }
}

#[test]
fn a_floating_crate_holds_its_place_on_an_even_keel() {
    // Level the whole time while the sea rises over her deck: nothing runs anywhere.
    let sea = flat_deck().freeboard;
    let mut scenario = sims::scenario_of(&[[0.0, sea, 0.0, 0.0], [3.0, sea + 0.8, 0.0, 0.0]], 0.0);
    scenario.pivot = Vec3::new(0.0, UNDER_DECK, 0.0);
    let at = Vec3::new(RAILED_X, 0.0, 0.0);
    let mut sim = sims::sim(1, Some(scenario), Some(roofed(at)));
    sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, -2.0), 0.0);
    until(&mut sim, PropBody::Floating, 3 * Ticks::RATE);
    assert_eq!(sim.state.props[0].body, PropBody::Floating);
    sims::step_ticks(&mut sim, Ticks::RATE);
    let crate_ = &sim.state.props[0];
    assert_eq!(crate_.body, PropBody::Floating);
    assert_eq!(
        Vec2::new(crate_.pos.x, crate_.pos.z).held(),
        Vec2::new(at.x, at.z),
        "where it lifted"
    );
    assert_eq!(crate_.vel, Vec3::ZERO, "and not moving");
}

#[test]
fn a_floating_crate_drifting_through_a_railing_gap_is_lost() {
    let rules = rules();
    let crate_def = steamer_crate();
    let gap = sims::rail_gap(flat_deck().platforms[0].area.end().y);
    let mut sim = drifting(
        Vec3::new(gap.x, 0.0, gap.y - crate_def.radius - 0.2),
        0.45,
        UNDER_DECK,
    );
    let mut events = Vec::new();
    let mut deepest: f64 = 0.0;
    for _ in 0..5 * Ticks::RATE {
        events.extend(sims::step_ticks(&mut sim, 1));
        if sim.state.props[0].is_lost() {
            break;
        }

        deepest = SimMath::max(deepest, water(&sim, sim.state.props[0].pos));
    }

    assert_eq!(
        sims::of(&events, EventKind::PropAfloat).len(),
        1,
        "afloat first"
    );
    assert_eq!(
        sims::of(&events, EventKind::PropLost).len(),
        1,
        "then over the side"
    );
    assert!(
        sim.state.props[0].pos.z > gap.y,
        "lost out past her deck's edge, through the gap"
    );
    assert!(
        deepest < rules.crate_adrift_depth,
        "never swept off by the water's depth"
    );
}

#[test]
fn a_shove_sends_a_floating_crate_farther_than_a_standing_one() {
    let rules = rules();
    let crate_def = steamer_crate();

    // A quay 0.5 m over the deck aft of x -0.6, as a floating crate's walker had: the shover
    // stands on it, the crate on the deck — dry, or afloat in 0.6 m of sea.
    let mut went = Vec::new();
    for scenario in [sinking::calm(), rising(0.6, 1.0)] {
        let mut layout = roofed(Vec3::ZERO);
        layout.platforms.push(ShipPlatform {
            name: "quay".into(),
            area: Rect2::from_xywh(-12.0, -4.0, 11.4, 8.0),
            height: 0.5,
            ..ShipPlatform::default()
        });
        let mut sim = sims::sim(1, Some(scenario), Some(layout));
        sims::place(
            &mut sim,
            0,
            Vec3::new(-crate_def.radius - rules.body_radius - 0.2, 0.5, 0.0),
            0.0,
        );
        sims::step_frame(&mut sim, idle(), 2 * Ticks::RATE);
        let from = sim.state.props[0].pos.x;
        sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, SHOVE, f64::NAN), 1);
        sims::step_frame(&mut sim, idle(), 3 * Ticks::RATE);
        assert_eq!(sim.state.props[0].shoved_by, 0, "the shove landed");
        went.push(sim.state.props[0].pos.x - from);
    }

    assert!(went[0] > 0.0, "a shove moves a standing crate");
    assert!(
        went[1] > went[0],
        "and one afloat farther: the water drags less than the deck"
    );
}

#[test]
fn a_body_stands_on_a_floating_crate_s_lid_and_rises_with_it() {
    let crate_def = steamer_crate();
    let mut sim = sims::sim(1, Some(rising(0.9, 3.0)), Some(roofed(Vec3::ZERO)));
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    until(&mut sim, PropBody::Floating, 3 * Ticks::RATE);
    assert_eq!(sim.state.props[0].body, PropBody::Floating);
    let lid = sim.surfaces.borrow().count();
    let top = sim.state.props[0].pos.y + crate_def.height;
    sims::place(&mut sim, 0, Vec3::new(0.0, top, 0.0), 0.0);
    assert_eq!(
        sim.state.seats[0].surface, lid,
        "on the floating crate's lid"
    );
    let from = sim.state.seats[0].pos.y;
    sims::step_frame(&mut sim, idle(), Ticks::RATE);
    assert_eq!(sim.state.props[0].body, PropBody::Floating);
    let player = &sim.state.seats[0];
    assert_eq!(player.body, PlayerBody::Grounded, "still standing");
    assert_eq!(player.surface, lid, "on its lid");
    assert!(player.pos.y > from, "risen with it");
    within(
        player.pos.y,
        sim.state.props[0].pos.y + crate_def.height,
        0.05,
        "riding its lid, a tick behind",
    );
}

#[test]
fn a_drifting_crate_survives_snapshot_continuation() {
    let edge = flat_deck().platforms[0].area.end().y;
    let mut sim = drifting(
        Vec3::new(RAILED_X, 0.0, edge - steamer_crate().radius - 0.6),
        0.45,
        UNDER_DECK,
    );
    let mut played = vec![sim.snapshot()];
    let mut drifting_at = Vec::new();
    for _ in 0..3 * Ticks::RATE {
        sims::step_ticks(&mut sim, 1);
        played.push(sim.snapshot());
        let crate_ = &sim.state.props[0];
        if crate_.body == PropBody::Floating && crate_.vel != Vec3::ZERO {
            drifting_at.push(played.len() - 1);
        }
    }

    assert!(drifting_at.len() > 2, "the crate drifts a while");
    let starts = [
        drifting_at[0] - 1,
        drifting_at[0],
        drifting_at[drifting_at.len() / 2],
        drifting_at[drifting_at.len() - 1],
    ];
    for start in starts {
        continues(&played, start, &sim.config);
    }
}
