//! LoopbackTests (from the Godot test_loopback.gd): the fake wire (SH11), a loopback that loses
//! and delays packets as NetConditions say, from its own seeded stream, and the --net-sim flag
//! that names them. The lossy match test needs LoopbackMatch: the next layer ports it.

use net::{LoopbackTransport, NetClock, NetConditions, Transport};
use sim::seed_streams::SeedStreams;

const LAG: &str = "latency:120,jitter:20,loss:5";

/// How finely a run moves the clock, so an arrival time is measured to the millisecond.
const CLOCK_STEP: f64 = 0.001;

/// A packet every this many clock steps: one a tick.
const SEND_EVERY: usize = 33;
const PACKETS: usize = 2000;

/// Sends PACKETS packets one way across a pair seeded from a seed under conditions; returns,
/// per packet by its number, how long it took, or -1 when it never came.
fn run(seed_value: i64, conditions: NetConditions) -> Vec<f64> {
    let clock = NetClock::new();
    let mut sender = LoopbackTransport::new(
        0,
        clock.clone(),
        conditions,
        SeedStreams::derive_seat(seed_value, 0),
    );
    let mut receiver = LoopbackTransport::new(
        1,
        clock.clone(),
        conditions,
        SeedStreams::derive_seat(seed_value, 1),
    );
    LoopbackTransport::link(&sender, &receiver);
    let mut took = vec![-1.0; PACKETS];
    let mut sent_at: Vec<f64> = Vec::new();
    let mut step = 0;
    while sent_at.len() < PACKETS || step < (PACKETS + 10) * SEND_EVERY {
        if step % SEND_EVERY == 0 && sent_at.len() < PACKETS {
            let count = sent_at.len();
            sender.send(1, &[(count & 0xFF) as u8, (count >> 8) as u8]);
            sent_at.push(clock.now());
        }

        clock.advance(CLOCK_STEP);
        step += 1;
        for packet in receiver.receive() {
            assert_eq!(packet.peer, 0, "it says who sent it");
            let number = usize::from(packet.bytes[0]) | (usize::from(packet.bytes[1]) << 8);
            took[number] = clock.now() - sent_at[number];
        }
    }

    took
}

#[test]
fn latency_jitter_and_loss_are_seeded() {
    let lag = NetConditions::parse(LAG).unwrap();
    let first = run(7, lag);
    assert_eq!(
        run(7, lag),
        first,
        "the same seed loses and delays the same packets"
    );
    assert_ne!(run(8, lag), first, "another seed, others");
    let lost = first.iter().filter(|took| **took < 0.0).count();
    let came = first.iter().filter(|took| **took >= 0.0);
    let earliest = came
        .clone()
        .fold(f64::INFINITY, |most: f64, took| most.min(*took));
    let latest = came.fold(0.0, |most: f64, took| most.max(*took));
    let rate = lost as f64 / PACKETS as f64;
    assert!((0.03..=0.07).contains(&rate), "about 5% lost: {rate}");
    assert!(
        (0.1..=0.11).contains(&earliest),
        "120 ms less 20 at the quickest: {earliest}"
    );
    assert!(
        (0.13..=0.141 + CLOCK_STEP).contains(&latest),
        "120 ms and 20 at the slowest: {latest}"
    );
}

#[test]
fn no_conditions_deliver_at_once() {
    for took in run(7, NetConditions::default()) {
        assert!(
            (took - CLOCK_STEP).abs() < 1e-9,
            "every packet, on the next look: {took}"
        );
    }
}

#[test]
fn net_sim_flag_parses() {
    let lag = NetConditions::parse(LAG).unwrap();
    assert!((lag.latency - 0.12).abs() < 1e-9);
    assert!((lag.jitter - 0.02).abs() < 1e-9);
    assert!((lag.loss - 0.05).abs() < 1e-9);
    let none = NetConditions::parse("").unwrap();
    assert_eq!(
        [none.latency, none.jitter, none.loss],
        [0.0; 3],
        "nothing lies"
    );
    for bad in [
        "latency",
        "latency:fast",
        "speed:3",
        "loss:120",
        "jitter:-5",
    ] {
        assert!(NetConditions::parse(bad).is_none(), "{bad} is refused");
    }
}

/// Ours: what a loopback says of its links — an end opened, closed by either side, and what
/// was on its way when it closed still arriving.
#[test]
fn ends_open_close_and_deliver_what_was_sent() {
    let clock = NetClock::new();
    let honest = NetConditions::default();
    let mut host = LoopbackTransport::new(0, clock.clone(), honest, SeedStreams::derive_seat(1, 0));
    let mut client = LoopbackTransport::new(1, clock, honest, SeedStreams::derive_seat(1, 1));
    assert!(host.instant());
    LoopbackTransport::link(&host, &client);
    assert_eq!(host.opened(), vec![1]);
    assert_eq!(client.opened(), vec![0]);
    client.send(0, b"last words");
    client.close(0);
    assert_eq!(host.closed(), vec![1], "the other end hears it close");
    assert_eq!(client.closed(), vec![0]);
    let heard: Vec<Vec<u8>> = host
        .receive()
        .into_iter()
        .map(|packet| packet.bytes)
        .collect();
    assert_eq!(
        heard,
        vec![b"last words".to_vec()],
        "what was on its way still comes"
    );
    host.send(1, b"anyone?");
    assert!(client.receive().is_empty(), "nothing crosses a closed link");
    host.close(1);
    assert!(host.closed().is_empty(), "a link closed once is closed");
}
