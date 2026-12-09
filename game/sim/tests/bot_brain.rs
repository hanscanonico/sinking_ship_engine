//! BotBrainTests, from the Godot tests/unit/ai/test_bot_brain.gd: a bot is a player (D10) — it
//! only sends input frames, plays the same on the same seed, finds its way, keeps off the edges,
//! braces, charges, rides a lurch and swims out.

mod common;

use std::sync::Arc;

use common::bots::{self, BotMatch};
use common::{deck, sims, sinking, snapshots};
use sim::ai::bot_brain::Intent;
use sim::ai::{BotInputSource, BotProfile};
use sim::input_source::InputSource;
use sim::player_state::{Cause, PlayerAction, PlayerBody};
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec2i::Vec2i;
use sim::{
    InputFrame, MatchConfig, MatchRunner, MatchSim, ShipLayout, SinkScenario, Ticks, Vec2, Vec3,
};

const SEED: i64 = 1701;

fn profile() -> Arc<BotProfile> {
    bots::bot()
}

/// The normal profile without its lapses: for what a bot does when it does not slip.
fn steady() -> Arc<BotProfile> {
    let mut profile = bots::tier("normal");
    profile.mistake_rate = 0.0;
    Arc::new(profile)
}

fn config_of(
    seats: i32,
    sinking: Option<SinkScenario>,
    seed: i64,
    layout: Option<ShipLayout>,
) -> Arc<MatchConfig> {
    Arc::new(sims::config(seats, sinking, seed, layout))
}

/// A bots-only match on a config; the runner is the one loop (D13).
fn bots_of(config: &Arc<MatchConfig>, profile: &Arc<BotProfile>) -> MatchRunner {
    MatchRunner::new(
        MatchSim::create(config),
        BotInputSource::fill(config, profile, 0),
    )
}

fn kinds(events: &[SimEvent]) -> Vec<EventKind> {
    events.iter().map(|event| event.kind).collect()
}

/// Seat 0 a bot of a profile, every other seat one of others or standing still.
fn with_bot(
    sim: MatchSim,
    profile: Arc<BotProfile>,
    others: Vec<Box<dyn InputSource>>,
) -> MatchRunner {
    let seats = sim.config.seats;
    let mut sources: Vec<Box<dyn InputSource>> = vec![Box::new(BotInputSource::new(
        0,
        profile,
        Arc::clone(&sim.config),
        None,
    ))];
    let mut others = others.into_iter();
    for _ in 1..seats {
        sources.push(
            others
                .next()
                .unwrap_or_else(|| sims::still(1).pop().unwrap()),
        );
    }

    MatchRunner::new(sim, sources)
}

#[test]
fn bot_only_emits_input_frames() {
    let config = config_of(3, None, SEED, None);
    let mut runner = bots_of(&config, &profile());
    runner.run(60);
    let mut source = BotInputSource::new(1, profile(), Arc::clone(&config), None);
    let shown = Arc::clone(&runner.snapshot);
    source.observe(&shown, &runner.sim.pose());
    let seen = snapshots::deep(&shown);
    let before = runner.sim.snapshot();
    let frame = source.next_frame(runner.tick()).expect("a frame");
    assert_eq!(frame.seat, 1);
    assert_eq!(frame.tick, runner.tick());
    assert!(
        frame.move_.length_squared()
            <= (InputFrame::AXIS_MAX as i64) * (InputFrame::AXIS_MAX as i64)
    );
    assert_eq!(
        frame.buttons & !(InputFrame::SHOVE | InputFrame::BRACE),
        0,
        "shove and brace only"
    );
    assert_eq!(
        snapshots::differs(&runner.snapshot, &seen),
        "",
        "the bot leaves what it saw alone"
    );
    assert_eq!(
        snapshots::differs(&runner.sim.snapshot(), &before),
        "",
        "and the match too"
    );
}

#[test]
fn bot_is_deterministic_per_seed() {
    let config = config_of(4, Some(sinking::fixture_scenario("flat")), SEED, None);
    let mut first = bots_of(&config, &profile());
    let mut second = bots_of(&config, &profile());
    first.run(40 * Ticks::RATE);
    second.run(40 * Ticks::RATE);
    assert_eq!(second.digest.hex(), first.digest.hex());
    for tick in first.input_log.first_tick..first.input_log.last_tick() + 1 {
        for seat in 0..config.seats {
            let a = first.input_log.frame(tick, seat).expect("a frame");
            let b = second.input_log.frame(tick, seat).expect("a frame");
            assert!(
                a.move_ == b.move_ && a.look_yaw == b.look_yaw && a.buttons == b.buttons,
                "seat {seat} differs at tick {tick}"
            );
        }
    }

    // Each bot rolls only its own stream: another seed moves the headings.
    let reseeded_config = config_of(4, Some(sinking::fixture_scenario("flat")), SEED + 1, None);
    let mut reseeded = bots_of(&reseeded_config, &profile());
    reseeded.run(40 * Ticks::RATE);
    assert_ne!(reseeded.digest.hex(), first.digest.hex());
}

/// What a seat's brain answers to one view of a sim as it stands.
fn first_move(sim: &mut MatchSim, seat: i32) -> Vec2 {
    let mut source = BotInputSource::new(seat, profile(), Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    source
        .next_frame(sim.state.tick)
        .expect("a frame")
        .move_
        .to_vec2()
}

#[test]
fn bot_gets_uphill_of_its_target_past_the_grip_angle() {
    let grip = deck::rules().grip_angle_deg;

    // Starboard down, so uphill is toward port (-z). The same bot, the same target and the same
    // heading roll each time; only the heel and the bot's side change.
    let mut moves = Vec::new();
    for heeled in [
        Vec2::new(grip - 4.0, 1.0),
        Vec2::new(grip + 4.0, 1.0),
        Vec2::new(grip + 4.0, -1.0),
    ] {
        let mut sim = sims::sim(2, Some(sims::tilted(0.0, heeled.x)), None);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, heeled.y), 0.0);
        sims::place(&mut sim, 1, Vec3::new(-6.0, 0.0, 0.0), 0.0);
        moves.push(first_move(&mut sim, 0));
    }

    let held = moves[0];
    let steep = moves[1];
    let already_uphill = moves[2];
    let aim_error = SimMath::deg_to_rad(profile().aim_error_deg + 1.0);
    assert!(
        held.angle_to(Vec2::new(2.0, -1.0)).abs() < aim_error,
        "gripping: straight at it"
    );
    assert!(
        steep.angle() < held.angle() - SimMath::deg_to_rad(15.0),
        "steep: round its uphill side"
    );
    assert!(
        already_uphill.angle_to(Vec2::new(2.0, 1.0)).abs() < aim_error,
        "uphill: straight"
    );
}

#[test]
fn bot_keeps_off_a_railing_gap_unless_lined_up() {
    let edge = deck::layout("flat_deck").platforms[0].area.end().y;
    let gap = sims::rail_gap(edge);

    // Inside edge_margin of the starboard edge, and alone, so nothing to walk at.
    let near = edge - (profile().edge_margin_m * 0.8);
    let mut railed = sims::sim(1, None, None);
    sims::place(&mut railed, 0, Vec3::new(-8.0, 0.0, near), 0.0);
    assert_eq!(
        first_move(&mut railed, 0),
        Vec2::ZERO,
        "a railing between it and the sea: safe"
    );

    let mut open = sims::sim(1, None, None);
    sims::place(&mut open, 0, Vec3::new(gap.x, 0.0, near), 0.0);
    assert!(
        first_move(&mut open, 0).y < 0.0,
        "level with the gap: backs off from it"
    );

    // Its target stands between it and the gap: the shove is lined up, so it goes in.
    let mut lined_up = sims::sim(2, None, None);
    sims::place(&mut lined_up, 0, Vec3::new(gap.x, 0.0, near), 0.0);
    let reach = deck::rules().body_radius * 2.0;
    sims::place(&mut lined_up, 1, Vec3::new(gap.x, 0.0, near + reach), 0.0);
    assert!(
        first_move(&mut lined_up, 0).y > 0.0,
        "lined up: walks at the target, toward the gap"
    );
}

#[test]
fn bot_finds_its_way_up_to_its_target() {
    // On the steamer, abaft the deckhouse, its only target standing still on the bridge: round
    // the deckhouse, up to the boat deck, up to the bridge.
    let layout = deck::layout("steamer");
    let bridge = bots::platform_named(&layout, "bridge");
    let height = layout.platforms[bridge as usize].height;
    let config = config_of(2, None, SEED, Some(layout));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(-10.5, 0.0, 2.5), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, height, 0.0), 0.0);
    let mut runner = with_bot(sim, profile(), Vec::new());
    let mut reached = false;
    for _ in 0..30 * Ticks::RATE {
        runner.step();
        if runner.sim.state.seats[0].surface == bridge {
            reached = true;
            break;
        }
    }

    assert!(reached, "the bot climbed to the bridge");
}

/// The last tick, of 300 seconds of a runner's sinking, any spot edge_margin inside the deck was
/// still dry.
fn last_dry(runner: &MatchRunner, config: &MatchConfig) -> i32 {
    let area = config.ship.platforms[0].area.grow(-profile().edge_margin_m);
    let mut last_dry = -1;
    for tick in 0..300 * Ticks::RATE {
        let pose = runner.sim.schedule.pose_at(tick);
        for corner in [
            area.position,
            area.end(),
            Vec2::new(area.position.x, area.end().y),
        ] {
            if !runner
                .sim
                .surfaces
                .borrow()
                .wet(Vec3::new(corner.x, 0.0, corner.y), &pose)
            {
                last_dry = tick;
            }
        }
    }

    last_dry
}

#[test]
fn lone_bot_stays_dry_while_it_can() {
    let config = config_of(1, Some(sinking::fixture_scenario("flat")), SEED, None);
    let mut runner = bots_of(&config, &steady());
    sims::place(&mut runner.sim, 0, Vec3::ZERO, 0.0);
    let events = runner.run(300 * Ticks::RATE);
    let bot = runner.sim.state.seats[0].clone();
    assert!(bot.is_out(), "the sea takes everyone in the end");

    // The last moment any spot edge_margin inside the deck was still dry — over the whole
    // sinking, not just while the bot was in.
    let last_dry = last_dry(&runner, &config);
    assert_eq!(bot.out_cause, Cause::Cold);
    assert!(
        !kinds(&events).contains(&EventKind::Fell),
        "the sea came up over the deck under it"
    );
    assert!(
        bot.out_tick > last_dry - Ticks::RATE,
        "it held out until the deck ran out"
    );
}

#[test]
fn a_lone_bot_stays_out_of_the_sea_from_every_spawn() {
    // Alone on the steamer as it starts to sink, the shipped normal bot — lapses and all — from
    // each spawn: nobody to go at, so it makes for the high ground, round the boat deck's stairs
    // and past the gaps in the railings. Within the first minute no floor it can reach floods but
    // the hold's, which it climbs out of in time.
    let layout = deck::layout("steamer");
    let sinking = sinking::fixture_scenario("steamer");
    for spawn in layout.spawns.clone() {
        let config = config_of(1, Some(sinking.clone()), SEED, Some(layout.clone()));
        let mut runner = bots_of(&config, &profile());
        sims::place(&mut runner.sim, 0, spawn, 0.0);
        let entered = runner
            .run(60 * Ticks::RATE)
            .iter()
            .find(|event| event.kind == EventKind::EnteredWater)
            .map_or(-1, |event| event.tick);
        assert_eq!(entered, -1, "from {spawn:?}: in the sea at tick {entered}");
    }
}

#[test]
fn a_normal_bots_lapse_never_walks_it_into_the_sea() {
    // The normal bot lapsing half the time — a second's random walk every other second or so — on
    // the flat deck as it sinks: its lapses keep off the water and the deck's open ends, so it
    // holds out as long as a steady one, until the deck runs out.
    let mut lapsing = bots::tier("normal");
    lapsing.mistake_rate = 0.5;
    let config = config_of(1, Some(sinking::fixture_scenario("flat")), SEED, None);
    let mut runner = bots_of(&config, &Arc::new(lapsing));
    sims::place(&mut runner.sim, 0, Vec3::ZERO, 0.0);
    let events = runner.run(300 * Ticks::RATE);
    let bot = runner.sim.state.seats[0].clone();
    let last_dry = last_dry(&runner, &config);
    assert!(
        !kinds(&events).contains(&EventKind::Fell),
        "no lapse walked it off the deck"
    );
    assert_eq!(bot.out_cause, Cause::Cold);
    assert!(
        bot.out_tick > last_dry - Ticks::RATE,
        "it held out until the deck ran out"
    );
}

fn flat(a: Vec3, b: Vec3) -> f64 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

#[test]
fn two_bots_in_the_pocket_by_the_boat_ramp_find_the_way_out() {
    // The bow going down, the sea a few metres forward: two bots in the pocket between the
    // deckhouse's forward wall, the side of the starboard stair up to the boat deck and the hatch.
    // The way up to the poop lies straight across the stair's side; the way out is round — through
    // the deckhouse, or the long way about the hatch.
    let layout = deck::layout("steamer");
    let sinking = sinking::scenario_of(&[[0.0, 2.6, 7.0, -3.0], [30.0, 3.35, 10.0, -5.0]], 0.0);
    let mut sim = MatchSim::create(&config_of(2, Some(sinking), SEED, Some(layout)));
    let pocket = Vec3::new(3.4, 0.0, 1.5);
    sims::place(&mut sim, 0, pocket, 180.0);
    sims::place(&mut sim, 1, Vec3::new(3.5, 0.0, 0.6), 0.0);
    let config = Arc::clone(&sim.config);
    let sources: Vec<Box<dyn InputSource>> = vec![
        Box::new(BotInputSource::new(0, steady(), Arc::clone(&config), None)),
        Box::new(BotInputSource::new(1, steady(), Arc::clone(&config), None)),
    ];
    let mut runner = MatchRunner::new(sim, sources);
    let mut seen = Vec::new();
    let mut got_out = false;
    while !got_out && runner.tick() < 15 * Ticks::RATE {
        seen.extend(kinds(&runner.step()));
        got_out = (0..2).all(|seat| flat(runner.sim.state.seats[seat].pos, pocket) > 4.0);
    }

    assert!(got_out, "both got out of the pocket");

    // Up on the poop deck they may fight it out; on the way there, nobody went in.
    assert!(
        !seen.contains(&EventKind::EnteredWater),
        "and neither went into the sea"
    );
}

/// Every look a seat's brain sends over so many ticks, shown the same view of a sim each time,
/// with a profile's knobs.
fn looks(sim: &mut MatchSim, seat: i32, profile: Arc<BotProfile>, ticks: i32) -> Vec<i32> {
    let mut source = BotInputSource::new(seat, profile, Arc::clone(&sim.config), None);
    let mut looks = Vec::new();
    for tick in 0..ticks {
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        looks.push(source.next_frame(tick).expect("a frame").look_yaw);
    }

    looks
}

#[test]
fn bot_looks_toward_its_target() {
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::new(-4.0, 0.0, 1.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-7.0, 0.0, -2.0), 0.0);
    let looks = looks(&mut sim, 0, profile(), Ticks::RATE);
    let toward = Vec2::new(-3.0, -3.0).angle();
    let last = *looks.last().unwrap();
    let off = SimMath::angle_difference(InputFrame::yaw_angle(last), toward);
    assert!(
        off.abs() < SimMath::deg_to_rad(profile().aim_error_deg + 0.1),
        "it looks at its target"
    );
    assert_ne!(looks[0], last, "having turned to do it");
}

#[test]
fn bot_turn_rate_is_capped_by_its_profile() {
    // Its target is right behind it: half a turn to make.
    for turn_rate_deg in [profile().turn_rate_deg, 90.0] {
        let mut turning = bots::tier("normal");
        turning.turn_rate_deg = turn_rate_deg;
        let aim_error_deg = turning.aim_error_deg;
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, Vec3::new(-3.0, 0.0, 0.0), 0.0);
        let looks = looks(&mut sim, 0, Arc::new(turning), 3 * Ticks::RATE);
        let most = turn_rate_deg / 360.0 * InputFrame::YAW_STEPS as f64 / Ticks::RATE as f64;
        let mut fastest = 0;
        let mut previous = sim.state.seats[0].last_look;
        for &look in &looks {
            let turn = SimMath::pos_mod(look - previous, InputFrame::YAW_STEPS);
            fastest = fastest.max(turn.min(InputFrame::YAW_STEPS - turn));
            previous = look;
        }

        assert!(
            (fastest as f64 - most).abs() <= 0.5,
            "{turn_rate_deg}°/s: never faster"
        );
        let behind = SimMath::angle_difference(
            InputFrame::yaw_angle(*looks.last().unwrap()),
            std::f64::consts::PI,
        );
        assert!(
            behind.abs() < SimMath::deg_to_rad(aim_error_deg + 0.1),
            "and it gets there"
        );
    }
}

/// The normal profile with its reads forced: brace_read and charge_read. It spars no more, as
/// once the ship founders: a charge is a charge.
fn reading(brace: f64, charge: f64) -> Arc<BotProfile> {
    let mut profile = bots::tier("normal");
    profile.mistake_rate = 0.0;
    profile.brace_read = brace;
    profile.charge_read = charge;
    profile.spar_margin_m = 0.0;
    Arc::new(profile)
}

/// A snapshot with seat 0's entry changed so.
fn with_seat_0(seen: &Snapshot, key: &str, value: SnapValue) -> Arc<Snapshot> {
    let mut copy = snapshots::deep(seen);
    let mut seats = (*snapshots::seats(&copy)).clone();
    let mut me: Snapshot = (*seats[0]).clone();
    me.insert(key.into(), value);
    seats[0] = Arc::new(me);
    copy.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
    Arc::new(copy)
}

#[test]
fn bot_braces_against_a_facing_windup() {
    let rules = deck::rules();

    // Seat 0 winds up a shove that would land on the bot, seat 1, which faces away — its own shove
    // could not land, so a brace is its answer.
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(
        &mut sim,
        1,
        Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
        0.0,
    );
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    assert_eq!(sim.state.seats[0].action, PlayerAction::Windup);
    let winding = sim.snapshot();

    // The same windup turned away from the bot, and the same one thrown and spent.
    let turned = with_seat_0(&winding, "facing", SnapValue::Double(std::f64::consts::PI));
    let spent = with_seat_0(
        &winding,
        "action",
        SnapValue::Int(PlayerAction::Recovery as i32),
    );
    let cases = ["reads it", "no read", "turned away", "spent"];
    let seen = [Arc::clone(&winding), Arc::clone(&winding), turned, spent];
    let mut answers = std::collections::HashMap::new();
    for (index, case) in cases.iter().enumerate() {
        let read = if *case == "no read" { 0.0 } else { 1.0 };
        let mut source = BotInputSource::new(1, reading(read, 0.0), Arc::clone(&sim.config), None);
        source.observe(&seen[index], &sim.pose());
        answers.insert(*case, source.next_frame(sim.state.tick).expect("a frame"));
    }

    // Read again and again, it stands still and turns, at its turn rate, to look at the shover:
    // the brace covers where it looks.
    let mut reader = BotInputSource::new(1, reading(1.0, 0.0), Arc::clone(&sim.config), None);
    let mut looks = Vec::new();
    for tick in 0..Ticks::RATE {
        reader.observe(&winding, &sim.pose());
        let frame = reader.next_frame(sim.state.tick + tick).expect("a frame");
        assert_eq!(frame.buttons, InputFrame::BRACE, "braced");
        assert_eq!(frame.move_, Vec2i::ZERO, "still");
        looks.push(frame.look_yaw);
    }

    assert_eq!(answers["reads it"].buttons, InputFrame::BRACE, "it braces");
    assert_ne!(looks[0], *looks.last().unwrap(), "turning");
    assert_eq!(
        *looks.last().unwrap(),
        InputFrame::quantize_yaw(std::f64::consts::PI),
        "to look at the shover"
    );
    assert_eq!(answers["no read"].buttons, 0, "without the read, no brace");
    assert_eq!(
        answers["turned away"].buttons, 0,
        "a windup that would miss, no brace"
    );
    assert_eq!(
        answers["spent"].buttons, 0,
        "a shove already thrown, no brace"
    );
}

#[test]
fn a_bot_climbing_out_does_not_brace() {
    let rules = deck::rules();

    // Seat 0 winds up a shove that would land on the bot, seat 1, in the forward hold. With the
    // hold's floor well above the sea the bot braces; with it within the climb margin it keeps
    // climbing — rooted, it would drown there.
    let bot_at = Vec3::new(9.0, -2.6, -2.0);
    let shover_at = bot_at - Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0);
    let cases = ["dry", "climbing"];
    let floor_above_sea = [1.8, profile().climb_margin_m * 0.5];
    let mut braced = [false; 2];
    for index in 0..2 {
        let layout = deck::layout("steamer");
        let sink = layout.freeboard + bot_at.y - floor_above_sea[index];
        let sinking = sinking::scenario_of(&[[0.0, sink, 0.0, 0.0]], 0.0);
        let mut sim = sims::sim(2, Some(sinking), Some(layout));
        sims::place(&mut sim, 0, shover_at, 0.0);
        sims::place(&mut sim, 1, bot_at, 0.0);
        sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
            1,
        );
        assert_eq!(
            sim.state.seats[0].action,
            PlayerAction::Windup,
            "{}",
            cases[index]
        );
        let mut source = BotInputSource::new(1, reading(1.0, 0.0), Arc::clone(&sim.config), None);
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        braced[index] = source
            .next_frame(sim.state.tick)
            .expect("a frame")
            .is_held(InputFrame::BRACE);
    }

    assert!(braced[0], "it braces on a dry floor");
    assert!(!braced[1], "climbing out, it does not stop to brace");
}

#[test]
fn bot_charges_a_bracing_target() {
    let rules = deck::rules();

    // The bot, seat 0, faces seat 1 in reach; seat 1 braces facing it.
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(
        &mut sim,
        1,
        Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
        180.0,
    );
    let brace = sims::frame(1, Vec2::ZERO, InputFrame::BRACE, 180.0);
    sims::step_frame(&mut sim, brace, 1);
    assert!(sim.state.seats[1].bracing);
    let mut source = BotInputSource::new(0, reading(0.0, 1.0), Arc::clone(&sim.config), None);
    let mut held = 0;
    while !sim.state.seats[1].is_staggered() && held <= 2 * Ticks::RATE {
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        let frame = source.next_frame(sim.state.tick).expect("a frame");
        if frame.is_held(InputFrame::SHOVE) {
            held += 1;
        }

        sim.step(&[Some(frame), Some(brace)]);
    }

    let target = &sim.state.seats[1];
    assert_eq!(
        held,
        Ticks::from_seconds(rules.charge_full),
        "held for a full charge"
    );
    assert!(target.is_staggered(), "the charge broke the brace");
    assert!((sims::sent(target).length() - rules.charged_knockback).abs() <= 0.0001);
}

#[test]
fn lone_bot_climbs_out_before_its_floor_floods() {
    // Alone on the steamer as it sinks, from the forward hold — the first room to flood — and from
    // a cabin aft: the bot is out of the lower deck before the sea reaches the room it started in.
    let layout = deck::layout("steamer");
    let sinking = sinking::fixture_scenario("steamer");
    for start in [Vec3::new(8.0, -2.6, -2.0), Vec3::new(-7.0, -2.6, 2.8)] {
        let room = layout.room_at(start, 0.01);
        assert_ne!(room, -1, "{start:?} is in a room");
        let config = config_of(1, Some(sinking.clone()), SEED, Some(layout.clone()));
        let mut runner = bots_of(&config, &profile());
        sims::place(&mut runner.sim, 0, start, 0.0);

        // The first tick any corner of that room's floor is under.
        let area = layout.rooms[room as usize].area;
        let corners = [
            area.position,
            area.end(),
            Vec2::new(area.position.x, area.end().y),
            Vec2::new(area.end().x, area.position.y),
        ];
        let mut floods = -1;
        for tick in 0..150 * Ticks::RATE {
            let pose = runner.sim.schedule.pose_at(tick);
            for corner in corners {
                if floods == -1
                    && runner
                        .sim
                        .surfaces
                        .borrow()
                        .wet(Vec3::new(corner.x, -2.6, corner.y), &pose)
                {
                    floods = tick;
                }
            }
        }

        let name = &layout.rooms[room as usize].name;
        assert!(floods > 0, "{name} floods");
        runner.run(floods);
        let bot = &runner.sim.state.seats[0];
        assert!(!bot.is_out(), "{name}: still in when its floor floods");
        assert!(bot.pos.y >= 0.0, "{name}: up out of the lower deck by then");
    }
}

#[test]
fn bot_leaves_the_bridge_on_the_collapse_warning() {
    let layout = deck::layout("steamer");
    let scenario =
        sinking::with_events(sinking::calm(), vec![sinking::collapse(5.0, "bridge", 3.0)]);
    let bridge = bots::platform_named(&layout, "bridge");
    let config = config_of(1, Some(scenario), SEED, Some(layout));
    let mut runner = bots_of(&config, &profile());
    sims::place(&mut runner.sim, 0, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    runner.run(Ticks::from_seconds(2.0));
    assert_eq!(
        runner.sim.state.seats[0].surface, bridge,
        "it holds the high ground until the warning"
    );
    runner.run(Ticks::from_seconds(3.0));
    let bot = &runner.sim.state.seats[0];
    assert_ne!(bot.surface, bridge, "off the bridge before it goes");
    assert!(bot.pos.y < 4.0, "down off the bridge's ramp too");
    runner.run(Ticks::from_seconds(5.0));
    assert!(!runner.sim.state.seats[0].is_out());
}

#[test]
fn bot_avoids_the_low_rail_on_a_lurch_warning() {
    // Port goes down: a bot by the port rail walks to starboard while the lurch is telegraphed, and
    // braces through the swing — never jumps.
    let scenario = sinking::with_events(
        sims::tilted(2.0, 0.0),
        vec![sinking::lurch(2.0, -20.0, 3.0, 1.0)],
    );
    let config = config_of(1, Some(scenario), SEED, None);
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -2.5), 0.0);
    let mut source = BotInputSource::new(0, profile(), Arc::clone(&config), None);
    let start_z = sim.state.seats[0].pos.z;
    let mut braced = 0;
    let mut jumped = false;
    while sim.state.tick < Ticks::from_seconds(5.0) {
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        let frame = source.next_frame(sim.state.tick).expect("a frame");
        sim.step(&[Some(frame)]);
        if sim.pose().lurch != 0.0 && frame.is_held(InputFrame::BRACE) {
            braced += 1;
        }

        jumped = jumped || frame.is_held(InputFrame::JUMP);
        if sim.state.tick == Ticks::from_seconds(2.0) {
            assert!(
                sim.state.seats[0].pos.z > start_z + 0.5,
                "away from the port rail"
            );
        }
    }

    assert!(braced > Ticks::RATE, "braced through the swing");
    assert!(!jumped, "and never jumped");
    assert!(!sim.state.seats[0].is_out());
}

/// A seat that presses one way from a tick on, and stands still before it.
struct Pressing {
    seat: i32,
    from_tick: i32,
    toward: Vec2,
}

impl InputSource for Pressing {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let pressed = if tick >= self.from_tick {
            self.toward
        } else {
            Vec2::ZERO
        };
        Some(InputFrame::new(
            self.seat,
            tick,
            InputFrame::quantize(pressed),
            0,
            0,
        ))
    }
}

#[test]
fn swimming_bot_heads_for_a_climbable_edge() {
    // Three metres out from the flat deck's side, the deck 0.4 m out of the sea.
    let config = config_of(2, None, SEED, Some(sims::low_deck(0.4)));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 7.0), 0.0);
    assert!(first_move(&mut sim, 0).y < 0.0, "it swims for the side");
    let mut runner = with_bot(sim, profile(), Vec::new());
    let events = runner.run(Ticks::from_seconds(config.rules.cold_meter));
    let bot = &runner.sim.state.seats[0];
    assert_eq!(
        bot.body,
        PlayerBody::Grounded,
        "and climbs out before the cold takes it"
    );
    assert_eq!(bot.surface, 0);
    assert!(kinds(&events).contains(&EventKind::ClimbedOut));
}

#[test]
fn swimming_bot_climbs_a_boarding_ladder() {
    // Over the steamer's side at the start, the main deck 3.4 m up: only the ladder reaches it.
    let layout = deck::layout("steamer");
    let config = config_of(
        2,
        Some(sinking::scenario("steamer_open_sea")),
        SEED,
        Some(layout.clone()),
    );
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 1, Vec3::new(-17.0, 1.2, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(5.0, 0.0, 8.0), 0.0);
    let mut runner = with_bot(sim, profile(), Vec::new());
    let events = runner.run(Ticks::from_seconds(config.rules.cold_meter + 3.0));
    let bot = &runner.sim.state.seats[0];
    assert!(!bot.is_out(), "the cold did not take it");
    assert_eq!(bot.body, PlayerBody::Grounded);
    let climbed = sims::of(&events, EventKind::ClimbedOut);
    assert_eq!(climbed.len(), 1, "it climbed out once");
    if !climbed.is_empty() {
        assert_eq!(
            deck::name_of(&layout, climbed[0].surface),
            "main deck",
            "up the ladder"
        );
    }
}

#[test]
fn deck_bot_shoves_a_climber_back() {
    // Seat 0 swims beside the flat deck, 0.4 m out of the sea, and after a second presses in to
    // climb out; the bot stands on the deck within its guard range. It spars no more, as once the
    // ship founders: a sparring bot lets a climber up.
    let config = config_of(2, None, SEED, Some(sims::low_deck(0.4)));
    let mut sim = MatchSim::create(&config);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 4.6), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 2.4), 90.0);
    let mut guard = bots::tier("normal");
    guard.spar_margin_m = 0.0;
    let sources: Vec<Box<dyn InputSource>> = vec![
        Box::new(Pressing {
            seat: 0,
            from_tick: Ticks::RATE,
            toward: Vec2::new(0.0, -1.0),
        }),
        Box::new(BotInputSource::new(
            1,
            Arc::new(guard),
            Arc::clone(&config),
            None,
        )),
    ];
    let mut runner = MatchRunner::new(sim, sources);
    let mut knocked: Vec<SimEvent> = Vec::new();
    let mut climbed = false;
    for _ in 0..3 * Ticks::RATE {
        for event in runner.step() {
            if event.kind == EventKind::KnockedBackIn {
                knocked.push(event.clone());
            }

            climbed = climbed || (event.kind == EventKind::ClimbedOut && knocked.is_empty());
        }

        if !knocked.is_empty() {
            break;
        }
    }

    assert!(!climbed, "the climber never got up");
    assert_eq!(knocked.len(), 1, "the bot shoved it back in");
    assert_eq!(knocked[0].seat, 0);
    assert_eq!(knocked[0].credit, 1);
}

#[test]
fn lurch_far_from_the_low_side_keeps_place_and_target() {
    // Port goes down; the bot, five metres from the port side, is after a seat far aft. It carries
    // on after it through the warning — no walk for the high side — and braces where it stands
    // through the swing.
    let scenario = sinking::with_events(
        sims::tilted(2.0, 0.0),
        vec![sinking::lurch(2.0, -20.0, 3.0, 1.0)],
    );
    let mut sim = MatchSim::create(&config_of(2, Some(scenario), SEED, None));
    sims::place(&mut sim, 0, Vec3::new(4.0, 0.0, 1.0), 180.0);
    sims::place(&mut sim, 1, Vec3::new(-12.0, 0.0, 1.0), 0.0);
    let mut duel = BotMatch::new(sim, steady());
    let warned_at = Ticks::from_seconds(1.0);
    let swing_at = Ticks::from_seconds(2.0);
    duel.run(warned_at);
    let warned_x = duel.seat().pos.x;
    let mut braced = 0;
    while duel.sim.state.tick < Ticks::from_seconds(5.0) {
        duel.step();
        let tick = duel.sim.state.tick;
        assert_eq!(duel.bot.brain.target, 1, "its target, kept at {tick}");
        let bot = duel.seat();
        assert!(
            (bot.pos.z - 1.0).abs() <= 0.5,
            "not off to the high side at {tick}"
        );
        if tick == swing_at {
            assert!(
                bot.pos.x < warned_x - 1.0,
                "it went on after its target in the warning"
            );
        }

        if duel.sim.pose().lurch != 0.0 && duel.seat().bracing {
            braced += 1;
        }
    }

    assert!(
        braced > Ticks::RATE,
        "braced where it stood through the swing"
    );
    assert!(!duel.seat().is_out());
}

#[test]
fn bracing_bot_lets_go_to_step_back_from_the_edge() {
    let rules = deck::rules();
    let mut layout = deck::layout("flat_deck");
    layout.railings = Vec::new();

    // Seat 1 winds up at the bot, seat 0, from beside it; the bot stands half a metre from an open
    // edge. Rooted in a brace it would stay there: it steps back instead.
    let mut sim = MatchSim::create(&config_of(2, None, SEED, Some(layout)));
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 3.5), 180.0);
    sims::place(
        &mut sim,
        1,
        Vec3::new(-((rules.body_radius * 2.0) + 0.3), 0.0, 3.5),
        0.0,
    );
    sims::step_frame(
        &mut sim,
        sims::frame(1, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    let mut source = BotInputSource::new(0, reading(1.0, 0.0), Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    let frame = source.next_frame(sim.state.tick).expect("a frame");
    assert_eq!(source.brain.does, Intent::Brace, "it read the windup");
    assert!(
        !frame.is_held(InputFrame::BRACE),
        "but braces not at the edge"
    );
    assert!(frame.move_vector().y < 0.0, "it steps back from it");
}

/// A seat that braces every tick, looking astern (toward -x).
struct Bracing {
    seat: i32,
}

impl InputSource for Bracing {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        Some(InputFrame::new(
            self.seat,
            tick,
            Vec2i::ZERO,
            InputFrame::BRACE,
            InputFrame::YAW_STEPS / 2,
        ))
    }
}

#[test]
fn bot_never_presses_a_shove_into_its_own_recovery() {
    // A braced seat in reach takes a tap without flying off, so the bot could shove it again at
    // once — but its view of itself is reaction_ticks old. Tapping, or charging, no press it makes
    // comes while it is still busy with its last: each one is heeded. A full charge breaks the
    // brace and sends the seat flying, over a railing it may be, which ends the bout: a charging
    // bot is held to a second press, a tapping one to more.
    let rules = deck::rules();
    for charge_read in [0.0, 1.0] {
        let mut sim = sims::sim(2, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(
            &mut sim,
            1,
            Vec3::new((rules.body_radius * 2.0) + 0.3, 0.0, 0.0),
            180.0,
        );
        let others: Vec<Box<dyn InputSource>> = vec![Box::new(Bracing { seat: 1 })];
        let mut runner = with_bot(sim, reading(0.0, charge_read), others);
        let mut presses = 0;
        let mut unheeded = 0;
        let mut charged = false;
        for _ in 0..4 * Ticks::RATE {
            let (busy, before) = {
                let bot = &runner.sim.state.seats[0];
                (
                    bot.action != PlayerAction::Idle || bot.is_staggered(),
                    bot.last_buttons,
                )
            };
            runner.step();
            let bot = &runner.sim.state.seats[0];
            if (bot.last_buttons & InputFrame::SHOVE) != 0 && (before & InputFrame::SHOVE) == 0 {
                presses += 1;
                unheeded += i32::from(busy);
            }

            charged = charged || bot.action == PlayerAction::Charge;
        }

        let least = if charge_read > 0.0 { 2 } else { 3 };
        assert!(
            presses >= least,
            "charge read {charge_read}: it kept shoving"
        );
        assert_eq!(
            unheeded, 0,
            "charge read {charge_read}: and every press was heeded"
        );
        assert_eq!(
            charged,
            charge_read > 0.0,
            "charge read {charge_read}: charging on the read"
        );
    }
}

#[test]
fn swimmer_swims_round_to_a_way_out_it_cannot_reach_straight() {
    // The sea 1.5 m under the main deck, the forward hold flooded: under the deck's overhang beside
    // the hold, the hold's side stands across every straight swim to a way out. Round the
    // overhang's edge, the starboard boarding ladder is one.
    let layout = deck::layout("steamer");
    let rules = deck::rules();
    let sinking = sinking::scenario_of(&[[0.0, layout.freeboard - 1.5, 0.0, 0.0]], 0.0);
    let config = config_of(2, Some(sinking), SEED, Some(layout));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 1, Vec3::new(-17.0, 1.2, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(6.0, 0.0, 4.4), 0.0);
    let swimmer = sim.state.seats[0].clone();
    let reach = swimmer.cold * rules.swim_speed;
    assert!(
        sim.surfaces
            .borrow()
            .nearest_climb(
                swimmer.pos,
                &sim.pose(),
                &rules,
                reach,
                rules.climb_reach,
                0.0
            )
            .is_none(),
        "no way straight out"
    );
    let mut runner = with_bot(sim, profile(), Vec::new());
    let events = runner.run(Ticks::from_seconds(rules.cold_meter + 2.0));
    let climbed = sims::of(&events, EventKind::ClimbedOut);
    assert!(
        !runner.sim.state.seats[0].is_out(),
        "the cold did not take it"
    );
    assert_eq!(climbed.len(), 1, "it climbed out");
}

#[test]
fn bot_is_not_pinned_in_the_bay_between_the_boat_deck_ramps() {
    // In the bay forward of the deckhouse, between the hatch and the starboard ramp up to the boat
    // deck, its target up on the boat deck: it finds the ramp's foot.
    let layout = deck::layout("steamer");
    let boat_deck = bots::platform_named(&layout, "boat deck");
    let mut sim = sims::sim(2, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(5.0, 0.0, 1.5), 180.0);
    sims::place(&mut sim, 1, Vec3::new(1.0, 2.5, 2.5), 0.0);
    let mut runner = with_bot(sim, steady(), Vec::new());
    let mut reached = false;
    for _ in 0..10 * Ticks::RATE {
        runner.step();
        if runner.sim.state.seats[0].surface == boat_deck {
            reached = true;
            break;
        }
    }

    assert!(reached, "up on the boat deck");
}

#[test]
fn bot_leaving_the_bridge_does_not_dither_at_the_ramp_foot() {
    // Off the bridge on its collapse warning, down its ramp to the boat deck: from the ramp's foot
    // the bot keeps going one way, never back and forth. Her level and lifted clear of the sea, so
    // nothing of her is under water: at rest on her waterline the stokehold's floor (#74) stands in
    // the sea, and the bot, seeing a share of her flooded, would walk a narrower margin than this
    // test is about.
    let layout = deck::layout("steamer");
    let boat_deck = bots::platform_named(&layout, "boat deck");
    let scenario = sinking::with_events(
        sims::tilted(0.0, 0.0),
        vec![sinking::collapse(5.0, "bridge", 3.0)],
    );
    let mut sim = MatchSim::create(&config_of(2, Some(scenario), SEED, Some(layout)));
    sims::place(&mut sim, 0, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-17.5, 1.2, -2.5), 0.0);
    // Going at the seat on her main deck, wherever it stands (bots::goes_at_anyone): the way
    // there from the ramp's foot is what this is about.
    let going = Arc::new(bots::goes_at_anyone((*steady()).clone()));
    let mut runner = with_bot(sim, going, Vec::new());
    while runner.sim.state.seats[0].surface != boat_deck
        && runner.sim.state.tick < Ticks::from_seconds(6.0)
    {
        runner.step();
    }

    assert_eq!(
        runner.sim.state.seats[0].surface, boat_deck,
        "down on the boat deck"
    );
    let mut reversals = 0;
    let mut last = Vec2::ZERO;
    let from = runner.sim.state.seats[0].pos;
    for _ in 0..2 * Ticks::RATE {
        runner.step();
        let frame = runner
            .input_log
            .frame(runner.sim.state.tick - 1, 0)
            .expect("a frame");
        let move_ = frame.move_vector();
        if move_ != Vec2::ZERO && last != Vec2::ZERO && move_.dot(last) < 0.0 {
            reversals += 1;
        }

        if move_ != Vec2::ZERO {
            last = move_;
        }
    }

    assert!(reversals <= 1, "no dithering");
    assert!(
        runner.sim.state.seats[0].pos.distance_to(from) > 2.0,
        "it got clear of the ramp's foot"
    );
}
