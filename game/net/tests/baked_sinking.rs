//! Ours (ADR 0118), for the reference's TimelineStreamTests: each player bakes the match's
//! sinking itself, as the offline game does, and plays it only when its timeline's digest is the
//! one BEGIN carried; the server bakes its own off the beat, and its match waits for the players.

// The reference streams the server's timeline to clients that never bake; here no timeline
// travels, so what its tests held the stream to is held to the bake: the server's sinking to
// the byte, a wrong digest refused, and her pose the server's however late in the match.

use crate::common;
use crate::room_fixtures::{default_rules, with, Made, Player, RoomFixtures};
use crate::rooms::Walking;
use net::{ClientState, PlayedMatch, Refusal, RoomPhase, ServerRules};
use sim::fleet::Fleet;
use sim::input_source::IdleSource;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::sink_timeline::SinkTimeline;
use sim::snapshot_field::field;
use sim::ticks::Ticks;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

/// The match a client began since a mark, if it has.
fn began(fixture: &mut RoomFixtures, player: Player, mark: usize) -> Option<Arc<MatchConfig>> {
    fixture
        .begun(player, mark)
        .first()
        .map(|(config, _)| Arc::clone(config))
}

/// Has a fixture's server bake off the beat, each bake held until the sender returned sends
/// (or is dropped): a starting room stays so for as many beats as a test likes.
fn hold_bakes(fixture: &mut RoomFixtures) -> Sender<()> {
    let (release, held) = mpsc::channel::<()>();
    let held = Mutex::new(held);
    fixture.server.bake_on_the_beat(false);
    fixture
        .server
        .bake_by(Arc::new(move |config: &MatchConfig| {
            // An error is the sender dropped: every bake let go.
            let _ = held.lock().unwrap().recv();
            config.schedule();
        }));
    release
}

/// Lets every held bake go and waits for them on the next beat.
fn release(fixture: &mut RoomFixtures, release: Sender<()>) {
    drop(release);
    fixture.server.bake_on_the_beat(true);
    fixture.beat(1);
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
    let first = fixture.room_of(1)[0];
    fixture.client(first).start_match();
    fixture.beat(1);
    fixture.load(&[first]);
    fixture.beat(1);

    let held = hold_bakes(&mut fixture);
    let second = fixture.room_of(1)[0];
    let mark = fixture.mark(second);
    fixture.client(second).start_match();
    fixture.beat(1);
    assert_eq!(fixture.room(second).phase, RoomPhase::Starting, "baking");
    assert!(fixture.logged("baking her sinking"));
    assert_eq!(fixture.server.bake_count(), 1);
    let client = fixture.client(second);
    assert_eq!(client.state, ClientState::Room, "no BEGIN yet");
    assert!(!client.roster.as_ref().unwrap().playing, "nor a match on");
    let tick = |fixture: &mut RoomFixtures| fixture.room(first).host.as_ref().unwrap().tick();
    let before = tick(&mut fixture);
    fixture.beat(3);
    assert_eq!(tick(&mut fixture), before + 3, "the other room steps on");
    assert_eq!(
        fixture.room(second).phase,
        RoomPhase::Starting,
        "still baking"
    );

    release(&mut fixture, held);
    assert!(
        began(&mut fixture, second, mark).is_some(),
        "begun once baked"
    );
    assert_eq!(fixture.room(second).phase, RoomPhase::Playing);
    assert_eq!(fixture.server.bake_count(), 0);
}

/// A player leaving a starting room, or hanging up, is struck off as from a waiting one: the
/// match begins without them, the rest told.
#[test]
fn a_starting_room_loses_those_who_go() {
    let mut fixture = RoomFixtures::new();
    let held = hold_bakes(&mut fixture);
    let players = fixture.room_of(3);
    let marks: Vec<usize> = players.iter().map(|player| fixture.mark(*player)).collect();
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.client(players[1]).leave_room();
    fixture.client(players[2]).hang_up();
    fixture.beat(1);
    assert_eq!(fixture.room(players[0]).phase, RoomPhase::Starting);
    assert_eq!(fixture.room(players[0]).members.len(), 1, "both struck off");
    let roster = fixture.client(players[0]).roster.clone().unwrap();
    assert_eq!(roster.players.len(), 1, "and the host told");

    release(&mut fixture, held);
    assert_eq!(
        fixture.begun(players[0], marks[0]).len(),
        1,
        "the host plays"
    );
    for (player, mark) in players[1..].iter().zip(&marks[1..]) {
        assert!(fixture.begun(*player, *mark).is_empty(), "not those gone");
    }

    assert_eq!(fixture.room(players[0]).present().len(), 1);
}

/// Everyone leaving a starting room closes it; its bake runs out, counted until it has.
#[test]
fn a_starting_room_everyone_leaves_is_closed() {
    let mut fixture = RoomFixtures::new();
    let held = hold_bakes(&mut fixture);
    let player = fixture.room_of(1)[0];
    let code = fixture.code_of(player);
    fixture.client(player).start_match();
    fixture.beat(1);
    fixture.client(player).leave_room();
    fixture.beat(1);
    assert!(fixture.server.room_of(&code).is_none(), "closed");
    assert_eq!(fixture.server.bake_count(), 1, "its bake still on");
    release(&mut fixture, held);
    assert_eq!(fixture.server.bake_count(), 0, "and let go once over");
}

/// A starting room left to watchers, its bake over, waits again: no match without a player.
#[test]
fn a_starting_room_left_to_watchers_waits_again() {
    let mut fixture = RoomFixtures::new();
    let held = hold_bakes(&mut fixture);
    let players = fixture.room_of(2);
    fixture.client(players[1]).watch(true);
    fixture.beat(1);
    let mark = fixture.mark(players[1]);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.client(players[0]).leave_room();
    fixture.beat(1);
    assert_eq!(fixture.room(players[1]).phase, RoomPhase::Starting);
    release(&mut fixture, held);
    assert_eq!(
        fixture.room(players[1]).phase,
        RoomPhase::Waiting,
        "waiting again"
    );
    assert!(fixture.logged("nobody left to play"));
    assert!(
        fixture.begun(players[1], mark).is_empty(),
        "nothing to watch"
    );
    let client = fixture.client(players[1]);
    assert_eq!(client.state, ClientState::Room);
    assert!(!client.roster.as_ref().unwrap().playing);
}

/// No more than max_bakes at once, those of rooms closed mid-bake among them: a START past it
/// is told BUSY, and taken once one is over.
#[test]
fn bakes_past_max_bakes_are_busy() {
    let rules = with(|changed| changed.max_bakes = 1);
    let mut fixture = RoomFixtures::of(Some(rules), None);
    let held = hold_bakes(&mut fixture);
    let first = fixture.room_of(1)[0];
    fixture.client(first).start_match();
    fixture.beat(1);
    let second = fixture.room_of(1)[0];
    let mark = fixture.mark(second);
    fixture.client(second).start_match();
    fixture.beat(1);
    assert_eq!(fixture.refusals(second, mark), vec![Refusal::Busy as i32]);
    assert_eq!(fixture.room(second).phase, RoomPhase::Waiting);

    fixture.client(first).leave_room();
    fixture.beat(1);
    let mark = fixture.mark(second);
    fixture.client(second).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(second, mark),
        vec![Refusal::Busy as i32],
        "a closed room's bake still counts"
    );

    release(&mut fixture, held);
    let mark = fixture.mark(second);
    fixture.client(second).start_match();
    fixture.beat(1);
    assert!(fixture.refusals(second, mark).is_empty());
    assert!(
        began(&mut fixture, second, mark).is_some(),
        "taken once it is over"
    );
}

/// A bake that panics closes its own room, its players told, and no other.
#[test]
fn a_bake_that_panics_closes_its_room_alone() {
    let mut fixture = RoomFixtures::new();
    let first = fixture.room_of(1)[0];
    fixture.client(first).start_match();
    fixture.beat(1);
    fixture.load(&[first]);
    fixture.beat(1);

    fixture
        .server
        .bake_by(Arc::new(|_: &MatchConfig| panic!("a test's bake")));
    let second = fixture.room_of(1)[0];
    let code = fixture.code_of(second);
    let mark = fixture.mark(second);
    fixture.client(second).start_match();
    fixture.beat(1);
    assert!(fixture.server.room_of(&code).is_none(), "its room closed");
    assert!(fixture.logged("bake failed"));
    assert_eq!(
        fixture.refusals(second, mark),
        vec![Refusal::RoomClosed as i32]
    );
    let client = fixture.client(second);
    assert_eq!(
        (client.state, client.roster.is_none()),
        (ClientState::Lobby, true)
    );
    assert_eq!(fixture.server.bake_count(), 0);
    let tick = |fixture: &mut RoomFixtures| fixture.room(first).host.as_ref().unwrap().tick();
    let before = tick(&mut fixture);
    fixture.beat(2);
    assert_eq!(tick(&mut fixture), before + 2, "the other room steps on");
}

/// A seated player answering pings but sending no frame holds its match for load_timeout, no
/// longer: then it is let go, its seat a bot's, and the match steps.
#[test]
fn a_player_that_never_loads_is_let_go_at_load_timeout() {
    let mut fixture = RoomFixtures::new();
    let loading = ServerRules::beats(fixture.rules.load_timeout);
    let players = fixture.room_of(2);
    let mark = fixture.mark(players[1]);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.load(&players[..1]);
    fixture.beat(loading - 2);
    let room = fixture.room(players[0]);
    assert_eq!(room.host.as_ref().unwrap().tick(), 0, "the match waits");
    assert!(!room.is_bot(1), "for the one loading");
    fixture.beat(2);
    let room = fixture.room(players[0]);
    assert!(room.is_bot(1), "then hands its seat to a bot");
    assert!(room.host.as_ref().unwrap().tick() > 0, "and steps");
    assert!(fixture.logged("never loaded its match"));
    assert_eq!(
        fixture.closings(players[1], mark),
        vec![Refusal::Timeout as i32]
    );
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

/// A client baking on a thread of its own (the game's, ADR 0120): `poll` never waits on it, the
/// match begins once it is baked and plays; a bake that panics refuses the match, not the game.
#[test]
fn a_bake_on_its_own_thread_begins_the_match_or_refuses_it() {
    let mut fixture = RoomFixtures::new();
    let player = fixture.room_of(1)[0];
    fixture.client(player).bake_on_thread(true);
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    let started = std::time::Instant::now();
    while began(&mut fixture, player, mark).is_none() {
        fixture.beat(1);
        assert!(started.elapsed().as_secs() < 120, "the bake ends");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!fixture.client(player).is_baking());
    let mut played = fixture.client(player).play(Some(Box::new(Walking)));
    for _ in 0..Ticks::RATE {
        played.step();
        fixture.beat(1);
    }
    let host = fixture.room(player).host.as_ref().unwrap();
    assert!(
        host.tick() >= Ticks::RATE / 2,
        "the match on: tick {}",
        host.tick()
    );

    let mut fixture = RoomFixtures::new();
    let player = fixture.room_of(1)[0];
    fixture.client(player).bake_on_thread(true);
    fixture
        .client(player)
        .bake_by(Arc::new(|_: &MatchConfig| panic!("a bake that breaks")));
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    let started = std::time::Instant::now();
    while fixture.closings(player, mark).is_empty() {
        fixture.beat(1);
        assert!(started.elapsed().as_secs() < 60, "refused");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(
        fixture.closings(player, mark),
        [Refusal::Timeline as i32],
        "the match refused, the process on"
    );
}
