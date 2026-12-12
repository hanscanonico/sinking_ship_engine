//! Ours (ADR 0118), for the reference's TimelineStreamTests: each player bakes the match's
//! sinking itself, as the offline game does, and plays it only when its timeline's digest is the
//! one BEGIN carried; the server bakes its own off the beat, and its match waits for the players.

// The reference streams the server's timeline to clients that never bake; here no timeline
// travels, so what its tests held the stream to is held to the bake: the server's sinking to
// the byte, a wrong digest refused, and her pose the server's however late in the match.

use crate::common;
use crate::room_fixtures::{default_rules, with, Made, Player, RoomFixtures};
use crate::rooms::Walking;
use net::{ClientState, PlayedMatch, Refusal, RoomPhase};
use sim::fleet::Fleet;
use sim::input_source::IdleSource;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::sink_timeline::SinkTimeline;
use sim::snapshot_field::field;
use sim::ticks::Ticks;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a test waits for a bake on the server's thread before it fails.
const BAKE_WAIT: Duration = Duration::from_secs(60);

/// The match a client began since a mark, if it has.
fn began(fixture: &mut RoomFixtures, player: Player, mark: usize) -> Option<Arc<MatchConfig>> {
    fixture
        .begun(player, mark)
        .first()
        .map(|(config, _)| Arc::clone(config))
}

/// Beats until a client has begun its match, its server baking off the beat.
fn beat_until_began(fixture: &mut RoomFixtures, player: Player, mark: usize) -> Arc<MatchConfig> {
    let waited = Instant::now();
    loop {
        fixture.beat(1);
        if let Some(config) = began(fixture, player, mark) {
            return config;
        }

        assert!(waited.elapsed() < BAKE_WAIT, "the match began");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// The server's sinking of a client's room.
fn served(fixture: &mut RoomFixtures, player: Player) -> Arc<SinkSchedule> {
    let room = fixture.room(player);
    Arc::clone(&room.host.as_ref().expect("a match on").runner.sim.schedule)
}

/// The default match's rules on a ship of the fleet, in her open sea, seated as she may be.
fn rules_on(ship: &str) -> MatchRules {
    let root = common::data_root();
    let fleet = Fleet::new(&root, None);
    let mut rules = default_rules().copy();
    let layout = fleet.layout(ship).unwrap().expect("a ship of the fleet");
    rules.seats = rules.seats.min(layout.max_seats);
    rules.ship = Some(Arc::new(layout));
    rules.sinking = Some(Arc::new(fleet.scenario(ship).unwrap().expect("her sea")));
    rules
}

/// Two schedules alike: her pose and water on every so many ticks of her sinking, and its own.
fn assert_same_sinking(mine: &SinkSchedule, theirs: &SinkSchedule, from: i32) {
    assert_eq!(
        mine.hit_tick(),
        theirs.hit_tick(),
        "struck when the server strikes her"
    );
    let start_x = |of: &SinkSchedule| of.hit().unwrap().start_x;
    assert_eq!(start_x(mine), start_x(theirs), "where it strikes her");
    let area = |of: &SinkSchedule| of.damage().unwrap().area();
    assert_eq!(area(mine), area(theirs), "and as hard");
    assert_eq!(
        [mine.gone_tick(), mine.end_tick()],
        [theirs.gone_tick(), theirs.end_tick()]
    );
    let stride = ((theirs.end_tick() - from) / 97).max(1);
    let mut tick = from;
    while tick <= theirs.end_tick() + stride {
        let (pose, served) = (mine.pose_at(tick), theirs.pose_at(tick));
        assert_eq!(pose.transform, served.transform, "tick {tick}: her pose");
        assert_eq!(pose.levels, served.levels, "tick {tick}: her water");
        assert_eq!(mine.events_at(tick).len(), theirs.events_at(tick).len());
        tick += stride;
    }
}

/// ClientPlaysTheHostsTimeline: the client's sinking, baked here, is the server's to the byte.
#[test]
fn client_bakes_the_hosts_sinking() {
    let mut fixture = RoomFixtures::new();
    let player = fixture.room_of(1)[0];
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    fixture.beat(1);
    let config = began(&mut fixture, player, mark).expect("the match began");
    let host = served(&mut fixture, player);
    let paced = fixture.match_rules.sinking.as_ref().unwrap().clock;
    assert_eq!(config.scenario.clock, paced, "paced, as the server says");
    let choice = config.sinking().expect("a sinking");
    assert!(!choice.received, "the client's sinking is its own");
    assert!(config.bake_steps() > 0, "baked here");
    let timeline = choice.timeline.as_ref().expect("its timeline");
    assert!(timeline.is_whole(), "all of it");
    let baked = host.timeline().unwrap();
    assert_eq!(
        timeline.digest(),
        baked.digest(),
        "the server's, to the byte"
    );
    let schedule = config.schedule();
    assert_same_sinking(&schedule, &host, 0);

    // And plays it: the client's prediction runs on the sinking it baked.
    let mut played = fixture.client(player).play(Some(Box::new(IdleSource)));
    for _ in 0..Ticks::RATE {
        played.step();
        fixture.beat(1);
    }

    assert!(
        Arc::ptr_eq(&played.client.sim.schedule, &schedule),
        "the prediction reads it"
    );
    let at = field(played.client.view(), "tick").as_i32();
    assert!(at >= Ticks::RATE / 2, "and the match plays on: tick {at}");
}

/// MismatchedTimelineIsRefused: a sinking baked to another digest than BEGIN's is refused, and
/// the client hangs up; untouched, the same match is played.
#[test]
fn a_sinking_baked_to_another_digest_is_refused() {
    let mut spoiling = RoomFixtures::made(Made {
        spoil: true,
        ..Made::default()
    });
    let refused = spoiling.room_of(1)[0];
    let mark = spoiling.mark(refused);
    spoiling.client(refused).start_match();
    spoiling.beat(2);
    assert!(
        began(&mut spoiling, refused, mark).is_none(),
        "the match never begins"
    );
    let client = spoiling.client(refused);
    assert_eq!(client.state, ClientState::Closed, "the client hangs up");
    assert_eq!(
        client.close_reason,
        Refusal::Timeline as i32,
        "refusing the sinking"
    );

    let mut fixture = RoomFixtures::new();
    let player = fixture.room_of(1)[0];
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    fixture.beat(2);
    assert!(
        began(&mut fixture, player, mark).is_some(),
        "untouched, it is played"
    );
}

/// The server bakes a match's sinking off the beat: the room starts meanwhile, its players as
/// they wait and BEGIN not yet sent, and every other room steps on.
#[test]
fn a_room_starts_while_its_sinking_bakes_off_the_beat() {
    let mut fixture = RoomFixtures::new();
    fixture.server.bake_on_the_beat(false);
    let first = fixture.room_of(1)[0];
    let mark = fixture.mark(first);
    fixture.client(first).start_match();
    beat_until_began(&mut fixture, first, mark);
    fixture.load(&[first]);
    fixture.beat(1);

    let second = fixture.room_of(1)[0];
    let mark = fixture.mark(second);
    fixture.client(second).start_match();
    fixture.beat(1);
    assert_eq!(fixture.room(second).phase, RoomPhase::Starting, "baking");
    assert!(fixture.logged("baking her sinking"));
    let client = fixture.client(second);
    assert_eq!(client.state, ClientState::Room, "no BEGIN yet");
    assert!(!client.roster.as_ref().unwrap().playing, "nor a match on");
    let tick = |fixture: &mut RoomFixtures| fixture.room(first).host.as_ref().unwrap().tick();
    let before = tick(&mut fixture);
    fixture.beat(3);
    assert_eq!(tick(&mut fixture), before + 3, "the other room steps on");

    beat_until_began(&mut fixture, second, mark);
    assert_eq!(fixture.room(second).phase, RoomPhase::Playing);
    assert_eq!(fixture.client(second).state, ClientState::Playing);
}

/// A client that bakes slowly, a few steps a poll, as a scene spreads its bake over frames: the
/// match waits for it, and it plays from the countdown's first tick.
#[test]
fn a_slow_baker_plays_from_the_first_tick() {
    let mut fixture = RoomFixtures::new();
    let player = fixture.room_of(1)[0];
    fixture.client(player).bake_per_poll = 25;
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    let mut beats = 0;
    while began(&mut fixture, player, mark).is_none() {
        fixture.beat(1);
        beats += 1;
        assert!(beats < 10 * Ticks::RATE, "the bake ends");
        let tick = fixture.room(player).host.as_ref().unwrap().tick();
        assert_eq!(tick, 0, "beat {beats}: the match waits for its player");
        if let Some(baking) = fixture.client(player).baking() {
            assert!(
                baking.bake_steps() <= 2 * 25 * i64::from(beats),
                "a little a poll"
            );
        }
    }

    assert!(beats > 5, "baked over {beats} beats");
    eprintln!("slow baker: baked over {beats} beats");
    let mut played = fixture.client(player).play(Some(Box::new(Walking)));
    for _ in 0..Ticks::RATE {
        played.step();
        fixture.beat(1);
    }

    let room = fixture.room(player);
    let host = room.host.as_ref().unwrap();
    assert!(
        host.tick() >= Ticks::RATE / 2,
        "the match on: tick {}",
        host.tick()
    );
    assert!(
        host.runner.input_log.frame(0, 0).is_some(),
        "its first tick played by the client's frame"
    );
}

/// Over the real data of a ship whose sinking runs to several pages, fast: the client's
/// prediction holds her pose as the server has it past where the reference's first page ended.
#[test]
fn her_pose_is_the_servers_late_in_the_match() {
    let rules = with(|changed| changed.fast = true);
    let mut fixture = RoomFixtures::of(Some(rules), Some(rules_on("barque")));
    let player = fixture.room_of(1)[0];
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    fixture.beat(1);
    let config = began(&mut fixture, player, mark).expect("the match began");
    let fast = fixture.match_rules.fast_clock;
    assert_eq!(config.scenario.clock, fast, "fast, as the server says");
    let host = served(&mut fixture, player);
    let baked = host.timeline().unwrap();
    let page = SinkTimeline::PAGE_STATES;
    assert!(baked.total() > page, "a sinking of more than one page");
    let first_page = host.physics_tick(baked.times[page as usize - 1]);
    assert!(
        first_page < host.end_tick(),
        "her first page ends before she does"
    );

    let mut played = fixture.client(player).play(Some(Box::new(IdleSource)));
    for _ in 0..Ticks::RATE {
        played.step();
        fixture.beat(1);
    }

    let predicted = Arc::clone(&played.client.sim.schedule);
    assert_same_sinking(&predicted, &host, first_page);
    let late = (first_page + host.end_tick()) / 2;
    eprintln!(
        "barque, fast: first page to tick {first_page}, pose checked to {} ({} states)",
        host.end_tick(),
        baked.total()
    );
    assert_eq!(
        predicted.pose_at(late).transform,
        host.pose_at(late).transform,
        "tick {late}, past the first page's {first_page}"
    );
}
