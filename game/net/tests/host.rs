//! HostTests (from the Godot test_host.gd): the authority (D11). A client's seat on the host is
//! a buffer of its frames by tick; a missing frame repeats the seat's last, a late one is dropped
//! and never rewound, and each snapshot acks the last frame applied.

use crate::common::{self, seats};
use net::{
    LoopbackTransport, MatchHost, NetClock, NetConditions, NetRules, SeatBuffer, SharedSource,
    SnapshotPacket, Transport, WireCodec,
};
use sim::input_frame::InputFrame;
use sim::input_source::{IdleSource, InputSource};
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::seed_streams::SeedStreams;
use sim::sim_event::EventKind;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use std::sync::Arc;

const HOST_PEER: i32 = 0;
const CLIENT_PEER: i32 = 1;

/// A host, the client's end of its wire, the codec they speak and the rules it keeps.
struct Hosted {
    host: MatchHost,
    client_end: LoopbackTransport,
    codec: WireCodec,
    rules: NetRules,
}

/// A host of some seats on the flat deck, seat 0 the client's and the rest standing still, over
/// a wire that does not lie; by the rules given or the shipped ones.
fn hosted(seats: i32, rules: Option<NetRules>) -> Hosted {
    let config = Arc::new(common::match_config(seats, None, 1, None));
    let rules = rules.unwrap_or_else(common::net_rules);
    let clock = NetClock::new();
    let honest = NetConditions::default();
    let host_end = LoopbackTransport::new(
        HOST_PEER,
        clock.clone(),
        honest,
        SeedStreams::derive_seat(1, 0),
    );
    let client_end =
        LoopbackTransport::new(CLIENT_PEER, clock, honest, SeedStreams::derive_seat(1, 1));
    LoopbackTransport::link(&host_end, &client_end);
    let (buffer, door) = SharedSource::of(SeatBuffer::new(0));
    let mut sources: Vec<Box<dyn InputSource>> = vec![Box::new(door)];
    for _ in 1..seats {
        sources.push(Box::new(IdleSource));
    }

    let runner = MatchRunner::new(MatchSim::create(&config), sources);
    let mut host = MatchHost::new(runner, Box::new(host_end), rules.clone(), None);
    host.admit(CLIENT_PEER, Some(buffer));
    Hosted {
        host,
        client_end,
        codec: WireCodec::new(&WireCodec::match_hash(&config, &rules)),
        rules,
    }
}

fn walk(tick: i32, direction: Vec2, buttons: i32) -> InputFrame {
    InputFrame::new(0, tick, InputFrame::quantize(direction), buttons, 1234)
}

impl Hosted {
    fn send(&mut self, frames: &[InputFrame]) {
        let bytes = self.codec.encode_inputs(frames);
        self.client_end.send(HOST_PEER, &bytes);
    }

    /// Every snapshot the client has been sent since the last call, decoded.
    fn received(&mut self) -> Vec<SnapshotPacket> {
        let packets = self.client_end.receive();
        packets
            .iter()
            .map(|packet| {
                self.codec
                    .decode_snapshot(&packet.bytes)
                    .expect("a snapshot")
            })
            .collect()
    }

    fn last(&mut self) -> SnapshotPacket {
        self.received().pop().expect("a snapshot sent")
    }

    fn seat(&self) -> Arc<Snapshot> {
        Arc::clone(&seats(&self.host.runner.snapshot)[0])
    }
}

fn last_input(entry: &Snapshot) -> Vec<i32> {
    field(entry, "last_input").as_ints().to_vec()
}

#[test]
fn missing_frame_repeats_last() {
    let mut hosted = hosted(2, None);
    let step = walk(0, Vec2::new(1.0, 0.0), 0);
    hosted.send(&[step]);
    hosted.host.step();
    let walked_vel = field(&hosted.seat(), "vel").as_vec3();
    hosted.host.step();
    assert!(
        hosted.host.runner.input_log.frame(1, 0).is_none(),
        "no frame came for tick 1"
    );
    assert_eq!(
        last_input(&hosted.seat()),
        vec![step.move_.x, step.move_.y, step.look_yaw, step.buttons],
        "so tick 1 applied tick 0's again"
    );
    let after = field(&hosted.seat(), "vel").as_vec3();
    assert!(after.x > walked_vel.x, "and the seat kept walking");
    hosted.send(&[walk(2, Vec2::ZERO, 0)]);
    hosted.host.step();
    assert_eq!(
        last_input(&hosted.seat()),
        vec![0, 0, 1234, 0],
        "until a frame came"
    );
}

#[test]
fn late_frame_is_dropped_not_rewound() {
    let mut hosted = hosted(2, None);
    let mut still = MatchSim::create(&hosted.host.runner.sim.config);
    for _ in 0..5 {
        hosted.host.step();
        still.step(&[]);
    }

    hosted.send(&[walk(3, Vec2::new(1.0, 0.0), InputFrame::SHOVE)]);
    hosted.host.step();
    still.step(&[]);
    assert_eq!(hosted.host.tick(), 6, "the host stepped on, not back");
    assert!(
        hosted.host.runner.input_log.frame(5, 0).is_none(),
        "the frame for tick 3 was not applied"
    );
    assert_eq!(
        common::told_value(field(&hosted.host.runner.snapshot, "seats")),
        common::told_value(field(&still.snapshot(), "seats")),
        "nor taken for a later tick: nothing moved for it"
    );
    let last = hosted.last();
    assert_eq!(last.ack, -1, "nothing of the client's was applied");
    assert_eq!(
        [last.heard, last.early],
        [3, -2],
        "it came two ticks late, and the client is told"
    );
}

#[test]
fn ack_tracks_last_applied_input() {
    let mut hosted = hosted(2, None);
    let up = Vec2::new(0.0, -1.0);
    hosted.send(&[walk(0, up, 0), walk(1, up, 0), walk(2, up, 0)]);
    let mut acks = Vec::new();
    for _ in 0..5 {
        hosted.host.step();
        acks.push(hosted.last().ack);
    }

    assert_eq!(acks, vec![0, 1, 2, 2, 2], "each tick applied, then none");
    hosted.send(&[walk(5, Vec2::new(0.0, 1.0), 0)]);
    hosted.host.step();
    assert_eq!(
        hosted.last().ack,
        5,
        "a frame that comes in time is applied and acked"
    );
}

#[test]
fn snapshots_every_interval_repeat_recent_events() {
    let mut rules = common::net_rules().copy();
    rules.snapshot_interval = 3;
    let mut hosted = hosted(2, Some(rules.clone()));
    hosted.send(&[walk(0, Vec2::ZERO, InputFrame::JUMP)]);
    let mut landed = -1;
    let mut sent_at = Vec::new();
    for _ in 0..2 * Ticks::RATE {
        for event in hosted.host.step() {
            if event.kind == EventKind::Landed {
                landed = event.tick;
            }
        }

        for packet in hosted.received() {
            let at = field(&packet.snapshot, "tick").as_i32();
            sent_at.push(at);
            let SnapValue::Records(events) = field(&packet.snapshot, "events") else {
                panic!("a snapshot's events");
            };
            let carries = events
                .iter()
                .any(|entry| field(entry, "tick").as_i32() == landed);
            let window = rules.input_redundancy * rules.snapshot_interval;
            if landed >= 0 && at <= landed + window {
                assert!(carries, "the snapshot of tick {at} repeats the landing");
            } else if landed >= 0 {
                assert!(!carries, "and later ones let it go");
            }
        }
    }

    assert!(landed > 0, "the jump came down");
    for tick in &sent_at {
        assert_eq!(tick % 3, 0, "a snapshot every third tick");
    }

    assert_eq!(sent_at.len() as i32 * 3, 2 * Ticks::RATE);
}

#[test]
fn a_frame_beyond_the_prediction_cap_is_dropped() {
    let mut hosted = hosted(2, None);
    let beyond = hosted.host.tick() + hosted.rules.prediction_cap_ticks() + 1;
    hosted.send(&[walk(beyond, Vec2::new(1.0, 0.0), 0)]);
    hosted.host.step();
    let told = hosted.last();
    assert_eq!(told.heard, -1, "a frame that far ahead is not heard of");
    let now = hosted.host.tick();
    hosted.send(&[walk(now, Vec2::new(1.0, 0.0), 0)]);
    hosted.host.step();
    let told = hosted.last();
    assert_eq!(
        [told.heard, told.early],
        [1, 0],
        "so the next one in time is the newest heard"
    );
    for _ in 0..beyond {
        hosted.host.step();
    }

    assert!(
        hosted.host.runner.input_log.frame(beyond, 0).is_none(),
        "nor is it kept for its tick"
    );
}

#[test]
fn a_packet_counts_for_input_redundancy_frames_at_most() {
    let mut hosted = hosted(2, None);
    let redundancy = hosted.rules.input_redundancy;
    let frames: Vec<InputFrame> = (0..2 * redundancy)
        .map(|tick| walk(tick, Vec2::new(0.0, -1.0), 0))
        .collect();
    hosted.send(&frames);
    for _ in 0..frames.len() {
        hosted.host.step();
    }

    let kept = frames.len() as i32 - redundancy;
    for tick in 0..frames.len() as i32 {
        let applied = hosted.host.runner.input_log.frame(tick, 0).is_some();
        assert_eq!(
            applied,
            tick >= kept,
            "tick {tick}: only the packet's newest are taken"
        );
    }
}

#[test]
fn a_released_peer_is_neither_read_nor_sent_to() {
    let mut hosted = hosted(2, None);
    hosted.host.step();
    assert_eq!(
        hosted.received().len(),
        1,
        "admitted, it is sent the snapshot"
    );
    hosted.host.release(CLIENT_PEER);
    hosted.send(&[walk(1, Vec2::new(1.0, 0.0), 0)]);
    hosted.host.step();
    assert!(hosted.received().is_empty(), "released, nothing more");
    assert!(
        hosted.host.runner.input_log.frame(1, 0).is_none(),
        "and what it sends is not read"
    );
}
