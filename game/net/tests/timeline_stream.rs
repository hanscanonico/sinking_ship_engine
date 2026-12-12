//! TimelineStreamTests (from the Godot test_timeline_stream.gd): the server streams the sinking
//! it baked, header first, each page ahead of the tick that reads it, to a client that checks
//! every byte against BEGIN's digest, plays it as the server has it, and never bakes (D11).

// The stream's own part reads the pages it gave on each tick, no wire between; the room's part
// reads those a RoomClient took (`RoomClient::timeline`: a match's grows no more, ADR 0118).

// Ours: what the stream gives, through the room codec and opened as a client opens it, is the
// server's timeline to its digest.

use crate::common;
use crate::room_fixtures::{Made, Player, RoomFixtures};
use crate::server_rules::rules_with;
use net::wire_codec::Kind;
use net::{ClientState, PlayedMatch, Refusal};
use net::{RoomCodec, ServerRules, TimelineStream};
use sim::input_source::IdleSource;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::sink_timeline::SinkTimeline;
use sim::snapshot_field::field;
use sim::ticks::Ticks;
use std::sync::Arc;

/// How far the stream is walked, in ticks at a time, from the hit to the end.
const STRIDE: i32 = 30;

/// RoomFixtures' match: the default match's (the steamer in her open sea), on its seed; one a
/// test, as a config's schedule is built by one thread.
fn config() -> MatchConfig {
    let root = common::data_root();
    let rules =
        MatchRules::load(&root, "match/default.json").unwrap_or_else(|error| panic!("{error}"));
    MatchConfig::from_rules(&Arc::new(rules), 1701, 0, "", None)
}

/// The timeline a client opens of the sections it was sent, in order; `None` before the header.
fn opened(sent: &[Vec<u8>]) -> Option<SinkTimeline> {
    let mut timeline = SinkTimeline::opened(sent.first()?)?;
    for page in &sent[1..] {
        assert!(timeline.add_page(page), "each page as its header claims");
    }

    Some(timeline)
}

#[test]
fn timeline_streams_ahead_of_the_tick() {
    // Nothing sent past what is due: each page only as the match comes within the lead.
    let rules = rules_with(|changed| changed.timeline_bytes_per_beat = 1);
    let config = config();
    let host = config.schedule();
    let lead = Ticks::from_seconds(rules.timeline_lead);
    let mut stream = TimelineStream::new(&host, &rules);
    let mut sent: Vec<Vec<u8>> = Vec::new();
    let take = |stream: &mut TimelineStream, tick: i32, sent: &mut Vec<Vec<u8>>| {
        for section in stream.due(tick) {
            assert_eq!(section, sent.len() as i32, "in order");
            sent.push(stream.section(section).to_vec());
        }
    };
    take(&mut stream, 0, &mut sent);
    assert!(stream.size() > 2, "a timeline of more than one page");
    assert!(!stream.is_done(), "the later pages held back");

    // Its first minutes before the countdown ends, and a page ahead of every tick played.
    let mut tick = 0;
    while tick <= config.countdown_ticks + Ticks::RATE {
        take(&mut stream, tick, &mut sent);
        let timeline = opened(&sent).expect("the header goes first");
        let held = host.physics_tick(timeline.times[timeline.count() as usize - 1]);
        assert!(
            timeline.is_whole() || held >= tick + lead,
            "tick {tick}: the states up to {held} held"
        );
        tick += 1;
    }

    let timeline = opened(&sent).unwrap();
    let seconds = Ticks::to_seconds(config.countdown_ticks + lead - host.hit_tick());
    assert!(
        timeline.is_whole() || timeline.times[timeline.count() as usize - 1] >= seconds,
        "{seconds:.0} s of her sinking held before the countdown ends"
    );

    // On to her end, the stream alone: every page out the lead before the tick needing it.
    let mut stream = TimelineStream::new(&host, &rules);
    let mut sent_at = vec![-1; stream.size() as usize];
    let mut tick = 0;
    while !stream.is_done() {
        for section in stream.due(tick) {
            sent_at[section as usize] = tick;
        }

        tick += STRIDE;
    }

    for section in 0..stream.size() {
        let by = (stream.needed_by(section) - lead).max(0) + STRIDE;
        assert!(
            sent_at[section as usize] <= by,
            "section {section}: by {by}"
        );
    }
}

/// Ours: beyond what is due, a beat sends as many more as its bytes allow, and at least the
/// header; so the shipped budget sends ahead of the lead.
#[test]
fn a_beat_sends_ahead_within_its_budget() {
    let rules = ServerRules::load_default(&common::data_root()).unwrap();
    let config = config();
    let host = config.schedule();
    let lead = Ticks::from_seconds(rules.timeline_lead);
    let mut stream = TimelineStream::new(&host, &rules);
    assert_eq!(stream.needed_by(0), -lead, "the header at once");
    let mut tick = 0;
    while !stream.is_done() {
        let due = stream.due(tick);
        let bytes: usize = due
            .iter()
            .map(|section| stream.section(*section).len())
            .sum();
        let owed = due
            .iter()
            .filter(|section| stream.needed_by(**section) - lead <= tick)
            .count();
        assert!(
            due.len() == owed || bytes <= rules.timeline_bytes_per_beat as usize,
            "tick {tick}: {bytes} bytes, {owed} of them owed"
        );
        tick += 1;
    }

    assert!(stream.due(tick).is_empty(), "nothing once done");
}

/// Ours (ClientPlaysTheHostsTimeline's wire): every section through TIMELINE packets, opened as
/// a client opens them, is the server's timeline whole, to the digest its BEGIN carried.
#[test]
fn the_stream_carries_the_hosts_timeline_whole() {
    let rules = rules_with(|changed| changed.timeline_lead = 1e6);
    let config = config();
    let host = config.schedule();
    let baked = host.timeline().expect("a baked sinking");
    let codec = RoomCodec::new(&config.data_hash());
    let begin = codec
        .decode(&codec.encode_begin(1701, config.seats, 0, false, true, &baked.digest()))
        .unwrap();
    let mut stream = TimelineStream::new(&host, &rules);
    let mut received: Vec<Vec<u8>> = Vec::new();
    for section in stream.due(0) {
        let message = codec
            .decode(&codec.encode_timeline(section, stream.section(section)))
            .unwrap();
        assert_eq!(
            (message.kind, message.value),
            (Kind::Timeline, i64::from(section))
        );
        received.push(message.bytes);
    }

    assert!(
        stream.is_done(),
        "every page due at once, its lead longer than any sinking"
    );
    assert_eq!(
        SinkTimeline::digest_claimed(&received[0]),
        begin.text,
        "the header as BEGIN said"
    );
    let timeline = opened(&received).unwrap();
    assert!(timeline.is_whole(), "every page came");
    assert_eq!(
        timeline.digest(),
        baked.digest(),
        "the server's timeline, to the byte"
    );
}

/// Beats enough for a timeline's first sections to cross a loopback.
const ARRIVING: i32 = 4;

/// A fixture's one-player room's match, started: the config its client began, or `None` when it
/// never did within `ARRIVING` beats.
fn begun(fixture: &mut RoomFixtures, player: Player) -> Option<Arc<MatchConfig>> {
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    fixture.beat(ARRIVING);
    fixture
        .begun(player, mark)
        .first()
        .map(|(config, _)| Arc::clone(config))
}

#[test]
fn client_plays_the_hosts_timeline() {
    // Every page due at once (its lead longer than any sinking), so the whole of it is here to
    // play, however many pages it runs to.
    let rules = rules_with(|changed| changed.timeline_lead = 1e6);
    let mut fixture = RoomFixtures::of(Some(rules), None);
    let player = fixture.room_of(1)[0];
    let config = begun(&mut fixture, player).expect("the match began");
    let served = Arc::clone(
        &fixture
            .room(player)
            .host
            .as_ref()
            .unwrap()
            .runner
            .sim
            .config,
    );
    let paced = fixture.match_rules.sinking.as_ref().unwrap().clock;
    assert_eq!(config.scenario.clock, paced, "paced, as the server says");
    assert_eq!(
        config.data_hash(),
        served.data_hash(),
        "the server's match, to its data"
    );
    let host = Arc::clone(
        &fixture
            .room(player)
            .host
            .as_ref()
            .unwrap()
            .runner
            .sim
            .schedule,
    );
    let choice = config.sinking().expect("a sinking");
    assert!(choice.received, "the client's sinking came from the server");
    assert_eq!(config.bake_steps(), 0, "and no step of it was baked here");
    let timeline = choice.timeline.as_ref().expect("its timeline");
    assert!(timeline.is_whole(), "every page came");
    let baked = host.timeline().unwrap();
    assert_eq!(
        timeline.digest(),
        baked.digest(),
        "the server's timeline, to the byte"
    );
    let schedule = config.schedule();
    assert_eq!(
        schedule.hit_tick(),
        host.hit_tick(),
        "struck when the server strikes her"
    );
    let start_x = |of: &SinkSchedule| of.hit().unwrap().start_x;
    assert_eq!(start_x(&schedule), start_x(&host), "where it strikes her");
    let area = |of: &SinkSchedule| of.damage().unwrap().area();
    assert_eq!(area(&schedule), area(&host), "and as hard");
    assert_eq!(
        [schedule.gone_tick(), schedule.end_tick()],
        [host.gone_tick(), host.end_tick()]
    );
    let mut tick = 0;
    while tick <= host.end_tick() {
        let (mine, theirs) = (schedule.pose_at(tick), host.pose_at(tick));
        assert_eq!(mine.transform, theirs.transform, "tick {tick}: her pose");
        assert_eq!(mine.levels, theirs.levels, "tick {tick}: her water");
        assert_eq!(schedule.events_at(tick).len(), host.events_at(tick).len());
        tick += ((host.end_tick() - host.hit_tick()) / 97).max(1);
    }

    // And plays it: the client's prediction runs on the timeline it was sent.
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
    assert!(at >= Ticks::RATE, "and the match plays on");
}

/// The room's part of `timeline_streams_ahead_of_the_tick`: the client holds each page the
/// lead ahead of the tick, its first minutes before the countdown ends.
#[test]
fn timeline_streams_ahead_of_the_tick_to_the_client() {
    // Nothing sent past what is due: each page only as the match comes within the lead.
    let rules = rules_with(|changed| changed.timeline_bytes_per_beat = 1);
    let lead = Ticks::from_seconds(rules.timeline_lead);
    let mut fixture = RoomFixtures::of(Some(rules), None);
    let player = fixture.room_of(1)[0];
    let config = begun(&mut fixture, player).expect("the match began on its first page");
    let room = fixture.room(player);
    let host = Arc::clone(&room.host.as_ref().unwrap().runner.sim.schedule);
    let stream = room.stream.as_ref().expect("a stream");
    assert!(stream.size() > 2, "a timeline of more than one page");
    assert!(!stream.is_done(), "the later pages held back");

    // Its first minutes before the countdown ends, and a page ahead of every tick played.
    let held_by = |fixture: &mut RoomFixtures| {
        let timeline = fixture
            .client(player)
            .timeline()
            .expect("a timeline")
            .clone();
        let last = timeline.times[timeline.count() as usize - 1];
        (timeline.is_whole(), last, host.physics_tick(last))
    };
    loop {
        let tick = fixture.room(player).host.as_ref().unwrap().tick();
        if tick > config.countdown_ticks + Ticks::RATE {
            break;
        }

        let (whole, _, held) = held_by(&mut fixture);
        assert!(
            whole || held >= tick + lead,
            "tick {tick}: the states up to {held} held"
        );
        fixture.beat(1);
    }

    let seconds = Ticks::to_seconds(config.countdown_ticks + lead - host.hit_tick());
    let (whole, last, _) = held_by(&mut fixture);
    assert!(
        whole || last >= seconds,
        "{seconds:.0} s of her sinking held before the countdown ends"
    );
}

#[test]
fn mismatched_timeline_is_refused() {
    for spoilt in [0, 1] {
        let mut spoiling = RoomFixtures::made(Made {
            spoil: Some(spoilt),
            ..Made::default()
        });
        let refused = spoiling.room_of(1)[0];
        let never = begun(&mut spoiling, refused);
        assert!(
            never.is_none(),
            "section {spoilt} spoilt: the match never begins"
        );
        let client = spoiling.client(refused);
        assert_eq!(client.state, ClientState::Closed, "the client hangs up");
        assert_eq!(
            client.close_reason,
            Refusal::Timeline as i32,
            "refusing the timeline"
        );
    }

    let mut fixture = RoomFixtures::new();
    let player = fixture.room_of(1)[0];
    assert!(
        begun(&mut fixture, player).is_some(),
        "untouched, the same timeline is played"
    );
}
