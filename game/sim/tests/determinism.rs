//! DeterminismTests, from the Godot tests/unit/core/test_determinism.gd: same seed + same input
//! log ⇒ same digest (D4), and FromSnapshot(Snapshot()) continues exactly (D5). The golden
//! transcript itself is `whole_matches.rs`' golden_for_every_platform. Beside them InputFrameTests'
//! ButtonsAreHeldState, the one of that class that plays a match.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::{bots, deck, matches, sims, sinking, snapshots, whole_matches};
use indexmap::IndexMap;
use sim::ai::BotInputSource;
use sim::input_log::InputLog;
use sim::match_args::RunMatch;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::rect2::Rect2;
use sim::ship_platform::ShipPlatform;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::snapshot_field::Snapshot;
use sim::{InputFrame, MatchConfig, MatchRunner, MatchSim, MatchState, Ticks, Vec2, Vec3};

/// The golden match's opening — past the hit, into the flooding — where the checks that play it
/// again stop: twice in process, its replay, its continuation.
const CHECKED_TICKS: i32 = 100 * Ticks::RATE;
const RESUME_EVERY: i32 = 7;
const GOLDEN_SEED: i64 = 1701;

/// The golden match, every seat a bot as `make match` seats them, stopped at CHECKED_TICKS, and its
/// transcript (C#'s `Play()`; each test plays its own, as a runner is not shared across threads).
fn opened() -> (MatchRunner, String) {
    let mut runner = RunMatch::bots_only(&whole_matches::golden_config());
    let text = RunMatch::transcript(&mut runner, CHECKED_TICKS, None, None);
    (runner, text)
}

type Frames<'a> = &'a dyn Fn(i32) -> Vec<Option<InputFrame>>;

fn row(log: &InputLog, tick: i32, seats: i32) -> Vec<Option<InputFrame>> {
    (0..seats).map(|seat| log.frame(tick, seat)).collect()
}

/// Rebuilds a sim from some snapshots at a start and steps it up to a second on, fed frames_at
/// for each tick, failing the test when it leaves the recorded snapshots.
fn continues(
    snapshots_: &[Arc<Snapshot>],
    start: usize,
    config: &Arc<MatchConfig>,
    frames_at: Frames,
) {
    let mut resumed = MatchSim::from_snapshot(&snapshots_[start], config);
    assert_eq!(
        snapshots::differs(
            &resumed.snapshot(),
            &snapshots::without_events(&snapshots_[start])
        ),
        "",
        "tick {start}"
    );
    let most = (Ticks::RATE as usize).min(snapshots_.len() - 1 - start);
    for offset in 1..=most {
        let tick = (start + offset - 1) as i32;
        resumed.step(&frames_at(tick));
        let differs = snapshots::differs(&resumed.snapshot(), &snapshots_[start + offset]);
        assert!(
            differs.is_empty(),
            "continuation from tick {start} diverged at tick {tick}: {differs}"
        );
    }
}

/// Marks what is in flight; true when any of it is.
fn note(in_flight: &[(&str, bool)], covered: &mut IndexMap<String, bool>) -> bool {
    let mut seen = false;
    for (field, value) in in_flight {
        if *value {
            covered.insert((*field).to_string(), true);
            seen = true;
        }
    }

    seen
}

fn covered_of(fields: &[&str]) -> IndexMap<String, bool> {
    fields
        .iter()
        .map(|field| ((*field).to_string(), false))
        .collect()
}

fn all_covered(covered: &IndexMap<String, bool>, told: &str) {
    for (field, value) in covered {
        assert!(*value, "{told} {field} in flight");
    }
}

/// Marks what the snapshot has in flight; true when that is something not seen before.
fn note_coverage(snapshot: &Snapshot, covered: &mut IndexMap<String, bool>) -> bool {
    let mut seen = Vec::new();
    for entry in snapshots::seats(snapshot).iter() {
        if entry["action"].as_i32() != PlayerAction::Idle as i32 {
            seen.push("shove");
        }

        if entry["stagger"].as_i32() > 0 {
            seen.push("stagger");
        }

        if entry["state"].as_i32() == PlayerBody::Airborne as i32 {
            seen.push("airborne");
        }
    }

    let mut fresh = false;
    for field in seen {
        fresh = fresh || !covered[field];
        covered.insert(field.to_string(), true);
    }

    fresh
}

#[test]
fn same_seed_twice_in_process() {
    let (runner, first) = opened();
    let (second_runner, second) = opened();
    assert_eq!(runner.tick(), CHECKED_TICKS, "played to the check's stop");
    assert_ne!(runner.digest.hex(), "");
    assert_eq!(second_runner.digest.hex(), runner.digest.hex());
    assert_eq!(second, first);
    assert_eq!(
        snapshots::differs(&second_runner.snapshot, &runner.snapshot),
        ""
    );
}

#[test]
fn replay_from_log_matches_digest() {
    let (played, _) = opened();
    let config = Arc::clone(&played.sim.config);
    assert!(played.input_log.matches(&config));
    let log = Arc::new(played.input_log.clone());
    let mut replay = MatchRunner::new(MatchSim::create(&config), log.replay_sources());
    while !replay.is_over() && replay.tick() <= played.input_log.last_tick() {
        replay.step();
    }

    assert_eq!(replay.tick(), played.tick());
    assert_eq!(replay.digest.hex(), played.digest.hex());
    assert_eq!(snapshots::differs(&replay.snapshot, &played.snapshot), "");

    let mut changed =
        MatchConfig::from_rules(&matches::match_rules("default"), GOLDEN_SEED, 8, "", None);
    let mut rules = (*changed.rules).clone();
    rules.knockback += 1.0;
    changed.rules = Arc::new(rules);
    assert!(
        !played.input_log.matches(&changed),
        "a log refuses changed numbers"
    );
}

/// C#'s [Category("Slow")]: every seventh tick of the golden opening, rebuilt and continued.
#[test]
fn snapshot_continuation_is_exact() {
    let (played, _) = opened();
    let config = Arc::clone(&played.sim.config);
    let log = Arc::new(played.input_log.clone());

    // Re-run the match from its log, keeping every snapshot.
    let mut replay = MatchRunner::new(MatchSim::create(&config), log.replay_sources());
    let mut kept = vec![Arc::clone(&replay.snapshot)];
    while !replay.is_over() && replay.tick() < played.tick() {
        replay.step();
        kept.push(Arc::clone(&replay.snapshot));
    }

    // From every RESUME_EVERY-th snapshot, and from the first snapshot with each shove, stagger
    // and fall in flight — a fall can be shorter than the stride, and where it lands differs by
    // platform — a sim rebuilt from it must step to the same next second.
    let seats = config.seats;
    let golden_frames = |tick: i32| row(&log, tick, seats);
    let mut covered = covered_of(&["shove", "stagger", "airborne"]);
    for start in 0..kept.len() - 1 {
        if !note_coverage(&kept[start], &mut covered) && start as i32 % RESUME_EVERY != 0 {
            continue;
        }

        continues(&kept, start, &config, &golden_frames);
    }

    // On some platforms the golden match has no fall in flight at any tick, so two walks stand in
    // for one: off the flat deck through its railing's gap into the sea, and off the steamer's poop
    // deck down onto its main deck.
    let mut into_the_sea = sims::sim(2, None, None);
    sims::place(&mut into_the_sea, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let gap = sims::rail_gap(deck::layout("flat_deck").platforms[0].area.end().y);
    sims::place(&mut into_the_sea, 0, Vec3::new(gap.x, 0.0, 3.0), 0.0);
    let mut onto_a_deck = sims::sim(2, None, Some(deck::layout("steamer")));
    sims::place(&mut onto_a_deck, 1, Vec3::new(5.0, 0.0, 4.2), 0.0);
    sims::place(&mut onto_a_deck, 0, Vec3::new(-14.6, 1.2, 1.2), 0.0);
    for (mut fall, way) in [(into_the_sea, Vec2::DOWN), (onto_a_deck, Vec2::RIGHT)] {
        let walk = vec![
            Some(sims::frame(0, way, 0, 0.0)),
            Some(sims::frame(1, Vec2::ZERO, 0, 0.0)),
        ];
        let mut walked = vec![fall.snapshot()];
        for _ in 0..4 * Ticks::RATE {
            if fall.is_over() {
                break;
            }

            fall.step(&walk);
            walked.push(fall.snapshot());
        }

        let walk_frames = |_tick: i32| walk.clone();
        for start in 0..walked.len() - 1 {
            if snapshots::seats(&walked[start])[0]["state"].as_i32() != PlayerBody::Airborne as i32
            {
                continue;
            }

            covered.insert("airborne".into(), true);
            continues(&walked, start, &fall.config, &walk_frames);
        }
    }

    all_covered(&covered, "the match resumes from a");
}

/// The golden match may hold no brace or charge on a platform, so a scripted duel carries them:
/// seat 1 braces, seat 0 charges and breaks the brace, and both spend and wait for stamina, while
/// seat 2, low to start with, braces until it is exhausted — a sim rebuilt from any of it must
/// continue.
#[test]
fn continuation_through_brace_charge_and_stamina() {
    let rules = deck::rules();
    let mut sim = sims::sim(3, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(
        &mut sim,
        1,
        Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
        180.0,
    );
    sims::place(&mut sim, 2, Vec3::new(-5.0, 0.0, 0.0), 0.0);
    sim.state.seats[2].stamina = rules.brace_drain;
    let press_at = Ticks::from_seconds(rules.charge_threshold);
    let release_at = press_at + Ticks::from_seconds(rules.charge_full);
    let duel = |tick: i32| {
        let shove = if tick >= press_at && tick < release_at {
            InputFrame::SHOVE
        } else {
            0
        };
        let brace = if tick < 2 * Ticks::RATE {
            InputFrame::BRACE
        } else {
            0
        };
        vec![
            Some(sims::frame(0, Vec2::ZERO, shove, 0.0)),
            Some(sims::frame(1, Vec2::ZERO, brace, 180.0)),
            Some(sims::frame(2, Vec2::ZERO, InputFrame::BRACE, 0.0)),
        ]
    };
    let mut played = vec![sim.snapshot()];
    for tick in 0..4 * Ticks::RATE {
        sim.step(&duel(tick));
        played.push(sim.snapshot());
    }

    let mut covered = covered_of(&[
        "brace",
        "charge",
        "charged shove",
        "regen wait",
        "exhaustion",
    ]);
    for start in 0..played.len() - 1 {
        let mut seen = false;
        for entry in snapshots::seats(&played[start]).iter() {
            let action = entry["action"].as_i32();
            let in_flight = [
                ("brace", entry["bracing"].as_bool()),
                ("charge", action == PlayerAction::Charge as i32),
                (
                    "charged shove",
                    action == PlayerAction::Active as i32 && entry["charge"].as_i32() > 0,
                ),
                ("regen wait", entry["stamina_wait"].as_i32() > 0),
                ("exhaustion", entry["exhausted"].as_bool()),
            ];
            seen = note(&in_flight, &mut covered) || seen;
        }

        if seen {
            continues(&played, start, &sim.config, &duel);
        }
    }

    all_covered(&covered, "the duel resumes from a");
}

/// The golden match may climb nowhere on a platform, so a scripted scene carries the sea: beside a
/// deck 0.4 m out of it, seat 0 swims, climbs, is shoved back in by seat 1 — both frozen in the
/// hit-stop — and climbs out again to dry off, while seat 2 drops in from 2 m, dunks and floats
/// up, the ship lurches, and a roof over the deck collapses under seat 3 — a sim rebuilt from any
/// of it must continue.
#[test]
fn continuation_through_swimming_and_climbing() {
    let mut layout = sims::low_deck(0.4);
    layout.platforms.push(ShipPlatform {
        name: "roof".into(),
        area: Rect2::new(Vec2::new(6.0, -2.0), Vec2::new(3.0, 4.0)),
        height: 1.0,
        ..ShipPlatform::default()
    });
    let scenario = sinking::with_events(
        sinking::calm(),
        vec![
            sinking::lurch(1.0, 5.0, 3.0, 1.0),
            sinking::collapse(2.0, "roof", 0.5),
        ],
    );
    let config = Arc::new(sims::config(4, Some(scenario), 1, Some(layout)));
    let mut sim = MatchSim::create(&config);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 4.6), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 3.4), 90.0);
    sims::place(&mut sim, 2, Vec3::new(-6.0, 2.0, 5.5), 0.0);
    sims::place(&mut sim, 3, Vec3::new(7.5, 1.0, 0.0), 0.0);
    let scene = |tick: i32| {
        let shove = if tick == 4 { InputFrame::SHOVE } else { 0 };
        vec![
            Some(sims::frame(0, Vec2::new(0.0, -1.0), 0, -90.0)),
            Some(sims::frame(1, Vec2::ZERO, shove, 90.0)),
            Some(sims::frame(2, Vec2::ZERO, 0, 0.0)),
            Some(sims::frame(3, Vec2::ZERO, 0, 0.0)),
        ]
    };
    let mut played = vec![sim.snapshot()];
    for tick in 0..4 * Ticks::RATE {
        sim.step(&scene(tick));
        played.push(sim.snapshot());
    }

    let mut covered = covered_of(&[
        "swim",
        "climb",
        "dunk",
        "knock back",
        "drying off",
        "hit-stop",
        "lurch",
        "fall from a collapse",
    ]);
    let rules = Arc::clone(&sim.config.rules);
    for start in 0..played.len() - 1 {
        let mut seen = false;
        let pose = sim.schedule.pose_at(start as i32);
        for entry in snapshots::seats(&played[start]).iter() {
            let vel = entry["vel"].as_vec3();
            let state = entry["state"].as_i32();
            let swimming = state == PlayerBody::Swimming as i32;
            let in_flight = [
                ("swim", swimming),
                ("climb", entry["climb"].as_i32() > 0),
                ("dunk", swimming && vel.y != 0.0),
                ("knock back", swimming && entry["stagger"].as_i32() > 0),
                (
                    "drying off",
                    state == PlayerBody::Grounded as i32
                        && entry["cold"].as_f64() < rules.cold_meter,
                ),
                ("hit-stop", entry["hitstop"].as_i32() > 0),
                ("lurch", pose.lurch != 0.0),
                (
                    "fall from a collapse",
                    !pose.collapsed.is_empty() && state == PlayerBody::Airborne as i32,
                ),
            ];
            seen = note(&in_flight, &mut covered) || seen;
        }

        if seen {
            continues(&played, start, &sim.config, &scene);
        }
    }

    all_covered(&covered, "the scene resumes from a");
}

/// Whether a bonus is lost to the sea (#311) within the second after a start of some snapshots:
/// the stretch a continuation from it plays through (Continues).
fn lost_within(kept: &[Arc<Snapshot>], start: usize) -> bool {
    let last = (start + Ticks::RATE as usize).min(kept.len() - 1);
    (start + 1..=last).any(|at| {
        snapshots::events(&kept[at])
            .iter()
            .any(|event| event["kind"].as_i32() == EventKind::BonusLost as i32)
    })
}

/// The golden match may take no bonus, or spend no Double life, on a platform, so a scripted scene
/// carries them (#310, #311): bonuses come to two holds under the flat deck on a jittered plan,
/// seat 0 beside the first hold's spot takes each that comes there, the sea floods both 3 s in and
/// takes any lying in the second, and seat 1, swimming on the last of its cold with a Double life,
/// spends it — a sim rebuilt from any of it must continue.
#[test]
fn continuation_with_bonuses_in_play() {
    let mut made = sims::config(
        2,
        Some(sims::flooding(3.0)),
        GOLDEN_SEED,
        Some(sims::below_decks(2)),
    );
    made.bonus_rules = Some(Arc::new(matches::bonus_rules_of(0.5, 1.0, 0.4, 2, None)));
    let config = Arc::new(made);
    let mut sim = MatchSim::create(&config);
    sims::place(
        &mut sim,
        0,
        sims::hold_spot(0) - Vec3::new(0.9, 0.0, 0.0),
        0.0,
    );
    sims::swim(&mut sim, 1, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sim.state.seats[1].bonuses = vec![0];
    sim.state.seats[1].cold = 1.0;
    let scene = |tick: i32| {
        let grab = if tick % 20 == 0 { InputFrame::GRAB } else { 0 };
        vec![
            Some(sims::frame(0, Vec2::ZERO, grab, 0.0)),
            Some(sims::frame(1, Vec2::ZERO, 0, 90.0)),
        ]
    };
    let mut played = vec![sim.snapshot()];
    for tick in 0..4 * Ticks::RATE {
        sim.step(&scene(tick));
        played.push(sim.snapshot());
    }

    let mut covered = covered_of(&[
        "aboard",
        "taken",
        "lost ahead",
        "spare unspent",
        "spare spent",
    ]);
    for start in 0..played.len() - 1 {
        let seats = snapshots::seats(&played[start]);
        let in_flight = [
            ("aboard", !played[start]["bonuses"].as_records().is_empty()),
            ("taken", !seats[0]["bonuses"].as_ints().is_empty()),
            ("lost ahead", lost_within(&played, start)),
            ("spare unspent", !seats[1]["bonuses"].as_ints().is_empty()),
            (
                "spare spent",
                seats[1]["bonuses"].as_ints().is_empty() && !seats[1]["out"].as_bool(),
            ),
        ];
        if note(&in_flight, &mut covered) {
            continues(&played, start, &config, &scene);
        }
    }

    all_covered(&covered, "the scene resumes from a bonus");
}

/// What a seat's bonus gives it is worked out from the snapshot, never kept beside it (SeatRules,
/// #316): on a deck out of the sea a hair under Strong arms' reach, seat 0 with High jump jumps
/// twice, seat 2 shoves seat 1, which has Steady, and seat 3, swimming with Strong arms, climbs out
/// onto the deck — a sim rebuilt from any tick of it continues exactly.
#[test]
fn continuation_with_each_kinds_edge_in_play() {
    let low = sims::low_deck(matches::strong_arms().climb_reach - 0.05);
    let mut made = sims::config(4, None, GOLDEN_SEED, Some(low));
    let kinds = vec![
        matches::high_jump(),
        matches::steady(),
        matches::strong_arms(),
    ];
    made.bonus_rules = Some(Arc::new(matches::bonus_rules_of(
        600.0,
        45.0,
        0.0,
        2,
        Some(kinds),
    )));
    let config = Arc::new(made);
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(2.0, 0.0, 0.0), 180.0);
    sims::place(&mut sim, 2, Vec3::new(0.9, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 3, Vec3::new(8.0, 0.0, 4.6), 0.0);
    let kind_of = [0, 1, -1, 2];
    for seat in [0, 1, 3] {
        sim.state.seats[seat].bonuses = vec![kind_of[seat]];
    }

    let scene = |tick: i32| {
        let again = tick % Ticks::RATE;
        vec![
            Some(sims::frame(
                0,
                Vec2::ZERO,
                if again == 0 { InputFrame::JUMP } else { 0 },
                0.0,
            )),
            Some(sims::frame(1, Vec2::ZERO, 0, 180.0)),
            Some(sims::frame(
                2,
                Vec2::ZERO,
                if again == 1 { InputFrame::SHOVE } else { 0 },
                0.0,
            )),
            Some(sims::frame(3, Vec2::new(0.0, -1.0), 0, -90.0)),
        ]
    };
    let mut played = vec![sim.snapshot()];
    let mut highest: f64 = 0.0;
    let mut shoved = 0;
    for tick in 0..2 * Ticks::RATE {
        for event in sim.step(&scene(tick)) {
            if event.kind == EventKind::ShoveLanded && event.target == 1 {
                shoved += 1;
            }
        }

        played.push(sim.snapshot());
        highest = SimMath::max(highest, sim.state.seats[0].pos.y);
    }

    assert!(
        highest > config.rules.railing_height,
        "seat 0 jumped over a railing's top"
    );
    assert!(shoved > 0, "seat 1 was shoved");
    assert_eq!(
        sim.state.seats[3].body,
        PlayerBody::Grounded,
        "seat 3 climbed out"
    );
    for start in 0..played.len() - 1 {
        continues(&played, start, &config, &scene);
    }
}

/// Sure footing's slopes are worked out from the snapshot too (SeatRules, #317), and need a tilted
/// deck to show, so a scene of their own carries them: the flat deck lifted clear of the sea lists,
/// over two seconds, from just under the kind's grip angle to a little under its stand limit — 20°
/// to 40° as shipped — while seat 0, with Sure footing, and seat 1, without, stand idle, then walk
/// up the slope: seat 0 holding where seat 1 slides at first, and walking on past the brawl rules'
/// stand limit where seat 1 slides back. A sim rebuilt from any tick of it continues exactly.
#[test]
fn continuation_with_sure_footing_in_play() {
    let sure_footing = matches::sure_footing();
    let from = sure_footing.grip_angle_deg - 2.0;
    let to = sure_footing.stand_limit_deg - 5.0;
    let listing = sinking::scenario_of(&[[0.0, -10.0, 0.0, from], [2.0, -10.0, 0.0, to]], 0.0);
    let mut made = sims::config(2, Some(listing), GOLDEN_SEED, None);
    made.bonus_rules = Some(Arc::new(matches::bonus_rules_of(
        600.0,
        45.0,
        0.0,
        2,
        Some(vec![sure_footing]),
    )));
    let config = Arc::new(made);
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 2.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(8.0, 0.0, 2.0), 0.0);
    sim.state.seats[0].bonuses = vec![0];
    let scene = |tick: i32| {
        let up = if tick >= 4 {
            Vec2::new(0.0, -0.3)
        } else {
            Vec2::ZERO
        };
        vec![
            Some(sims::frame(0, up, 0, -90.0)),
            Some(sims::frame(1, up, 0, -90.0)),
        ]
    };
    let mut played = vec![sim.snapshot()];
    let mut held = false;
    let mut walked_on = false;
    for tick in 0..2 * Ticks::RATE {
        sim.step(&scene(tick));
        played.push(sim.snapshot());
        let sure = sim.state.seats[0].vel;
        let plain = sim.state.seats[1].vel;
        held = held || (sure == Vec3::ZERO && plain.z > 0.0);
        walked_on = walked_on
            || (sim.pose().slope_deg() > config.rules.stand_limit_deg
                && sure.z < 0.0
                && plain.z > 0.0);
    }

    assert!(held, "seat 0 held where seat 1 slid");
    assert!(walked_on, "seat 0 walked up a slope seat 1 slid down");
    for start in 0..played.len() - 1 {
        continues(&played, start, &config, &scene);
    }
}

/// A client resets one sim to snapshot after snapshot (MatchSim.Restore). Restored to a snapshot
/// after running well past it — the bridge down, railings broken that the snapshot has whole — a
/// sim goes on exactly as the match went on from there: the steamer, eight bots, the bridge going
/// early and two railings broken by hand.
#[test]
fn restore_on_a_used_sim_continues_exactly() {
    let sinking = sinking::with_events(
        sinking::fixture_scenario("steamer"),
        vec![sinking::collapse(0.0, "bridge", 1.0)],
    );
    let config = Arc::new(sims::config(
        8,
        Some(sinking),
        GOLDEN_SEED,
        Some(deck::layout("steamer")),
    ));
    let mut runner = MatchRunner::new(
        MatchSim::create(&config),
        BotInputSource::fill(&config, &bots::bot(), 0),
    );
    let mut truth: BTreeMap<i32, Arc<Snapshot>> = BTreeMap::new();
    truth.insert(runner.tick(), Arc::clone(&runner.snapshot));
    let broken_at = 4 * Ticks::RATE;
    while runner.tick() < 14 * Ticks::RATE && !runner.is_over() {
        if runner.tick() == broken_at {
            runner.sim.state.railing_hp[0] = 0.0;
            runner.sim.state.railing_hp[7] = 0.0;
        }

        runner.step();
        truth.insert(runner.tick(), Arc::clone(&runner.snapshot));
    }

    let end = runner.tick();
    let mut used = MatchSim::create(&config);
    let collapse_at = used.schedule.fired(end)[0].at;
    let mut differ = String::new();
    for at in [Ticks::RATE, 5 * Ticks::RATE, 8 * Ticks::RATE] {
        // Broken in the used sim alone: restore must mend it.
        used.state.railing_hp[3] = 0.0;
        while used.state.tick < at + (5 * Ticks::RATE) {
            let frames = row(&runner.input_log, used.state.tick, config.seats);
            used.step(&frames);
        }

        assert!(
            used.pose().collapsed.iter().any(|name| name == "bridge"),
            "the used sim lost the bridge"
        );
        assert!(used.state.broken_railings().contains(&3), "and railing 3");
        let broken = MatchState::broken_in(truth[&at]["railing_hp"].as_amounts());
        assert_eq!(
            broken.contains(&0),
            at > broken_at,
            "tick {at}: as the match had railing 0"
        );
        used.restore(&truth[&at]);
        for tick in at..(at + (2 * Ticks::RATE)).min(end) {
            let frames = row(&runner.input_log, tick, config.seats);
            used.step(&frames);
            let now = used.snapshot();
            if differ.is_empty() && !snapshots::same(&now, &truth[&(tick + 1)]) {
                differ = format!(
                    "restored to {at}, it left the match at {}: {}",
                    tick + 1,
                    snapshots::differs(&now, &truth[&(tick + 1)])
                );
            }
        }
    }

    assert!(
        collapse_at > Ticks::RATE,
        "the first restore is to a ship with its bridge"
    );
    assert_eq!(differ, "", "every continuation is the match's");
}

/// InputFrameTests.ButtonsAreHeldState: holding shove is one press; let go, and the held shove is
/// thrown and recovered from before the next press.
#[test]
fn buttons_are_held_state() {
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    let shove = sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN);
    let mut starts = 0;
    for _ in 0..40 {
        let before = sim.state.seats[0].action;
        sims::step_frame(&mut sim, shove, 1);
        if before != PlayerAction::Windup && sim.state.seats[0].action == PlayerAction::Windup {
            starts += 1;
        }
    }

    assert_eq!(starts, 1, "holding shove is one press");

    // Let go, and the held shove is thrown and recovered from before the next press.
    sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, 0, f64::NAN), 20);
    sims::step_frame(&mut sim, shove, 1);
    assert_eq!(
        sim.state.seats[0].action,
        PlayerAction::Windup,
        "release and press again"
    );
}
