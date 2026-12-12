//! ADR 0118 item 14, ours: a match of the game's data served by a `MatchHost` to several
//! `MatchClient`s over lying loopbacks, played to its end; each client's view reaches the host's
//! verdict, and the host's digest is the one its own input log replays to.

use crate::common::{self, Scripted};
use net::{
    ClientSeat, LoopbackTransport, MatchClient, MatchHost, NetClock, NetConditions, NetRules,
    SeatBuffer, SharedSource,
};
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::input_frame::InputFrame;
use sim::input_source::{IdleSource, InputSource};
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::seed_streams::SeedStreams;
use sim::snapshot_field::{field, Snapshot};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const HOST_PEER: i32 = 0;

/// The clients, seats 0 to 2; the rest of her seats are the host's bots.
const CLIENTS: i32 = 3;
const SEATS: i32 = 5;

/// About a round trip of 120 ms, a few milliseconds either way, 3 packets in 100 lost.
const LAG: &str = "latency:60,jitter:10,loss:3";

/// The most beats the test plays: past it the match has not ended, which fails it.
const MOST_BEATS: i32 = 20000;

/// A match of the game's data as `make match` makes one: a ship, a seed, so many seats.
fn config(ship: &str, seed: i64, seats: i32) -> Arc<MatchConfig> {
    let args = MatchArgs::parse(&[
        format!("--ship={ship}"),
        format!("--seed={seed}"),
        format!("--seats={seats}"),
        "--fast".to_string(),
        format!("--data={}", common::data_root()),
    ]);
    let mut problems = Vec::new();
    RunMatch::chosen_config(&args, &mut problems)
        .unwrap_or_else(|| panic!("no match: {}", problems.join("; ")))
}

fn bots(config: &Arc<MatchConfig>) -> Vec<Box<dyn InputSource>> {
    let profile = BotProfile::for_tier(&config.data_root, &config.bot_tier)
        .expect("the bot profiles")
        .expect("the match's bot tier");
    BotInputSource::fill(config, &Arc::new(profile), 0)
}

/// A player who wanders the deck, turning, and shoves now and then: the third client's.
struct Wanderer(Scripted);

impl InputSource for Wanderer {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let turn = f64::from(tick) * 0.02;
        self.0.stick = Vec2::from_angle(turn) * 0.8;
        self.0.look_deg = f64::from(tick) * 1.5;
        self.0.buttons = if tick % 45 < 3 { InputFrame::SHOVE } else { 0 };
        self.0.next_frame(tick)
    }
}

/// One end of a wire, its lies drawn from the match's stream of its own.
fn end(
    peer: i32,
    config: &MatchConfig,
    conditions: NetConditions,
    clock: &NetClock,
) -> LoopbackTransport {
    let stream = SeedStreams::derive(config.match_seed, &format!("wire {peer}"));
    LoopbackTransport::new(peer, clock.clone(), conditions, stream)
}

fn int(snapshot: &Snapshot, key: &str) -> i32 {
    field(snapshot, key).as_i32()
}

/// What a snapshot says the match came to: its tick, and each seat's place and whether it is out.
fn verdict(snapshot: &Snapshot) -> String {
    let seats: Vec<String> = common::seats(snapshot)
        .iter()
        .map(|seat| {
            format!(
                "{}:{}:{}",
                int(seat, "seat"),
                int(seat, "place"),
                field(seat, "out").as_bool()
            )
        })
        .collect();
    format!("tick {} {}", int(snapshot, "tick"), seats.join(" "))
}

#[test]
fn a_served_match_reaches_every_client_and_replays_from_the_hosts_log() {
    let started = Instant::now();
    let config = config("barque", 4, SEATS);
    let net_rules = NetRules::load_default(&common::data_root()).expect("the net rules");
    let conditions = NetConditions::parse(LAG).expect("a lag");
    let clock = NetClock::new();
    // The host's sources as a room makes them: a client's seat a ClientSeat over its buffer, a
    // bot behind it; every other seat a bot.
    let host_end = end(HOST_PEER, &config, conditions, &clock);
    let mut sources = bots(&config);
    let mut buffers = Vec::new();
    for seat in 0..CLIENTS {
        let buffer = Arc::new(Mutex::new(SeatBuffer::new(seat)));
        let bot = std::mem::replace(&mut sources[seat as usize], Box::new(IdleSource));
        let (_, door) = SharedSource::of(ClientSeat::new(Arc::clone(&buffer), bot));
        sources[seat as usize] = Box::new(door);
        buffers.push(buffer);
    }

    let client_ends: Vec<LoopbackTransport> = (0..CLIENTS)
        .map(|seat| {
            let client_end = end(seat + 1, &config, conditions, &clock);
            LoopbackTransport::link(&host_end, &client_end);
            client_end
        })
        .collect();
    let runner = MatchRunner::new(MatchSim::create(&config), sources);
    let mut host = MatchHost::new(runner, Box::new(host_end), net_rules.clone(), None);
    let mut clients = Vec::new();
    let mut players = bots(&config);
    for (seat, client_end) in (0..CLIENTS).zip(client_ends) {
        host.admit(seat + 1, Some(Arc::clone(&buffers[seat as usize])));
        let source: Box<dyn InputSource> = if seat == CLIENTS - 1 {
            Box::new(Wanderer(Scripted {
                seat,
                ..Scripted::default()
            }))
        } else {
            std::mem::replace(&mut players[seat as usize], Box::new(IdleSource))
        };
        clients.push(MatchClient::new(
            &config,
            net_rules.clone(),
            Box::new(client_end),
            HOST_PEER,
            seat,
            Some(source),
            None,
            None,
        ));
    }

    let mut beats = 0;
    while beats < MOST_BEATS && !(host.is_over() && clients.iter().all(MatchClient::is_over)) {
        clock.advance(Ticks::SECONDS_PER_TICK);
        for client in &mut clients {
            client.sample();
        }

        host.step();
        for client in &mut clients {
            client.step();
        }

        beats += 1;
    }

    let played = started.elapsed();
    assert!(host.is_over(), "the match ended within {MOST_BEATS} beats");
    let told = verdict(&host.runner.snapshot);
    for client in &clients {
        assert!(client.is_over(), "client {} saw the end", client.seat);
        assert_eq!(int(client.view(), "phase"), MatchPhase::Ended as i32);
        assert_eq!(
            verdict(client.view()),
            told,
            "client {} saw the host's verdict",
            client.seat
        );
    }

    for seat in 0..CLIENTS {
        let heard = (0..host.tick())
            .filter(|tick| host.runner.input_log.frame(*tick, seat).is_some())
            .count() as i32;
        assert!(
            heard > host.tick() * 9 / 10,
            "seat {seat} was played by its client's frames: {heard} of {} ticks",
            host.tick()
        );
    }

    let log = Arc::new(host.runner.input_log.clone());
    let mut replayed = MatchRunner::new(MatchSim::create(&config), log.replay_sources());
    replayed.run(host.tick() + 1);
    assert_eq!(
        replayed.tick(),
        host.tick(),
        "the log replays to the same end"
    );
    assert_eq!(
        replayed.digest.hex(),
        host.runner.digest.hex(),
        "the host's match is the one its input log replays"
    );
    eprintln!(
        "served match: {} ticks, {beats} beats in {:.2} s, replayed by {:.2} s",
        host.tick(),
        played.as_secs_f64(),
        started.elapsed().as_secs_f64()
    );
}
