//! ServerLoopTests (the Unity port's, from the Godot test_server_loop.gd): how the server is
//! wired (SH12, R9). Room codes ever from the system's CSPRNG, match seeds too unless --seed;
//! each log line flushed; args not a server's refused; a match served over sockets, then it quits.

use net::shared_source::held;
use net::{ClientEvent, ClientState, NetRules, RoomClient, ServerRules, Transport, WireCodec};
use server::{SeedDraws, ServerArgs, ServerLoop};
use shoal_net::{Limits, WebSocketTransport};
use sim::data::{DataFiles, ShipLoaders};
use sim::match_rules::MatchRules;
use sim::prop_kinds::PropKinds;
use sim::sink_keyframe::SinkKeyframe;
use sim::sink_scenario::SinkScenario;
use sim::ticks::Ticks;
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn data_root() -> String {
    format!("{}/../../data", env!("CARGO_MANIFEST_DIR"))
}

fn parsed(args: &[&str]) -> ServerArgs {
    ServerArgs::parse(args)
}

/// A log that keeps what is written to it, and what it held at each flush.
#[derive(Clone, Default)]
struct FlushedLog {
    text: Arc<Mutex<String>>,
    flushed: Arc<Mutex<Vec<String>>>,
}

impl FlushedLog {
    fn text(&self) -> String {
        held(&self.text).clone()
    }

    fn flushes(&self) -> Vec<String> {
        held(&self.flushed).clone()
    }
}

impl Write for FlushedLog {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        held(&self.text).push_str(&String::from_utf8_lossy(buf));
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let text = self.text();
        held(&self.flushed).push(text);
        Ok(())
    }
}

/// The rules as they pass, but for a port the system picks.
fn ephemeral(rules: ServerRules) -> ServerRules {
    let mut copy = rules.copy();
    copy.port = 0;
    copy
}

#[test]
fn room_codes_never_come_from_a_seeded_source() {
    // `ServerDraws::codes` is a `SecureDraws` by its type, whatever the seed.
    for seed in [-1, 0, 1701] {
        let draws = ServerLoop::draws_for(seed);
        assert_eq!(
            matches!(draws.seeds, SeedDraws::Seeded(_)),
            seed >= 0,
            "seed {seed}"
        );
    }
}

#[test]
fn seeds_repeat_only_when_asked() {
    use net::Draws;
    let mut unseeded = ServerLoop::draws_for(-1);
    assert!(
        matches!(unseeded.seeds, SeedDraws::Secure(_)),
        "no --seed: seeds from the CSPRNG too"
    );
    assert!(unseeded.seeds.u32() >= 0);
    let mut seeded = ServerLoop::draws_for(1701);
    let mut again = ServerLoop::draws_for(1701);
    assert_eq!(
        seeded.seeds.u32(),
        again.seeds.u32(),
        "a --seed run's seeds repeat"
    );
}

#[test]
fn what_is_no_servers_is_refused() {
    let wrong = parsed(&[
        "--port=99999",
        "--matches=-1",
        "--seed=minus",
        "--ship=steamer",
    ]);
    assert_eq!(wrong.problems.len(), 4, "{:?}", wrong.problems);
    let mut errors = Vec::new();
    let started = ServerLoop::start(&wrong, Box::new(std::io::sink()), &mut errors, None);
    assert!(started.is_none());
    let errors = String::from_utf8(errors).unwrap();
    assert!(
        errors.contains("unknown argument: --ship=steamer"),
        "{errors}"
    );
    let data = format!("--data={}", data_root());
    let good = parsed(&[
        &data,
        "--port=47000",
        "--bind=0.0.0.0",
        "--matches",
        "2",
        "--seed=7",
    ]);
    assert_eq!(good.problems, Vec::<String>::new());
    assert_eq!(good.port, 47000);
    assert_eq!(good.bind_address, "0.0.0.0");
    assert_eq!(good.matches, 2, "a value as the next argument too");
    assert_eq!(good.choices.seed_number(), 7);
    assert!(parsed(&["--help"]).help);
    let mut errors = Vec::new();
    let nowhere = parsed(&["--data=no/such/folder"]);
    let started = ServerLoop::start(&nowhere, Box::new(std::io::sink()), &mut errors, None);
    assert!(started.is_none());
    let errors = String::from_utf8(errors).unwrap();
    assert!(errors.starts_with("data: "), "{errors}");
}

#[test]
fn the_port_taken_is_refused() {
    let args = parsed(&[&format!("--data={}", data_root())]);
    let first = ServerLoop::start(
        &args,
        Box::new(std::io::sink()),
        &mut std::io::sink(),
        Some(&ephemeral),
    );
    let mut first = first.expect("a server");
    let port = first.port();
    let same = parsed(&[
        &format!("--data={}", data_root()),
        &format!("--port={port}"),
    ]);
    let mut errors = Vec::new();
    let second = ServerLoop::start(&same, Box::new(std::io::sink()), &mut errors, None);
    assert!(second.is_none());
    let errors = String::from_utf8(errors).unwrap();
    assert!(
        errors.starts_with(&format!("server: cannot listen on 127.0.0.1:{port}")),
        "{errors}"
    );
    first.stop();
}

#[test]
fn the_log_is_flushed_line_by_line() {
    let log = FlushedLog::default();
    let args = parsed(&[&format!("--data={}", data_root()), "--seed=3"]);
    let started = ServerLoop::start(
        &args,
        Box::new(log.clone()),
        &mut std::io::sink(),
        Some(&ephemeral),
    );
    let mut served = started.expect("a server");
    served.stop();
    let flushes = log.flushes();
    assert_eq!(flushes.len(), 2, "each line flushed as it was written");
    assert!(flushes[0].contains("warning: --seed makes every match's seed predictable"));
    let listening = format!(
        "listening on ws://127.0.0.1:{} · protocol {} · data ",
        served.port(),
        WireCodec::PROTOCOL_VERSION
    );
    assert!(flushes[1].contains(&listening), "{}", flushes[1]);
    let stamp = &flushes[0][..9];
    assert!(
        stamp.as_bytes()[2] == b':' && stamp.as_bytes()[5] == b':' && stamp.ends_with(' '),
        "each line behind its time of day: {stamp:?}"
    );
}

/// The default match's rules on the flat deck, four seats, no countdown, sunk at once: a
/// match the bots play to its end in a few seconds.
fn flat_sunk() -> MatchRules {
    let root = data_root();
    let mut flat = MatchRules::load(&root, MatchRules::DEFAULT_PATH)
        .unwrap()
        .copy();
    flat.seats = 4;
    flat.countdown = 0.0;
    let kinds = Arc::new(PropKinds::load(&root).expect("the kinds"));
    let value = DataFiles::new(&root).file("ships/flat_deck.json").unwrap();
    let mut layout =
        ShipLoaders::read_ship_layout(&value, "ships/flat_deck.json", Some(&kinds)).unwrap();
    layout.resource_name = "flat_deck".to_string();
    flat.ship = Some(Arc::new(layout));
    let keyframe = |at: f64, sink: f64| SinkKeyframe {
        at,
        sink,
        ..SinkKeyframe::default()
    };
    flat.sinking = Some(Arc::new(SinkScenario {
        keyframes: vec![keyframe(0.0, 0.0), keyframe(1.0, 10.0)],
        ..SinkScenario::default()
    }));
    flat
}

/// A client's end of the socket and its `RoomClient`.
struct Client {
    end: Arc<Mutex<WebSocketTransport>>,
    rooms: RoomClient,
    began: Vec<i32>,
}

impl Client {
    fn dial(port: u16, rules: &Arc<MatchRules>, net: &NetRules, name: &str) -> Client {
        let mut end = WebSocketTransport::new();
        end.dial(&format!("ws://127.0.0.1:{port}/ws"), Limits::default())
            .expect("a dial");
        let end = Arc::new(Mutex::new(end));
        let wire: Arc<Mutex<dyn Transport + Send>> = end.clone();
        let rooms = RoomClient::new(wire, Arc::clone(rules), net.clone(), name)
            .expect("a client of readable data");
        Client {
            end,
            rooms,
            began: Vec::new(),
        }
    }

    fn poll(&mut self) {
        held(&self.end).poll();
        self.rooms.poll();
        for event in self.rooms.take_events() {
            if let ClientEvent::Began { seat, .. } = event {
                self.began.push(seat);
            }
        }
    }
}

/// Beats of a thirtieth of a second, as fast as they run, every client polled before and after
/// each, until a test holds; failing past so many seconds of the machine's.
fn beats(
    served: &mut Option<&mut ServerLoop>,
    clients: &mut [&mut Client],
    test: &dyn Fn(&Option<&mut ServerLoop>, &[&mut Client]) -> bool,
    what: &str,
    patience: f64,
) {
    let watch = Instant::now();
    while !test(served, clients) {
        assert!(watch.elapsed().as_secs_f64() <= patience, "never: {what}");
        for client in clients.iter_mut() {
            client.poll();
        }

        if let Some(served) = served.as_mut() {
            served.frame(Ticks::SECONDS_PER_TICK);
        }

        std::thread::sleep(Duration::from_millis(1));
        for client in clients.iter_mut() {
            client.poll();
        }
    }
}

/// A server told to serve one match, a player and a watcher over real sockets: a room made,
/// the match begun for both, played by the bots to its end on the flat deck sunk at once, and
/// the server quits, every connection closed.
#[test]
fn it_serves_a_match_to_its_end_and_quits() {
    let flat = Arc::new(flat_sunk());
    let net = NetRules::load_default(&data_root()).unwrap();
    let mut rules = ServerRules::load_default(&data_root()).unwrap().copy();
    rules.port = 0;
    rules.finished_linger = 0.5;
    let log = FlushedLog::default();
    let started = ServerLoop::start_with(
        rules,
        net.clone(),
        Arc::clone(&flat),
        &parsed(&["--matches=1"]),
        Box::new(log.clone()),
        &mut std::io::sink(),
        Box::new(|| "--:--:--".to_string()),
    );
    let mut served = started.expect("a server");
    let port = served.port();
    let mut host = Client::dial(port, &flat, &net, "Host");
    let mut watcher = Client::dial(port, &flat, &net, "Watcher");
    let lobby = |client: &Client| client.rooms.state == ClientState::Lobby;
    beats(
        &mut Some(&mut served),
        &mut [&mut host, &mut watcher],
        &|_, clients| clients.iter().all(|client| lobby(client)),
        "both welcomed",
        10.0,
    );
    host.rooms.create_room();
    beats(
        &mut Some(&mut served),
        &mut [&mut host, &mut watcher],
        &|_, clients| clients[0].rooms.state == ClientState::Room,
        "the room made",
        10.0,
    );
    let code = host.rooms.roster.as_ref().unwrap().code.clone();
    watcher.rooms.join_room(&code);
    watcher.rooms.watch(true);
    beats(
        &mut Some(&mut served),
        &mut [&mut host, &mut watcher],
        &|served, _| {
            let room = served.as_ref().unwrap().rooms().room_of(&code);
            room.is_some_and(|room| room.members.len() == 2 && room.members[1].watching)
        },
        "the watcher in",
        10.0,
    );
    host.rooms.start_match();
    beats(
        &mut Some(&mut served),
        &mut [&mut host, &mut watcher],
        &|_, clients| clients.iter().all(|client| !client.began.is_empty()),
        "the match begun for both",
        10.0,
    );
    assert_eq!(host.began, vec![0], "the host plays the first seat");
    assert_eq!(watcher.began, vec![-1], "the watcher no seat");
    beats(
        &mut Some(&mut served),
        &mut [&mut host, &mut watcher],
        &|served, _| served.as_ref().unwrap().served(),
        "the match finished and the server served",
        120.0,
    );
    let text = log.text();
    assert!(text.contains("served 1 match(es): quitting"), "{text}");
    assert!(
        text.contains("tick ms mean"),
        "its transcript logged with its tick time"
    );
    let closed = |client: &&mut Client| client.rooms.state == ClientState::Closed;
    beats(
        &mut None,
        &mut [&mut host, &mut watcher],
        &|_, clients| clients.iter().all(closed),
        "both told the server went",
        10.0,
    );
}
