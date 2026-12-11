//! What a bot perceives: the snapshot reaction_ticks old, the bodies its eyes see through no wall,
//! those within earshot through anything, where it last saw the rest, and the pose now; never the
//! schedule's future, which no field of `BotView` can reach.

use crate::common;

use std::sync::Arc;

use common::bots::bot;
use common::snapshots;
use common::{deck, sims, sinking};
use indexmap::IndexMap;
use sim::ai::{BotFloors, BotInputSource, BotProfile, BotView};
use sim::faces::Up;
use sim::seed_streams::SeedStreams;
use sim::sim_event::EventKind;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::FloodCell;
use sim::sinking::iceberg_hit::IcebergHit;
use sim::sinking::ship_power::Power;
use sim::sinking::ship_structure::ShipStructure;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::{
    InputFrame, InputLog, MatchRunner, MatchSim, Rect2, ShipBlocker, ShipLayout, ShipPlatform,
    ShipPose, Ticks, Vec2, Vec3,
};

const SEED: i64 = 1701;

/// A seed whose iceberg strikes the steamer early: 13.3 s in.
const EARLY_HIT_SEED: i64 = 37;

/// Eyes and hearing are a person's: the first-person camera's eye, six metres.
const EYE: f64 = 1.6;
const HEARING: f64 = 6.0;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect2 {
    Rect2::new(Vec2::new(x, y), Vec2::new(w, h))
}

/// A deck 30 × 12 m with a wall 2.5 m tall along x = 0, from side to side but for a doorway 1.1 m
/// wide across z = 4.45.
fn walled() -> ShipLayout {
    ShipLayout {
        freeboard: 3.0,
        platforms: vec![ShipPlatform {
            area: rect(-15.0, -6.0, 30.0, 12.0),
            ..ShipPlatform::default()
        }],
        blockers: [rect(-0.1, -6.0, 0.2, 9.9), rect(-0.1, 5.0, 0.2, 1.0)]
            .into_iter()
            .map(|area| ShipBlocker {
                area,
                top: 2.5,
                ..ShipBlocker::default()
            })
            .collect(),
        spawns: vec![Vec3::ZERO; 4],
        ..ShipLayout::default()
    }
}

fn walled_sim(seats: i32) -> MatchSim {
    MatchSim::create(&Arc::new(sims::config(seats, None, SEED, Some(walled()))))
}

/// Seat 0's view of a sim, shown its snapshot once.
fn view_of(sim: &mut MatchSim) -> BotView {
    view_with(sim, bot())
}

fn view_with(sim: &mut MatchSim, profile: Arc<BotProfile>) -> BotView {
    let mut view = BotView::new(0, profile, BotInputSource::floors_of(&sim.config));
    let snapshot = sim.snapshot();
    view.push(&snapshot, &sim.pose());
    view
}

fn int(record: &Snapshot, key: &str) -> i32 {
    record[key].as_i32()
}

fn seats_in(view: &mut BotView) -> Vec<i32> {
    snapshots::seats(&view.snapshot())
        .iter()
        .map(|entry| int(entry, "seat"))
        .collect()
}

fn same_frame(a: InputFrame, b: InputFrame) -> bool {
    a.move_ == b.move_ && a.look_yaw == b.look_yaw && a.buttons == b.buttons
}

fn pos_of(entry: &Snapshot) -> Vec3 {
    match &entry["pos"] {
        SnapValue::Vec3(at) => *at,
        other => panic!("pos is {other:?}"),
    }
}

/// The first tick two logs part on, below a tick, or None.
fn parted(logs: &[InputLog], until: i32, seats: i32) -> Option<(i32, i32)> {
    for tick in logs[0].first_tick..until {
        for seat in 0..seats {
            let one = logs[0].frame(tick, seat).expect("a frame");
            let other = logs[1].frame(tick, seat).expect("a frame");
            if !same_frame(one, other) {
                return Some((seat, tick));
            }
        }
    }

    None
}

#[test]
fn view_lags_by_reaction_ticks() {
    let delay = bot().reaction_ticks;
    let mut sim = walled_sim(2);
    let mut view = view_of(&mut sim);
    let first = int(&sim.snapshot(), "tick");
    for _ in 0..3 * delay {
        sims::step_frame(&mut sim, sims::frame(0, Vec2::RIGHT, 0, f64::NAN), 1);
        let snapshot = sim.snapshot();
        view.push(&snapshot, &sim.pose());
        let latest = int(&snapshot, "tick");
        assert_eq!(
            int(&view.snapshot(), "tick"),
            first.max(latest - delay),
            "at {latest}"
        );
    }

    let seen_at = pos_of(&snapshots::seats(&view.snapshot())[0]);
    assert!(
        seen_at.x < sim.state.seats[0].pos.x,
        "it sees itself where it was, not is"
    );
}

#[test]
fn view_has_no_future_schedule() {
    // Two steamer matches on one seed, one with a lurch telegraphed at 25 s: until the telegraph,
    // bots that cannot read the schedule's future play them alike.
    let calm = sinking::fixture_scenario("steamer");
    let mut lurching = calm.clone();
    lurching.events.push(sinking::lurch(25.0, -20.0, 3.0, 1.0));
    let mut logs = Vec::new();
    for scenario in [calm, lurching] {
        let config = Arc::new(sims::config(
            6,
            Some(scenario),
            SEED,
            Some(deck::layout("steamer")),
        ));
        let mut runner = MatchRunner::new(
            MatchSim::create(&config),
            BotInputSource::fill(&config, &bot(), 0),
        );
        runner.run(Ticks::from_seconds(23.0));
        let mut source = BotInputSource::new(0, bot(), Arc::clone(&config), None);
        source.observe(&runner.snapshot, &runner.sim.pose());
        assert_eq!(
            source.view.pose().lurch_warning,
            0.0,
            "the warning is not up yet"
        );
        logs.push(runner.input_log);
    }

    let until = logs[0].last_tick() + 1;
    if let Some((seat, tick)) = parted(&logs, until, 6) {
        panic!("seat {seat} acted on the future at tick {tick}");
    }
}

#[test]
fn view_shows_no_hit_before_it_happens() {
    // Two steamer matches on one seed, one struck by the iceberg early: until it strikes, bots
    // play them alike, and a bot sees the strike only once its delayed snapshot reaches that tick.
    let mut struck = sinking::scenario("steamer_open_sea");
    let bands = struck.hit.clone().expect("her hit's bands");
    struck.explicit_hit = Some(Arc::new(IcebergHit::draw(
        &bands,
        &mut SeedStreams::derive(EARLY_HIT_SEED, "sink"),
    )));
    let mut unstruck = struck.clone();
    unstruck.hit = None;
    unstruck.explicit_hit = None;
    let delay = bot().reaction_ticks;
    let mut logs = Vec::new();

    let config = Arc::new(sims::config(
        6,
        Some(struck),
        EARLY_HIT_SEED,
        Some(deck::layout("steamer")),
    ));
    let mut runner = MatchRunner::new(
        MatchSim::create(&config),
        BotInputSource::fill(&config, &bot(), 0),
    );

    // Seat 0's view, shown what the runner shows it (C# reads the bot's own).
    let mut watcher = BotInputSource::new(0, bot(), Arc::clone(&config), None);
    watcher.observe(&runner.snapshot, &runner.sim.pose());
    let struck_at = runner.sim.schedule.hit_tick();
    assert!(
        (0..=15 * Ticks::RATE).contains(&struck_at),
        "the seed's iceberg strikes early"
    );
    let mut seen_at = -1;
    while seen_at == -1 && runner.tick() <= struck_at + delay + 1 {
        runner.step();
        watcher.observe(&runner.snapshot, &runner.sim.pose());
        for event in snapshots::events(&watcher.view.snapshot()).iter() {
            if int(event, "kind") == EventKind::Holed as i32 {
                seen_at = runner.tick();
            }
        }
    }

    // The snapshot after the hit's tick carries it; the view is delay ticks behind.
    assert_eq!(
        seen_at,
        struck_at + 1 + delay,
        "seen as it happened, reaction_ticks late"
    );
    logs.push(runner.input_log);

    let config = Arc::new(sims::config(
        6,
        Some(unstruck),
        EARLY_HIT_SEED,
        Some(deck::layout("steamer")),
    ));
    let mut runner = MatchRunner::new(
        MatchSim::create(&config),
        BotInputSource::fill(&config, &bot(), 0),
    );
    runner.run(struck_at);
    assert!(
        !runner.sim.is_over() && runner.tick() == struck_at,
        "the unstruck match still running when the other is struck"
    );
    logs.push(runner.input_log);

    if let Some((seat, tick)) = parted(&logs, struck_at, 6) {
        panic!("seat {seat} acted on the hit to come at tick {tick}");
    }
}

#[test]
fn view_hides_bodies_behind_walls() {
    let mut sim = walled_sim(4);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, -3.0), 0.0);

    // Behind the wall, out of earshot; on its own side; through the doorway.
    sims::place(&mut sim, 1, Vec3::new(8.0, 0.0, -3.0), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-8.0, 0.0, 5.0), 0.0);
    sims::place(&mut sim, 3, Vec3::new(8.0, 0.0, 4.45), 0.0);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 4.45), 0.0);
    assert_eq!(
        seats_in(&mut view_of(&mut sim)),
        vec![0, 2, 3],
        "the doorway, and its own side"
    );
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, -3.0), 0.0);
    assert_eq!(
        seats_in(&mut view_of(&mut sim)),
        vec![0, 2],
        "the wall hides seat 1, and seat 3 now"
    );

    // The same three with no wall: every one.
    let mut open = MatchSim::create(&Arc::new(sims::config(4, None, SEED, None)));
    for seat in 0..4 {
        open.state.seats[seat].pos = sim.state.seats[seat].pos;
        open.state.seats[seat].surface = 0;
    }

    assert_eq!(seats_in(&mut view_of(&mut open)), vec![0, 1, 2, 3]);
}

#[test]
fn view_hears_bodies_within_six_metres_through_walls() {
    assert_eq!(bot().hearing_m, HEARING);
    assert_eq!(bot().eye_height_m, EYE);
    let mut sim = walled_sim(3);
    sims::place(&mut sim, 0, Vec3::new(-1.0, 0.0, -3.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(HEARING - 1.5, 0.0, -3.0), 0.0);
    sims::place(&mut sim, 2, Vec3::new(HEARING + 0.5, 0.0, -3.0), 0.0);
    let surfaces = deck::surfaces(&sim.config.ship);
    for seat in [1, 2] {
        let eye = Vec3::UP * EYE;
        let them = sim.state.seats[seat].pos + eye;
        assert!(
            !surfaces.line_of_sight(sim.state.seats[0].pos + eye, them, &sim.pose()),
            "walled"
        );
    }

    assert_eq!(
        seats_in(&mut view_of(&mut sim)),
        vec![0, 1],
        "it hears seat 1, not seat 2"
    );
}

#[test]
fn view_remembers_last_seen_for_three_seconds() {
    let mut sim = walled_sim(2);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, -3.0), 0.0);
    let seen_at = Vec3::new(-8.0, 0.0, 5.0) + Vec3::new(-HEARING, 0.0, 0.0);
    sims::place(&mut sim, 1, seen_at, 0.0);
    let hidden_at = Vec3::new(8.0, 0.0, -3.0);
    let mut view = BotView::new(0, bot(), BotInputSource::floors_of(&sim.config));
    let moved = int(&sim.snapshot(), "tick") + Ticks::RATE;
    let memory = Ticks::from_seconds(bot().memory_seconds);
    let mut last_fresh = -1;
    let mut last_held = -1;
    for _ in 0..5 * Ticks::RATE {
        if sim.state.tick == moved {
            sim.state.seats[1].pos = hidden_at;
        }

        let snapshot = sim.snapshot();
        view.push(&snapshot, &sim.pose());
        let seen = view.snapshot();
        for entry in snapshots::seats(&seen).iter() {
            if int(entry, "seat") != 1 {
                continue;
            }

            assert_eq!(
                pos_of(entry),
                seen_at,
                "only ever where it was seen, at {}",
                int(&seen, "tick")
            );
            last_held = int(&seen, "tick");
            if !entry.contains_key(BotView::REMEMBERED) {
                last_fresh = int(&seen, "tick");
            }
        }

        sims::step_ticks(&mut sim, 1);
    }

    assert!(last_fresh > 0, "it saw seat 1");
    assert!(
        last_fresh <= moved,
        "and stopped seeing it once it went behind the wall"
    );
    assert_eq!(
        last_held - last_fresh,
        memory,
        "it remembered for three seconds, and no longer"
    );
}

#[test]
fn view_in_the_dark_sees_no_farther_than_its_dark_sight() {
    // The whole deck one cell nothing lights (SH31): a bot sees a body no farther than its dark
    // sight — past it and past its hearing, not at all — and lit, as far as its eyes go.
    let mut profile = (*bot()).clone();
    profile.hearing_m = 1.0;
    profile.dark_sight_m = 4.0;
    let profile = Arc::new(profile);
    let mut sim = MatchSim::create(&Arc::new(sims::config(3, None, SEED, None)));
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-7.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-4.0, 0.0, 0.0), 0.0);
    let mut structure = ShipStructure::default();
    structure.cells = vec![FloodCell {
        low: Vec3::new(-15.0, -1.0, -6.0),
        high: Vec3::new(15.0, 3.0, 6.0),
        ..FloodCell::default()
    }];
    let structure = Arc::new(structure);
    let mut seen: IndexMap<i32, Vec<i32>> = IndexMap::new();
    for lit in [Power::Dark, Power::Emergency] {
        let mut pose: ShipPose = (*sim.pose()).clone();
        pose.cells = Some(Arc::new(CellMap::new(Arc::clone(&structure))));
        pose.levels = vec![-100.0];
        pose.lit = vec![lit as u8];
        let mut view = BotView::new(
            0,
            Arc::clone(&profile),
            BotInputSource::floors_of(&sim.config),
        );
        let snapshot = sim.snapshot();
        view.push(&snapshot, &Arc::new(pose));
        seen.insert(lit as i32, seats_in(&mut view));
    }

    assert_eq!(
        seen[&(Power::Dark as i32)],
        vec![0, 1],
        "in the dark, 3 m and not 6 m"
    );
    assert_eq!(
        seen[&(Power::Emergency as i32)],
        vec![0, 1, 2],
        "in a dim light, both"
    );
}

/// The cached entry by seat is the one a scan of the perceived snapshot finds, push after push —
/// never the previous snapshot's.
#[test]
fn entry_is_the_perceived_snapshots() {
    let delay = bot().reaction_ticks;
    let mut sim = walled_sim(2);
    let mut view = view_of(&mut sim);
    let mut last_seen = Vec3::INF;
    let mut moved = 0;
    for _ in 0..3 * delay {
        sims::step_frame(&mut sim, sims::frame(1, Vec2::RIGHT, 0, f64::NAN), 1);
        let snapshot = sim.snapshot();
        view.push(&snapshot, &sim.pose());
        let seen = view.snapshot();
        for wanted in [0, 1, 2] {
            let scanned = snapshots::seats(&seen)
                .iter()
                .find(|entry| int(entry, "seat") == wanted)
                .cloned();
            let cached = view.entry(wanted);
            match scanned {
                None => assert!(cached.is_none(), "seat {wanted} is in no snapshot"),
                Some(scanned) => assert!(
                    cached.is_some_and(|cached| Arc::ptr_eq(&cached, &scanned)),
                    "seat {wanted} at {}",
                    int(&seen, "tick")
                ),
            }
        }

        let at = pos_of(&view.entry(1).expect("seat 1"));
        if at != last_seen {
            moved += 1;
        }

        last_seen = at;
    }

    assert!(
        moved > delay,
        "the entry served follows each new delayed snapshot"
    );
}

/// A seat that is out, or is in no snapshot, is told so without its view perceiving anyone;
/// its brain then asks nothing more of the view, and plays nothing.
#[test]
fn a_seat_that_is_out_is_known_without_perceiving() {
    let mut sim = walled_sim(2);
    let view = view_of(&mut sim);
    assert!(!view.out(), "seat 0 plays");

    let (snapshot, pose) = (sim.snapshot(), sim.pose());
    let changed = |change: &dyn Fn(&mut Vec<Arc<Snapshot>>)| {
        let mut copy = snapshots::deep(&snapshot);
        let mut seats: Vec<Arc<Snapshot>> = snapshots::seats(&copy).to_vec();
        change(&mut seats);
        copy.insert("seats".to_string(), SnapValue::Records(Arc::new(seats)));
        Arc::new(copy)
    };
    let view_of = |shown: &Arc<Snapshot>| {
        let mut view = BotView::new(0, bot(), BotInputSource::floors_of(&sim.config));
        view.push(shown, &pose);
        view
    };
    let out = changed(&|seats| {
        let mut mine = (*seats[0]).clone();
        mine.insert("out".to_string(), SnapValue::Bool(true));
        seats[0] = Arc::new(mine);
    });
    assert!(view_of(&out).out(), "seat 0 is out");
    let gone = changed(&|seats| {
        seats.remove(0);
    });
    assert!(view_of(&gone).out(), "seat 0 is in no snapshot");

    let mut source = BotInputSource::new(0, bot(), Arc::clone(&sim.config), None);
    source.observe(&out, &pose);
    let frame = source.next_frame(1).expect("a frame");
    let nothing = InputFrame::new(0, 1, sim::Vec2i::ZERO, 0, 0);
    assert!(same_frame(frame, nothing));
}

/// The piece and frame the bot stood on are its entry's in the delayed snapshot of the latest
/// push, not of the push before.
#[test]
fn footing_follows_each_push() {
    let delay = bot().reaction_ticks;
    let mut sim = sims::sim(1, None, None);
    let pose = sim.pose();
    let _ = sim.snapshot();
    let mut view = BotView::new(0, bot(), BotInputSource::floors_of(&sim.config));
    let ups = [Up::Deck as i32, Up::Keel as i32, Up::Port as i32];
    for tick in 0..delay + 6 {
        let piece = tick % 2;
        let mut me = Snapshot::new();
        me.insert("seat".into(), SnapValue::Int(0));
        me.insert("piece".into(), SnapValue::Int(piece));
        let mut pushed = Snapshot::new();
        pushed.insert("tick".into(), SnapValue::Int(tick));
        pushed.insert(
            "seats".into(),
            SnapValue::Records(Arc::new(vec![Arc::new(me)])),
        );
        pushed.insert(
            "up".into(),
            SnapValue::Ints(Arc::new(vec![
                ups[(tick % 3) as usize],
                ups[((tick + 1) % 3) as usize],
            ])),
        );
        view.push(&Arc::new(pushed), &pose);
        let held = 0.max(tick - delay);
        let expected = BotFloors::footing(held % 2, ups[((held + (held % 2)) % 3) as usize]);
        assert_eq!(view.up(), expected, "after the push of {tick}");
    }
}
