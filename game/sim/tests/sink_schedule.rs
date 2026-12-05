//! SinkScheduleTests and the schedule's half of SinkEventsTests: the authored sinking — her
//! keyframes and events — as a schedule plays it, pure in (scenario, tick), and the physical
//! one — a bake — as it plays on her paced clock. Where the Godot suite asks a MatchConfig for
//! its schedule, the schedule is built here as a match builds it (`data::match_schedule`), the
//! must-sink rule's choice on the match's seed handed to it as the config hands its own.
//!
//! What SinkEventsTests asks of a match played (bodies sliding, dropping, landing, swimming)
//! is P4's, but for the match of MirroredScenarioAlsoGoesUnder.

mod common;

use std::sync::Arc;

use common::sims;
use common::sinking as data;
use sim::sink_event::EventKind;
use sim::sink_schedule::Scheduled;
use sim::sinking::must_sink::MustSink;
use sim::sinking::sink_timeline::EventKind as TimelineKind;
use sim::sinking::SinkPacing;
use sim::{sim_event, Basis, MatchConfig, MatchSim, ShipLayout, ShipPose, SimEvent, SimMath};
use sim::{SeedStreams, SimRng, SimText, SinkScenario, SinkSchedule, Ticks, Transform3D, Vec3};

const SEED: i64 = 1701;

/// The fixture hit that sinks the steamer fast.
const FAST_HIT: &str = "fast";

/// A wide gash forward: she lurches before she is gone.
const STEEP_HIT: &str = "steep";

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

/// The kinds of some events, in order.
fn kinds(events: &[SimEvent]) -> Vec<sim_event::EventKind> {
    events.iter().map(|sim_event| sim_event.kind).collect()
}

/// The first tick at which a point is wet, asking Surfaces, or -1 (C# default until 400 s).
fn first_wet(schedule: &SinkSchedule, point: Vec3) -> i32 {
    let surfaces = common::deck::surfaces(&Arc::new(data::layout("flat_deck")));
    (0..400 * Ticks::RATE)
        .find(|&tick| surfaces.wet(point, &schedule.pose_at(tick)))
        .unwrap_or(-1)
}

fn deck_ends() -> [Vec3; 2] {
    let area = data::layout("flat_deck").platforms[0].area;
    let mid_z = area.get_center().y;
    [
        Vec3::new(area.end().x, 0.0, mid_z),
        Vec3::new(area.position.x, 0.0, mid_z),
    ]
}

/// The steamer's match on the suite's seed in her open sea, as a MatchConfig has its schedule.
fn match_schedule(layout: &Arc<ShipLayout>) -> SinkSchedule {
    data::match_schedule(
        layout,
        Some(data::scenario("steamer_open_sea")),
        SEED,
        Some(data::match_hit(SEED)),
    )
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
fn flat_scenario_wets_bow_before_stern() {
    let schedule = schedule(data::fixture_scenario("flat"), SEED);
    let ends = deck_ends();
    let bow = first_wet(&schedule, ends[0]);
    let stern = first_wet(&schedule, ends[1]);
    assert!(bow > -1, "the bow goes under");
    assert!(stern > bow, "the stern goes under after the bow");
}

#[test]
fn flat_scenario_meets_timeline() {
    let schedule = schedule(data::fixture_scenario("flat"), SEED);
    let area = data::layout("flat_deck").platforms[0].area;
    let ends = deck_ends();
    let middle = Vec3::new(area.get_center().x, 0.0, area.get_center().y);
    let corners = [
        Vec3::new(area.position.x, 0.0, area.position.y),
        Vec3::new(area.position.x, 0.0, area.end().y),
        Vec3::new(area.end().x, 0.0, area.position.y),
        Vec3::new(area.end().x, 0.0, area.end().y),
    ];
    let all_under = corners
        .iter()
        .map(|&corner| first_wet(&schedule, corner))
        .fold(0, i32::max);

    // Each milestone of the timeline lands by its time, and within ten seconds of it.
    let labels = ["bow wet", "half the deck under", "all of it under"];
    let landed = [
        first_wet(&schedule, ends[0]),
        first_wet(&schedule, middle),
        all_under,
    ];
    let times = [35.0, 100.0, 160.0];
    for index in 0..labels.len() {
        let by = Ticks::from_seconds(times[index]);
        assert!(
            (by - Ticks::from_seconds(10.0)..=by).contains(&landed[index]),
            "{}: {}",
            labels[index],
            landed[index]
        );
    }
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
    let bow_down = schedule(
        data::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [60.0, 6.0, 8.0, 0.0]], 0.0),
        SEED,
    );
    let stern_down = schedule(
        data::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [60.0, 6.0, -8.0, 0.0]], 0.0),
        SEED,
    );
    let ends = deck_ends();
    assert!(
        first_wet(&bow_down, ends[0]) < first_wet(&bow_down, ends[1]),
        "bow first"
    );
    assert!(
        first_wet(&stern_down, ends[1]) < first_wet(&stern_down, ends[0]),
        "stern first"
    );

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
fn ship_is_level_until_the_hit() {
    // The physics' sinking: at rest, level and dry inside until the iceberg strikes; after it
    // she settles deeper and leans as her water lies (SH27), with water in the cells the gash
    // opens, and the doors the ship shuts shutting.
    let layout = Arc::new(data::layout("steamer"));
    let schedule = match_schedule(&layout);
    let hit = schedule.hit_tick();
    assert!(hit > 0, "struck after the start");
    let resting = schedule.pose_at(0);
    let cells = &layout.structure.as_ref().expect("her structure").cells;
    for tick in [0, hit / 2, hit] {
        let pose = schedule.pose_at(tick);
        assert_eq!(pose.transform, resting.transform, "tick {tick}");
        assert_eq!([pose.sink, pose.trim_deg, pose.heel_deg], [0.0, 0.0, 0.0]);
        for cell in cells {
            let floor_point = Vec3::new((cell.low.x + cell.high.x) * 0.5, cell.low.y, 0.0).held();
            assert!(
                (pose.water_height(floor_point) - cell.low.y).abs() <= 1e-6,
                "{} dry",
                cell.name
            );
        }
    }

    assert!(
        (resting.transform.origin.y - layout.freeboard).abs() <= 0.01,
        "at her freeboard"
    );
    let later = schedule.pose_at(hit + Ticks::from_seconds(120.0));
    assert!(later.sink > 0.0, "deeper once holed");
    assert_ne!(
        later.transform.basis,
        Basis::IDENTITY,
        "and leaning as her water lies"
    );
    let mut wet = 0;
    for (index, cell) in cells.iter().enumerate() {
        let mut lowest = f64::INFINITY;
        for corner in 0..4 {
            let at = Vec3::new(
                if corner & 1 != 0 {
                    cell.high.x
                } else {
                    cell.low.x
                },
                cell.low.y,
                if corner & 2 != 0 {
                    cell.high.z
                } else {
                    cell.low.z
                },
            );
            lowest = SimMath::min(lowest, later.world_height(at));
        }

        if later.levels[index] > lowest + 0.01 {
            wet += 1;
        }
    }

    assert!(wet > 0, "water in her cells");
    let doors: Vec<&String> = later.doors_shut.keys().collect();
    assert!(!doors.is_empty(), "the ship shut her watertight doors");
    let ten = schedule.pose_at(schedule.physics_tick(10.0));
    for door in doors {
        assert_eq!(later.doors_shut[door], 1.0, "{door} shut by 2 min");
        assert!((ten.doors_shut[door] - 0.5).abs() <= 0.01, "{door} at 10 s");
    }
}

#[test]
fn highest_surface_migrates() {
    // The steamer's bow-down scenario: the stern rises as the bow goes, so the high ground
    // moves aft from the bridge to the poop deck.
    let layout = Arc::new(data::layout("steamer"));
    let schedule = steamer_schedule(SEED, None);
    let surfaces = common::deck::surfaces(&layout);
    let times = [60.0, 160.0];
    let expected = [
        data::platform_named(&layout, "bridge"),
        data::platform_named(&layout, "poop deck"),
    ];
    for (at, expected) in times.into_iter().zip(expected) {
        let pose = schedule.pose_at(Ticks::from_seconds(at));
        let highest = surfaces.highest_platform(&pose);
        assert_eq!(highest, expected, "highest at {at} s");
        assert!(!surfaces.flooded(highest, &pose), "and dry at {at} s");
    }
}

/// The steamer's open sea struck by an explicit hit forward, on the suite's seed.
fn struck(from: f64, moment: f64) -> SinkSchedule {
    let layout = data::layout("steamer");
    let mut scenario = data::scenario("steamer_open_sea");
    let mut hit = data::explicit_hit(1, from, 19.0, 1.0, 0.1, 1.5);
    hit.moment = moment;
    scenario.explicit_hit = Some(Arc::new(hit));
    SinkSchedule::new(
        Arc::new(scenario),
        layout.freeboard,
        Some(SeedStreams::derive(SEED, "sink")),
        layout.structure.clone(),
        None,
        None,
        Some(data::root()),
    )
}

#[test]
fn phase_is_named_from_where_she_stands() {
    // Struck forward and sinking by the head: holed, then flooding as a cell takes water, then
    // by the head once her trim passes its mark — each from her pose then.
    let schedule = struck(4.0, 20.0);
    let mut named: Vec<String> = Vec::new();
    let mut tick = 0;
    while tick < schedule.end_tick() {
        let phase = schedule.phase_at(tick);
        if named.last() != Some(&phase) {
            named.push(phase.clone());
        }

        let pose = schedule.pose_at(tick);
        if phase == "By the head" {
            assert!(
                pose.trim_deg >= SinkSchedule::TRIMMED_DEG,
                "tick {tick}: trimmed"
            );
        }

        // Tick by tick round the hit, every second after.
        tick += if tick < schedule.hit_tick() + Ticks::RATE {
            1
        } else {
            Ticks::RATE
        };
    }

    assert_eq!(named[0], "", "nothing before the hit");
    assert_eq!(named[1], "Holed", "then holed");
    assert_eq!(named[2], "Flooding", "then flooding");
    assert!(
        named.iter().any(|phase| phase == "By the head"),
        "and by the head: {named:?}"
    );
    assert!(
        !named.iter().any(|phase| phase == "By the stern"),
        "never by the stern"
    );
}

#[test]
fn her_leans_are_read_as_her_pose_has_them_without_building_it() {
    // The phase banner asks her leans every frame (#410): read alone, they are her pose's to
    // the bit, before the hit, through it and every tick after, to past her end.
    let schedule = struck(4.0, 20.0);
    let mut mismatches = Vec::new();
    let mut leaning = 0;
    let until = schedule.end_tick() + Ticks::RATE;
    for tick in 0..until {
        let pose = schedule.posed(tick);
        let leans = schedule.leans_at(tick);
        if leans[0].to_bits() != pose.trim_deg.to_bits()
            || leans[1].to_bits() != pose.heel_deg.to_bits()
        {
            mismatches.push(format!(
                "tick {tick}: [{}, {}] vs {}, {}",
                SimText::num(leans[0]),
                SimText::num(leans[1]),
                SimText::num(pose.trim_deg),
                SimText::num(pose.heel_deg)
            ));
        }

        leaning += i32::from(SimMath::abs(pose.trim_deg) >= SinkSchedule::TRIMMED_DEG);
    }

    assert!(
        mismatches.is_empty(),
        "{}",
        mismatches[..mismatches.len().min(5)].join(", ")
    );
    assert!(
        leaning > Ticks::RATE,
        "she leans past her mark for more than a second"
    );
}

#[test]
fn a_physics_lurch_is_warned_before_it_swings() {
    // Struck forward and sinking by the head, she loses her stability and lurches over as her
    // deck goes under, warned a second or more ahead — the horn players hear, the warning bots
    // read (D10) — and the pose names the lurch while it is telegraphed and while it swings.
    let schedule = struck(6.0, 0.0);
    let mut warned = -1;
    let mut lurched = -1;
    let mut heel = 0.0;
    for tick in 0..schedule.end_tick() {
        for sim_event in schedule.events_at(tick) {
            if sim_event.kind == sim_event::EventKind::ShipLurching && warned == -1 {
                warned = tick;
            } else if sim_event.kind == sim_event::EventKind::ShipLurched && lurched == -1 {
                lurched = tick;
                heel = sim_event.heel_deg;
            }
        }

        if lurched != -1 {
            break;
        }
    }

    assert!(lurched > 0, "she lurches");
    assert!(
        lurched - warned >= Ticks::from_seconds(1.0),
        "warned a second ahead or more"
    );
    assert_ne!(heel, 0.0, "by so many degrees");
    assert_eq!(
        schedule.pose_at(lurched - 1).lurch_warning,
        heel,
        "the pose telegraphs it"
    );
    assert_eq!(
        schedule.pose_at(lurched).lurch,
        heel,
        "and names it as it swings"
    );
}

/// The ticks a schedule's events land on, in order, to its end.
fn event_ticks(schedule: &SinkSchedule) -> Vec<i32> {
    let mut ticks = Vec::new();
    for tick in 0..schedule.end_tick() + 1 {
        for _ in schedule.events_at(tick) {
            ticks.push(tick);
        }
    }

    ticks
}

#[test]
fn the_clock_plays_the_same_sinking_sooner() {
    // A fast match's scenario (MatchConfig.quickened) plays the bake it would have played on
    // its own clock: every moment of it after the hit lands at half the match time — the whole
    // paced clock doubled, its limits too (Q20).
    let layout = data::layout("steamer");
    let structure = Arc::clone(layout.structure.as_ref().expect("her structure"));
    let mut scenario = data::scenario("steamer_open_sea");
    scenario.explicit_hit = Some(Arc::new(data::hit(FAST_HIT)));
    let scenario = Arc::new(scenario);
    let sea = Arc::new(data::sea());
    let chosen = MustSink::given(&structure, &scenario, &sea);
    let quick = MatchConfig::quickened(Some(&scenario), 2.0).expect("quickened");
    let schedules: Vec<SinkSchedule> = [Arc::clone(&scenario), quick]
        .into_iter()
        .map(|played| {
            SinkSchedule::new(
                played,
                layout.freeboard,
                Some(SeedStreams::derive(SEED, "sink")),
                Some(Arc::clone(&structure)),
                Some(Arc::clone(&sea)),
                Some(Arc::clone(&chosen)),
                Some(data::root()),
            )
        })
        .collect();
    let normal = &schedules[0];
    let fast = &schedules[1];
    assert_eq!(
        fast.hit_tick(),
        normal.hit_tick(),
        "the hit stays where it was"
    );
    for seconds in [10.0, 60.0, 600.0] {
        let quick = f64::from(fast.physics_tick(seconds) - fast.hit_tick());
        let paced = f64::from(normal.physics_tick(seconds) - normal.hit_tick()) / 2.0;
        assert!(
            (quick - paced).abs() <= 1.0,
            "physics {seconds} s lands at half the paced time after the hit: {quick}, {paced}"
        );
    }

    let quick = f64::from(fast.end_tick() - fast.hit_tick());
    let paced = f64::from(normal.end_tick() - normal.hit_tick()) / 2.0;
    assert!((quick - paced).abs() <= 1.0, "her end: {quick}, {paced}");
    let normal_events = event_ticks(normal);
    let fast_events = event_ticks(fast);
    assert_eq!(fast_events.len(), normal_events.len(), "the same events");
    for (&quick, &paced) in fast_events.iter().zip(&normal_events) {
        let quick = f64::from(quick - fast.hit_tick());
        let paced = f64::from(paced - normal.hit_tick()) / 2.0;
        assert!((quick - paced).abs() <= 1.0, "an event: {quick}, {paced}");
    }
}

/// The default scenario struck by a fixture hit, carrying a pacing when given, on the
/// steamer.
fn paced(pacing: Option<SinkPacing>, hit: &str) -> SinkSchedule {
    let layout = data::layout("steamer");
    let mut scenario = data::scenario("steamer_open_sea");
    scenario.explicit_hit = Some(Arc::new(data::hit(hit)));
    scenario.pacing = pacing.map(Arc::new);
    SinkSchedule::new(
        Arc::new(scenario),
        layout.freeboard,
        Some(SeedStreams::derive(SEED, "sink")),
        layout.structure.clone(),
        Some(Arc::new(data::sea())),
        None,
        Some(data::root()),
    )
}

fn pacing() -> SinkPacing {
    SinkPacing::load_default(&data::root()).unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn the_sinking_plays_on_its_paced_clock() {
    // Each share of her flooding lands where the pacing's clock plays it, and a tick reads back
    // the physics second it stands at — the shared pacing, or a scenario's own.
    let schedule = paced(None, FAST_HIT);
    let timeline = schedule.timeline().expect("its timeline");
    let sunk = &timeline.sunk;
    let clock = pacing().clock_of(sunk);
    for step in [0, 11, 31, 39] {
        let expected = schedule.hit_tick() + Ticks::from_seconds(clock.match_of(sunk[step]));
        assert_eq!(
            schedule.physics_tick(sunk[step]),
            expected,
            "share {}/40",
            step + 1
        );
        assert!(
            (schedule.physics_at(expected) - sunk[step]).abs() <= 6.0 / f64::from(Ticks::RATE),
            "share {}/40 read back",
            step + 1
        );
    }

    assert_eq!(
        schedule.gone_tick(),
        schedule.physics_tick(timeline.gone_at)
    );
    let mut own = pacing();
    own.length = 300.0;
    let shorter = paced(Some(own), FAST_HIT);
    assert!(
        shorter.gone_tick() < schedule.gone_tick(),
        "a scenario's own pacing"
    );
    assert_eq!(
        paced(None, FAST_HIT).gone_tick(),
        schedule.gone_tick(),
        "the same clock again"
    );
}

#[test]
fn a_lurch_swings_on_the_paced_clock() {
    // A lurch lasts its physics seconds as the clock plays them where it happens.
    let schedule = paced(None, STEEP_HIT);
    let mut lurches = 0;
    for lurch in &schedule.timeline().expect("its timeline").events {
        if lurch.kind != TimelineKind::Lurched {
            continue;
        }

        lurches += 1;
        let tick = schedule.physics_tick(lurch.seconds);
        let ends = schedule.physics_tick(lurch.seconds + lurch.lasts);
        assert_eq!(
            schedule.pose_at(ends - 1).lurch,
            lurch.heel_deg,
            "still swinging"
        );
        assert_ne!(schedule.pose_at(ends).lurch, lurch.heel_deg, "over");
        assert_eq!(schedule.pose_at(tick).lurch, lurch.heel_deg);
    }

    assert!(lurches > 0, "the steep hit lurches her");
}

#[test]
fn a_pose_has_the_flow_through_each_opening_once_she_is_holed() {
    // The timeline's flows, read between the states the tick falls between (SinkTimeline.flow),
    // by the names of her openings; none before the hit.
    let layout = Arc::new(data::layout("steamer"));
    let schedule = match_schedule(&layout);
    let timeline = schedule.timeline().expect("its timeline");
    let hit = schedule.hit_tick();
    assert!(
        schedule.pose_at(hit).flows.is_empty(),
        "nothing flows before the hit"
    );
    let tick = hit + Ticks::from_seconds(120.0);
    let pose = schedule.pose_at(tick);
    assert_eq!(pose.passages, timeline.passages, "her openings, by name");
    assert_eq!(pose.flows.len(), timeline.passages.len());
    let frame = timeline.frame_at(schedule.physics_at(tick));
    let next = (frame + 1).min(timeline.count() - 1);
    let mut flowing = 0;
    for (passage, &flow) in pose.flows.iter().enumerate() {
        assert_eq!(
            flow,
            timeline.flow(frame, next, passage as i32),
            "as the timeline"
        );
        flowing += i32::from(flow > 0.0);
    }

    assert!(flowing > 0, "water passing her openings two minutes on");
}

#[test]
fn a_pose_takes_every_kept_state_s_flows_as_each_reads_alone() {
    // A pose takes its flows as one stretch of the timeline's: at every state she keeps, and
    // past the last, each is what SinkTimeline.flow reads of it alone.
    let layout = Arc::new(data::layout("steamer"));
    let schedule = match_schedule(&layout);
    let timeline = schedule.timeline().expect("its timeline");
    let last = timeline.count() - 1;
    let mut ticks = vec![schedule.end_tick() + Ticks::RATE];
    for frame in 1..timeline.count() {
        ticks.push(schedule.physics_tick(timeline.times[frame as usize]));
    }

    for &tick in &ticks {
        let pose = schedule.pose_at(tick);
        let frame = timeline.frame_at(schedule.physics_at(tick));
        let next = (frame + 1).min(last);
        let read: Vec<f64> = (0..timeline.passages.len() as i32)
            .map(|passage| timeline.flow(frame, next, passage))
            .collect();
        assert_eq!(pose.flows, read, "tick {tick}: as flow reads each");
    }

    assert_eq!(
        timeline.frame_at(schedule.physics_at(ticks[0])),
        last,
        "past her last state"
    );
}

#[test]
fn events_are_pure_in_seed_and_tick() {
    let first = steamer_schedule(1701, None);
    let second = steamer_schedule(1701, None);
    let mut ticks: Vec<i32> = (0..220 * Ticks::RATE).step_by(7).collect();
    ticks.reverse();
    let told: Vec<(Vec<sim_event::EventKind>, Transform3D)> = ticks
        .iter()
        .map(|&tick| (kinds(&first.events_at(tick)), first.pose_at(tick).transform))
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
        assert_eq!(
            kinds(&second.events_at(tick)),
            told[index].0,
            "events at {tick}"
        );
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
    let mut announced = std::collections::HashMap::new();
    for tick in 0..6 * Ticks::RATE {
        for sim_event in schedule.events_at(tick) {
            announced.insert(sim_event.kind, tick);
            assert_eq!(sim_event.seat, -1);
        }
    }

    use sim_event::EventKind as Told;
    assert_eq!(announced[&Told::ShipLurching], Ticks::from_seconds(1.0));
    assert_eq!(announced[&Told::ShipLurched], Ticks::from_seconds(2.0));
    assert_eq!(
        announced[&Told::PlatformCollapsing],
        Ticks::from_seconds(1.0)
    );
    assert_eq!(
        announced[&Told::PlatformCollapsed],
        Ticks::from_seconds(4.0)
    );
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

#[test]
fn highest_platform_reads_the_pose_it_is_handed() {
    let layout = Arc::new(data::layout("steamer"));
    let mut surfaces = common::deck::surfaces(&layout);
    let bridge = data::platform_named(&layout, "bridge");
    let standing = Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY));
    let mut gone = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    gone.collapsed = vec!["bridge".to_string()];
    let gone = Arc::new(gone);
    assert_eq!(surfaces.highest_platform(&standing), bridge);
    assert_ne!(
        surfaces.highest_platform(&gone),
        bridge,
        "gone in the pose, never honoured"
    );
    surfaces.honour(&gone, None, None, false);
    assert_eq!(
        surfaces.highest_platform(&standing),
        bridge,
        "standing in the pose, honoured gone"
    );
}

/// The steamer's scenario turned end for end and side for side: stern down, listing and
/// lurching the other way. The steamer's mast stands forward and tall, so a stern going down
/// lifts it: the mirror sinks deeper to put it under.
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

/// The highest world height, under a pose, of a layout's surfaces.
fn top(layout: &ShipLayout, pose: &ShipPose) -> f64 {
    data::surface_points(layout)
        .into_iter()
        .map(|point| pose.world_height(point))
        .fold(f64::NEG_INFINITY, SimMath::max)
}

#[test]
fn mirrored_scenario_also_goes_under() {
    let layout = data::layout("steamer");
    let mirror = mirrored();
    let schedule = SinkSchedule::new(
        Arc::new(mirror.clone()),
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
            SimMath::sign(swing),
            SimMath::sign(scheduled.event.heel_deg),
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
    assert!(
        top(&layout, &schedule.pose_at(schedule.end_tick())) <= -0.5,
        "all under"
    );
}

#[test]
#[ignore = "needs Faces (P3): MatchSim::create builds her Faces"]
fn mirrored_scenario_s_match_ends_once_she_is_under() {
    // MirroredScenarioAlsoGoesUnder's match.
    let layout = data::layout("steamer");
    let mirror = mirrored();
    let schedule = SinkSchedule::new(
        Arc::new(mirror.clone()),
        layout.freeboard,
        Some(SeedStreams::derive(7, "sink")),
        None,
        None,
        None,
        None,
    );
    let config = Arc::new(sims::config(3, Some(mirror), 7, Some(layout)));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(16.0, 1.8, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.0, 2.5, 0.0), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let mut collapsed = false;
    while !sim.is_over() {
        for sim_event in sims::step_ticks(&mut sim, 1) {
            collapsed = collapsed || sim_event.kind == sim_event::EventKind::PlatformCollapsed;
        }
    }

    assert!(collapsed, "the bridge went");

    // Under at its end, every seat swims and the cold settles it within its meter.
    let settled = schedule.end_tick() + Ticks::from_seconds(common::deck::rules().cold_meter) + 1;
    assert!(sim.state.tick <= settled, "over once she is under");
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
