//! TimelineStreamTests (from the Godot test_timeline_stream.gd), the stream's own part: the
//! server streams the sinking it baked, header first, each page ahead of the tick that reads it.
//! The C#'s rooms and clients (RoomFixtures, RoomClient) are the room layer's, not yet ported.

// Where the C# reads the pages a client was sent, here they are those the stream gave on each
// tick: no wire between them. Ours: what the stream gives, through the room codec and opened
// as a client opens it, is the server's timeline to its digest.

use crate::common;
use crate::server_rules::rules_with;
use net::wire_codec::Kind;
use net::{RoomCodec, ServerRules, TimelineStream};
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::sinking::sink_timeline::SinkTimeline;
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
