//! SinkScheduleTests and SinkEventsTests: the authored sinking — her keyframes and events —
//! as a schedule plays it, pure in (scenario, tick).
//!
//! Not yet here: what needs another package's code — every first wet tick asked of Surfaces
//! (FlatScenarioWetsBowBeforeStern, FlatScenarioMeetsTimeline, the first half of
//! ScenarioSignDecidesWhichEndFloods, HighestSurfaceMigrates, HighestPlatformReadsThePose…),
//! what the schedule announces (EventsAt: SimEvent's constructors; here what fired and when it
//! was warned stand for it in EventsArePureInSeedAndTick and TelegraphComesFirstThenTheEvent),
//! every match played (the rest of MirroredScenarioAlsoGoesUnder and of SinkEventsTests), and
//! every physical sinking (a bake: ShipIsLevelUntilTheHit and the rest of SinkScheduleTests).

mod common;

use std::sync::Arc;

use common::sinking as data;
use sim::sink_event::EventKind;
use sim::sink_schedule::Scheduled;
use sim::{SeedStreams, SimRng, SinkScenario, SinkSchedule, Ticks, Transform3D, Vec3};

const SEED: i64 = 1701;

fn schedule(scenario: SinkScenario, seed: i64) -> SinkSchedule {
    SinkSchedule::new(
        Arc::new(scenario),
        data::layout("flat_deck").freeboard,
        Some(SeedStreams::derive(seed, "sink")),
        None,
        None,
        None,
        None,
    )
}

fn steamer_schedule(seed: i64, scenario: Option<SinkScenario>) -> SinkSchedule {
    SinkSchedule::new(
        Arc::new(scenario.unwrap_or_else(|| data::fixture_scenario("steamer"))),
        data::layout("steamer").freeboard,
        Some(SeedStreams::derive(seed, "sink")),
        None,
        None,
        None,
        None,
    )
}

/// Every event a schedule holds, happened or not.
fn all(schedule: &SinkSchedule) -> Vec<Scheduled> {
    schedule.fired(1 << 30)
}

fn deck_ends() -> [Vec3; 2] {
    let area = data::layout("flat_deck").platforms[0].area;
    let mid_z = area.get_center().y;
    [
        Vec3::new(area.end().x, 0.0, mid_z),
        Vec3::new(area.position.x, 0.0, mid_z),
    ]
}

#[test]
fn pose_is_a_pure_function_of_tick() {
    let scenario = data::fixture_scenario("flat");
    let forward = schedule(scenario.clone(), SEED);
    let ticks = [0, 1, 500, 1049, 1050, 2999, 3000, 4800, 9000, 12, 500, 0];
    let expected: Vec<Transform3D> = ticks
        .iter()
        .map(|&tick| forward.pose_at(tick).transform)
        .collect();
    let other = schedule(scenario, SEED);
    for index in (0..ticks.len()).rev() {
        assert_eq!(
            other.pose_at(ticks[index]).transform,
            expected[index],
            "tick {}",
            ticks[index]
        );
    }

    assert_eq!(
        forward.pose_at(3000).transform,
        other.pose_at(3000).transform
    );
}

#[test]
fn flat_scenario_lists_to_port_after_one_minute() {
    let schedule = schedule(data::fixture_scenario("flat"), SEED);
    let area = data::layout("flat_deck").platforms[0].area;
    let port = Vec3::new(area.get_center().x, 0.0, area.position.y);
    let starboard = Vec3::new(area.get_center().x, 0.0, area.end().y);
    let one_minute = Ticks::from_seconds(60.0);
    for tick in (0..one_minute + 1).step_by(Ticks::RATE as usize) {
        assert_eq!(
            schedule.pose_at(tick).heel_deg,
            0.0,
            "upright at tick {tick}"
        );
    }

    for tick in (one_minute + 1..Ticks::from_seconds(200.0)).step_by(Ticks::RATE as usize) {
        let pose = schedule.pose_at(tick);
        assert!(pose.heel_deg < 0.0, "listing to port at tick {tick}");
        assert!(
            pose.world_height(port) < pose.world_height(starboard),
            "port low, tick {tick}"
        );
    }

    // Trim and heel together pass the grip angle by about 1:45, and not long before.
    let grip = data::rules().grip_angle_deg;
    let steep_from = (0..Ticks::from_seconds(200.0))
        .find(|&tick| schedule.pose_at(tick).slope_deg() > grip)
        .unwrap_or(-1);
    let by = Ticks::from_seconds(105.0);
    assert!(
        (by - Ticks::from_seconds(10.0)..=by).contains(&steep_from),
        "past the grip angle: {steep_from}"
    );
}

#[test]
fn scenario_sign_decides_which_end_floods() {
    // Where her ends stand under each pose; which end is first wet is Surfaces' (P3).
    let bow_down = schedule(
        data::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [60.0, 6.0, 8.0, 0.0]], 0.0),
        SEED,
    );
    let stern_down = schedule(
        data::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [60.0, 6.0, -8.0, 0.0]], 0.0),
        SEED,
    );
    let ends = deck_ends();
    let tick = Ticks::from_seconds(30.0);
    let bow_pose = bow_down.pose_at(tick);
    let stern_pose = stern_down.pose_at(tick);
    assert!(bow_pose.world_height(ends[0]) < bow_pose.world_height(ends[1]));
    assert!(stern_pose.world_height(ends[0]) > stern_pose.world_height(ends[1]));
    assert!(
        (bow_pose.world_height(ends[0]) - stern_pose.world_height(ends[1])).abs() <= 0.0001,
        "mirrored"
    );
}

#[test]
fn events_are_pure_in_seed_and_tick() {
    let first = steamer_schedule(1701, None);
    let second = steamer_schedule(1701, None);
    let mut ticks: Vec<i32> = (0..220 * Ticks::RATE).step_by(7).collect();
    ticks.reverse();
    let told: Vec<(usize, Transform3D)> = ticks
        .iter()
        .map(|&tick| (first.fired(tick).len(), first.pose_at(tick).transform))
        .collect();
    let mut order: Vec<usize> = (0..ticks.len()).collect();

    // Array.shuffle() draws on the global RNG; this order is seeded.
    let mut rng = SimRng::new(0);
    rng.set_seed(1701);
    for index in (1..order.len()).rev() {
        let other = rng.randi_range(0, index as i32) as usize;
        order.swap(index, other);
    }

    for index in order {
        let tick = ticks[index];
        assert_eq!(second.fired(tick).len(), told[index].0, "events at {tick}");
        assert_eq!(
            second.pose_at(tick).transform,
            told[index].1,
            "pose at {tick}"
        );
    }
}

#[test]
fn telegraph_comes_first_then_the_event() {
    let lurch = data::lurch(2.0, 18.0, 3.0, 1.0);
    let going = data::collapse(4.0, "bridge", 3.0);
    let scenario = data::with_events(data::calm(), vec![lurch, going]);
    let schedule = SinkSchedule::new(
        Arc::new(scenario),
        3.4,
        Some(SeedStreams::derive(1, "sink")),
        None,
        None,
        None,
        None,
    );

    // What EventsAt announces of each: its telegraph on its warned tick, then its happening.
    let events = schedule.scheduled_events();
    assert_eq!(events[0].warned_at, Ticks::from_seconds(1.0));
    assert_eq!(events[0].at, Ticks::from_seconds(2.0));
    assert_eq!(events[1].warned_at, Ticks::from_seconds(1.0));
    assert_eq!(events[1].at, Ticks::from_seconds(4.0));
    let warned = schedule.pose_at(Ticks::from_seconds(1.5));
    assert_eq!(
        warned.lurch_warning, 18.0,
        "the telegraph names the heel to come"
    );
    assert_eq!(warned.heel_deg, 0.0, "and moves nothing yet");
    assert_eq!(warned.collapsing, vec!["bridge"]);
    let swinging = schedule.pose_at(Ticks::from_seconds(3.5));
    assert!(
        (swinging.heel_deg - 18.0).abs() <= 0.01,
        "the height of the swing"
    );
    assert_eq!(swinging.lurch, 18.0);
    assert_eq!(
        schedule.pose_at(Ticks::from_seconds(5.0)).heel_deg,
        0.0,
        "and back"
    );
    assert_eq!(
        schedule.pose_at(Ticks::from_seconds(5.0)).collapsed,
        vec!["bridge"]
    );
}

/// The steamer's scenario turned end for end and side for side: stern down, listing and
/// lurching the other way.
fn mirrored() -> SinkScenario {
    let mut mirror = data::fixture_scenario("steamer");
    for keyframe in &mut mirror.keyframes {
        keyframe.trim_deg = -keyframe.trim_deg;
        keyframe.heel_deg = -keyframe.heel_deg;
    }

    let last = mirror.keyframes.len() - 1;
    mirror.keyframes[last].sink = 21.5;
    for sink_event in &mut mirror.events {
        sink_event.heel_deg = -sink_event.heel_deg;
    }

    mirror
}

#[test]
fn mirrored_scenario_also_goes_under() {
    // The schedule's half: its surfaces all under at the end and the match played are
    // Surfaces' and MatchSim's.
    let layout = data::layout("steamer");
    let schedule = SinkSchedule::new(
        Arc::new(mirrored()),
        layout.freeboard,
        Some(SeedStreams::derive(7, "sink")),
        None,
        None,
        None,
        None,
    );
    let mut lurches = 0;
    for scheduled in all(&schedule) {
        if scheduled.event.kind != EventKind::Lurch {
            continue;
        }

        lurches += 1;
        let middle = (scheduled.at + scheduled.ends_at) / 2;
        let swing = schedule.pose_at(middle).heel_deg - schedule.pose_at(scheduled.at).heel_deg;
        assert_eq!(
            swing.signum(),
            scheduled.event.heel_deg.signum(),
            "the lurch swings its own way"
        );
    }

    assert_eq!(lurches, 3);
    let bow = Vec3::new(18.0, 1.8, 0.0).held();
    let stern = Vec3::new(-18.0, 1.2, 0.0).held();
    let late = schedule.pose_at(Ticks::from_seconds(200.0));
    assert!(
        late.world_height(bow) > late.world_height(stern),
        "stern down"
    );
}

#[test]
fn an_authored_tick_s_pose_is_built_once_and_shared() {
    // An authored sinking's pose is shared as a baked one's is (SinkSchedule.pose_at): asked
    // for again, the same pose — mid-lurch and with platforms collapsed, its values a fresh
    // schedule's for that tick.
    let schedule = steamer_schedule(7, None);
    let fresh = steamer_schedule(7, None);
    let mut ticks = vec![0];
    for scheduled in all(&schedule) {
        ticks.push((scheduled.at + scheduled.ends_at) / 2);
    }

    let mut swung = false;
    for &tick in &ticks {
        let pose = schedule.pose_at(tick);
        schedule.pose_at(tick + 1);
        assert!(
            Arc::ptr_eq(&schedule.pose_at(tick), &pose),
            "tick {tick}: the same pose again"
        );
        let expected = fresh.pose_at(tick);
        assert_eq!(
            pose.transform, expected.transform,
            "tick {tick}: where she stands"
        );
        assert_eq!(pose.heel_deg, expected.heel_deg, "tick {tick}: her heel");
        assert_eq!(pose.lurch, expected.lurch, "tick {tick}: her lurch");
        assert_eq!(
            pose.collapsed, expected.collapsed,
            "tick {tick}: what has collapsed"
        );
        assert_eq!(
            pose.broken_railings, expected.broken_railings,
            "tick {tick}: railings"
        );
        swung = swung || pose.lurch != 0.0;
    }

    assert!(swung, "asked mid-lurch");
    assert!(
        !schedule
            .pose_at(*ticks.last().unwrap())
            .collapsed
            .is_empty(),
        "and once collapsed"
    );
}

#[test]
fn an_authored_sinking_names_its_phases_and_ends_on_its_last_keyframe() {
    // Not a C# case: the authored half of PhaseAt, EndTick and the schedule's readings
    // without a physical sinking.
    let schedule = steamer_schedule(7, None);
    let start = Ticks::from_seconds(3.0);
    assert_eq!(schedule.phase_at(0), "", "before her keyframes");
    assert_eq!(schedule.phase_at(start), "Calm");
    assert_eq!(
        schedule.phase_at(start + Ticks::from_seconds(100.0)),
        "By the head"
    );
    assert_eq!(
        schedule.phase_at(start + Ticks::from_seconds(300.0)),
        "The plunge",
        "the last keyframe names none: the one before's"
    );
    assert_eq!(schedule.end_tick(), start + Ticks::from_seconds(207.0));
    assert_eq!(schedule.hit_tick(), -1);
    assert_eq!(schedule.gone_tick(), -1);
    assert_eq!(schedule.piece_gone_tick(0), -1);
    assert_eq!(schedule.piece_count(), 1);
    assert_eq!(schedule.parent_of(0), -1);
    assert_eq!(schedule.physics_tick(10.0), -1);
    assert_eq!(schedule.physics_at(100), 0.0);
    assert!(schedule.timeline().is_none() && schedule.choice().is_none());
    assert!(schedule.passages().is_empty() && schedule.failing().is_empty());
    assert!(schedule.placed_at(100).is_none() && schedule.water_fronts().is_none());
    assert_eq!(
        SinkSchedule::new(Arc::new(data::calm()), 1.0, None, None, None, None, None).end_tick(),
        0
    );
}
