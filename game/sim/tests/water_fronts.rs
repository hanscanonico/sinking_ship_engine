//! WaterFrontsTests: a cell's first water runs out from where it comes in (#642,
//! WaterFronts) — a gravity current whose front goes at dr/dt = Fr^(2/3)·(g·Q/w(r))^(1/3),
//! beyond which its floor holds no water (WetAt false, WaterHeight its floor) until a front
//! covers it.
//!
//! SameSeedSameFrontsAndARestoredMatchGoesOnTheSame is two tests here: the schedule's half,
//! and the match it plays, which waits for P3's Faces.

mod common;

use std::sync::Arc;

use sim::{InputFrame, MatchConfig, MatchJump, MatchSim};

use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::{CellMap, FloodCell, ShipOpening, ShipStructure, SinkTimeline, WaterFronts};
use sim::{ShipPose, SimMath, Ticks, Transform3D, Vec2, Vec2i, Vec3};

/// The hall's door: how wide, and the m³ a second through it.
const DOOR_WIDE: f64 = 0.9;
const DOOR_FLOW: f64 = 0.5;

/// How long the hall is, and how wide.
const HALL_LONG: f64 = 20.0;
const HALL_WIDE: f64 = 6.0;

/// The hold under the hole, a square this wide, and the m³ a second pouring into it.
const HOLD_WIDE: f64 = 20.0;
const HOLE_FLOW: f64 = 2.0;
const FROUDE: f64 = 1.19;
const GRAVITY: f64 = 9.81;

/// How deep the hall's water stands while it spreads, in metres.
const FILM: f64 = 0.05;

fn cell(name: &str, low: Vec3, high: Vec3) -> FloodCell {
    FloodCell {
        name: name.to_string(),
        low: low.held(),
        high: high.held(),
        ..Default::default()
    }
}

fn opening(
    name: &str,
    kind: OpeningKind,
    joins: [&str; 2],
    centre: Vec3,
    size: Vec3,
) -> ShipOpening {
    ShipOpening {
        name: name.to_string(),
        kind,
        joins: joins.iter().map(|join| join.to_string()).collect(),
        centre: centre.held(),
        size: size.held(),
        ..Default::default()
    }
}

/// A level hall from x = 0 to HALL_LONG, its door at x = 0 from a lobby aft of it whose water
/// stands high.
fn hall() -> Arc<ShipStructure> {
    let half = HALL_WIDE * 0.5;
    let mut made = ShipStructure::default();
    made.cells = vec![
        cell(
            "lobby",
            Vec3::new(-5.0, 0.0, -half),
            Vec3::new(0.0, 3.0, half),
        ),
        cell(
            "hall",
            Vec3::new(0.0, 0.0, -half),
            Vec3::new(HALL_LONG, 3.0, half),
        ),
    ];
    made.openings = vec![opening(
        "door",
        OpeningKind::Door,
        ["lobby", "hall"],
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 2.0, DOOR_WIDE),
    )];
    Arc::new(made)
}

/// A square hold under a deck, a hatch in the deck's middle pouring into it.
fn hold() -> Arc<ShipStructure> {
    let half = HOLD_WIDE * 0.5;
    let mut made = ShipStructure::default();
    made.cells = vec![
        cell(
            "hold",
            Vec3::new(-half, 0.0, -half),
            Vec3::new(half, 3.0, half),
        ),
        cell(
            "deck",
            Vec3::new(-half, 3.0, -half),
            Vec3::new(half, 6.0, half),
        ),
    ];
    made.openings = vec![opening(
        "hatch",
        OpeningKind::Hatch,
        ["deck", "hold"],
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(1.0, 0.0, 1.0),
    )];
    Arc::new(made)
}

/// A timeline of some seconds kept a second apart, a flow through its one passage between its
/// two cells, whose heads stand at the two given.
fn timeline(passage: &str, flow: f64, seconds: i32, first: f64, second: f64) -> Arc<SinkTimeline> {
    let mut made = SinkTimeline::default();
    made.cells = 2;
    made.passages = vec![passage.to_string()];
    for at in 0..seconds + 1 {
        made.times.push(at as f64);
        made.heads.push(first);
        made.heads.push(second);
        made.flows.push(if at > 0 { flow } else { 0.0 });
    }

    Arc::new(made)
}

fn fronts(
    timeline: Arc<SinkTimeline>,
    structure: &Arc<ShipStructure>,
    wet: [u8; 2],
) -> Arc<WaterFronts> {
    Arc::new(WaterFronts::new(
        timeline,
        Arc::clone(structure),
        Vec::new(),
        &[0, 1],
        &wet,
        FROUDE,
        GRAVITY,
        None,
    ))
}

/// A level pose of a structure some seconds after the hit, its cells' water at world heights,
/// its fronts as the fronts given have them then.
fn pose(
    structure: &Arc<ShipStructure>,
    fronts: &Arc<WaterFronts>,
    seconds: f64,
    levels: [f64; 2],
) -> ShipPose {
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.cells = Some(Arc::new(CellMap::new(Arc::clone(structure))));
    pose.levels = levels.to_vec();
    pose.pockets = vec![0.0, 0.0];
    fronts.pose(&mut pose, seconds);
    pose
}

/// The first second, to a hundredth, a front reaches a distance out: infinity for never within
/// a time.
fn arrival(fronts: &WaterFronts, front: i32, distance: f64, until: f64) -> f64 {
    let mut seconds = 0.0;
    while seconds <= until {
        if fronts.reach_of(front, seconds) >= distance {
            return seconds;
        }

        seconds += 0.01;
    }

    f64::INFINITY
}

/// The integral of dr/dt = Fr^(2/3)·(g·Q/w(r))^(1/3), w = max(b, π·r) at most the widest, from
/// 0 to a distance: the seconds it takes.
fn integral(flow: f64, least: f64, widest: f64, distance: f64) -> f64 {
    let pull = SimMath::pow(FROUDE, 2.0 / 3.0) * SimMath::pow(GRAVITY, 1.0 / 3.0);
    let mut reach = 0.0;
    let mut seconds = 0.0;
    let step = 1e-4;
    while reach < distance {
        let wide = SimMath::clamp(SimMath::PI * reach, least, widest);
        reach += pull * SimMath::pow(flow / wide, 1.0 / 3.0) * step;
        seconds += step;
    }

    seconds
}

#[test]
fn a_door_floods_the_near_floor_first() {
    let structure = hall();
    let fronts = fronts(
        timeline("door", DOOR_FLOW, 60, 3.0, 0.0),
        &structure,
        [0, 0],
    );
    assert_eq!(
        fronts.of_cell(1),
        Vec2i::new(0, 1),
        "the hall has the door's front"
    );
    assert_eq!(fronts.of_cell(0).y, 0, "the lobby, upstream, has none");
    let near = Vec3::new(1.0, 0.0, 0.0);
    let far = Vec3::new(15.0, 0.0, 0.0);
    let mut near_at = f64::INFINITY;
    let mut far_at = f64::INFINITY;
    for tick in 0..60 * Ticks::RATE {
        let seconds = Ticks::to_seconds(tick);
        let posed = pose(&structure, &fronts, seconds, [3.0, FILM]);
        if near_at.is_infinite() && posed.wet_at(near, 0.0, 1) {
            near_at = seconds;
        }

        if far_at.is_infinite() && posed.wet_at(far, 0.0, 1) {
            far_at = seconds;
        }

        if far_at.is_infinite() {
            assert_eq!(
                posed.water_height(far),
                0.0,
                "15 m off, before it comes, the floor"
            );
        }
    }

    assert!(near_at < far_at, "1 m from the door is wet before 15 m");
    let arrives = arrival(&fronts, 0, 5.0, 60.0);
    let integral = integral(DOOR_FLOW, DOOR_WIDE, HALL_WIDE, 5.0);
    assert!(
        (arrives - integral).abs() <= 1.0 / Ticks::RATE as f64,
        "at 5 m when the integral says: {arrives} against {integral}"
    );
}

#[test]
fn a_hole_spreads_round_itself() {
    let structure = hold();
    let fronts = fronts(
        timeline("hatch", HOLE_FLOW, 120, 0.0, 3.0),
        &structure,
        [0, 0],
    );
    assert_eq!(
        fronts.of_cell(0),
        Vec2i::new(0, 1),
        "the hold under the hatch has its front"
    );
    let corner = WaterFronts::apart(fronts.rect_of(0), HOLD_WIDE * 0.5, HOLD_WIDE * 0.5);
    let quarter = arrival(&fronts, 0, corner * 0.25, 120.0);
    let whole = arrival(&fronts, 0, corner, 120.0);
    assert!(
        quarter < whole,
        "a quarter of the way out sooner than all of it"
    );
    let posed = pose(&structure, &fronts, quarter + 0.05, [FILM, 6.0]);
    for way in [
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(0.0, -1.0),
    ] {
        let at = (Vec3::new(way.x, 0.0, way.y) * (0.5 + (corner * 0.2))).held();
        assert!(posed.wet_at(at, 0.0, 0), "wet round it every way: {way}");
    }

    assert!(
        !posed.wet_at(Vec3::new(9.0, 0.0, 9.0), 0.0, 0),
        "not yet in the far corner"
    );
}

#[test]
fn a_covered_floor_is_wet_everywhere() {
    let structure = hall();
    let fronts = fronts(
        timeline("door", DOOR_FLOW, 120, 3.0, 0.0),
        &structure,
        [0, 0],
    );
    let done = fronts.span_of(1).y;
    assert!(done.is_finite(), "the door's front covers the hall");
    let posed = pose(&structure, &fronts, done + 0.01, [3.0, FILM]);
    assert!(posed.spreading.is_empty(), "no cell spreading once covered");
    for x in [0.5, 5.0, 10.0, 19.9] {
        for z in [-2.9, 0.0, 2.9] {
            assert!(
                posed.wet_at(Vec3::new(x, 0.0, z).held(), 0.0, 1),
                "wet at {x}, {z}"
            );
        }
    }
}

#[test]
fn water_there_at_the_hit_is_everywhere() {
    let structure = hall();
    let fronts = fronts(
        timeline("door", DOOR_FLOW, 60, 3.0, 0.0),
        &structure,
        [0, 1],
    );
    assert_eq!(fronts.of_cell(1).y, 0, "a cell wet at the hit has no front");
    let posed = pose(&structure, &fronts, 0.5, [3.0, FILM]);
    assert!(
        posed.wet_at(Vec3::new(15.0, 0.0, 0.0), 0.0, 1),
        "wet at once, far from the door"
    );
    assert!(
        (posed.water_height(Vec3::new(15.0, 0.0, 0.0)) - FILM).abs() <= 1e-9,
        "its level"
    );
}

/// The steamer's open sea on seed 1, for two seats, as SameSeedSameFronts' config.
fn steamer_config() -> Arc<MatchConfig> {
    Arc::new(common::sinking::config(
        2,
        Some(common::sinking::scenario("steamer_open_sea")),
        1,
        Some(common::sinking::layout("steamer")),
    ))
}

/// The first whole second after her hit at which some cell spreads.
fn first_spreading(config: &MatchConfig) -> i32 {
    let schedule = config.schedule();
    assert!(schedule.water_fronts().is_some(), "her flooding spreads");
    let mut tick = schedule.hit_tick() + 1;
    while tick < schedule.end_tick() {
        if !schedule.pose_at(tick).spreading.is_empty() {
            return tick;
        }

        tick += Ticks::RATE;
    }

    -1
}

#[test]
fn same_seed_same_fronts() {
    let config = steamer_config();
    let spreading = first_spreading(&config);
    assert!(spreading > 0, "some cell spreading at some tick");
    let pose = config.schedule().pose_at(spreading);
    let other = steamer_config().schedule().pose_at(spreading);
    assert_eq!(other.spreading, pose.spreading, "the same cells spread");
    assert_eq!(other.reaches, pose.reaches, "their fronts as far");
}

#[test]
#[ignore = "needs Faces (P3): a MatchSim builds her Faces"]
fn a_restored_match_goes_on_the_same() {
    let config = steamer_config();
    let again = steamer_config();
    let spreading = first_spreading(&config);
    let idle: Vec<Option<InputFrame>> = (0..config.seats)
        .map(|seat| Some(InputFrame::new(seat, 0, Vec2i::ZERO, 0, 0)))
        .collect();
    let mut played = MatchSim::from_snapshot(&MatchJump::snapshot(&config, spreading), &config);
    let mut restored = MatchSim::from_snapshot(&played.snapshot(), &again);
    for _ in 0..Ticks::RATE {
        played.step(&idle);
        restored.step(&idle);
    }

    assert_eq!(
        restored.pose().reaches,
        played.pose().reaches,
        "the fronts run on the same"
    );
    assert!(
        common::snapshots::same(&restored.snapshot(), &played.snapshot()),
        "the match goes on"
    );
}
