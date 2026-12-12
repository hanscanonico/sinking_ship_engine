//! RoomFixtures (from the Godot room_fixtures.gd): a `RoomServer` and its clients in one process
//! (SH12), over loopbacks that do not lie: `RoomClient`s as a menu would drive them, and raw
//! ends for packets made by hand. Match seeds and room codes come from generators of their own.

// A beat is every client polling, the server stepping, and every client polling again, but for
// a client hushed, gone without a word. The fixture owns its clients (a test holds a `Player`),
// and keeps what each was told and what the server logged, drained after every beat.

// The C# fixture is handed what makes its server end; here the server end is one `ServerEnd`
// that can stall a client's backlog, or spoil BEGIN's digest (C#'s a timeline section). Its
// server bakes on the beat (`bake_on_the_beat`), as C#'s: the same beats whatever the threads.

use crate::common;
use crate::server_rules::rules_with;
use net::shared_source::held;
use net::wire_codec::Kind;
use net::{
    ClientEvent, Draws, LoopbackTransport, NetClock, NetConditions, NetRules, Packet, RoomClient,
    RoomCodec, RoomServer, SeededDraws, ServerEvent, ServerRules, Transport, WireCodec,
};
use sim::data::{DataFiles, SinkingLoaders};
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::seed_streams::SeedStreams;
use sim::sim_rng::SimRng;
use sim::sink_scenario::SinkScenario;
use sim::ticks::Ticks;
use sim::vec2i::Vec2i;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

pub const SERVER_PEER: i32 = 1;
pub const SEED: i64 = 1701;
pub const LETTERS_SEED: i64 = 1702;

/// Seats in a flat-deck room's match: a few, so a room's players all have one and bots take
/// the rest. Not the ship's fewest: that is one, a lone seat playing alone.
pub const FLAT_SEATS: i32 = 4;

/// The server's end: a loopback, but that a client in `stalled` has stopped reading (its bytes
/// pile up unsent), and that with `spoil` a BEGIN's digest has a byte flipped on the way.
pub struct ServerEnd {
    pub inner: LoopbackTransport,
    pub stalled: BTreeSet<i32>,
    pub spoil: bool,
}

impl Transport for ServerEnd {
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        let opening = 1 + WireCodec::HASH_BYTES;
        if self.spoil && bytes.len() > opening && i32::from(bytes[opening]) == Kind::Begin as i32 {
            // The digest is BEGIN's last bytes.
            let mut changed = bytes.to_vec();
            let at = changed.len() - 7;
            changed[at] ^= 0x20;
            self.inner.send(peer, &changed);
            return;
        }

        self.inner.send(peer, bytes);
    }

    fn receive(&mut self) -> Vec<Packet> {
        self.inner.receive()
    }

    fn instant(&self) -> bool {
        self.inner.instant()
    }

    fn opened(&mut self) -> Vec<i32> {
        self.inner.opened()
    }

    fn closed(&mut self) -> Vec<i32> {
        self.inner.closed()
    }

    fn close(&mut self, peer: i32) {
        self.inner.close(peer);
    }

    fn backlog(&self, peer: i32) -> usize {
        if self.stalled.contains(&peer) {
            1 << 30
        } else {
            0
        }
    }
}

/// Draws a test may seed again mid-way, as C# sets its `SimRng`'s seed.
pub struct Reseedable(pub Arc<Mutex<SeededDraws>>);

impl Reseedable {
    pub fn seeded(seed: i64) -> Arc<Mutex<SeededDraws>> {
        Arc::new(Mutex::new(SeededDraws::new(SimRng::new(seed))))
    }
}

impl Draws for Reseedable {
    fn below(&mut self, count: i32) -> i32 {
        held(&self.0).below(count)
    }

    fn u32(&mut self) -> i64 {
        held(&self.0).u32()
    }
}

/// A client the fixture holds, by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Player(pub usize);

struct Slot {
    client: RoomClient,
    end: Arc<Mutex<LoopbackTransport>>,
    hushed: bool,
    told: Vec<ClientEvent>,
}

/// How a fixture is made: C#'s optional arguments, each `None` for its default.
#[derive(Default)]
pub struct Made {
    pub rules: Option<ServerRules>,
    pub served: Option<MatchRules>,
    pub spoil: bool,
    pub codes: Option<Box<dyn Draws + Send>>,
    pub match_seeds: Option<Box<dyn Draws + Send>>,
}

pub struct RoomFixtures {
    pub clock: NetClock,
    pub rules: ServerRules,
    pub match_rules: Arc<MatchRules>,
    /// What the server draws match seeds from, and room codes' letters.
    pub seeds: Arc<Mutex<SeededDraws>>,
    pub letters: Arc<Mutex<SeededDraws>>,
    pub server_end: Arc<Mutex<ServerEnd>>,
    pub server: RoomServer,
    /// The server's codec: what a raw end speaks.
    pub codec: RoomCodec,
    /// Every line the server logged, and every room whose match it let go.
    pub said: Vec<String>,
    pub finished: Vec<String>,
    slots: Vec<Slot>,
    next_peer: i32,
}

/// TestData.MatchRules: the default match's, loaded anew.
pub fn default_rules() -> MatchRules {
    MatchRules::load(&common::data_root(), MatchRules::DEFAULT_PATH)
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The game's net rules.
pub fn net() -> NetRules {
    common::net_rules()
}

/// TestData.FixtureScenario: a scenario of the sim's tests' fixtures, loaded anew.
pub fn fixture_scenario(name: &str) -> SinkScenario {
    let root = format!("{}/../sim/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(&root);
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The default match's rules on the flat deck: `FLAT_SEATS` seats, no countdown, and a sinking
/// (the flat deck's own scenario, afloat, when none).
pub fn flat_rules(sinking: Option<SinkScenario>) -> MatchRules {
    let mut flat = default_rules().copy();
    flat.seats = FLAT_SEATS;
    flat.countdown = 0.0;
    flat.ship = Some(Arc::new(common::layout(&common::data_root(), "flat_deck")));
    flat.sinking = Some(Arc::new(
        sinking.unwrap_or_else(|| fixture_scenario("flat")),
    ));
    flat
}

/// A server's rules as shipped, but for what a change sets.
pub fn with(change: impl FnOnce(&mut ServerRules)) -> ServerRules {
    rules_with(change)
}

impl RoomFixtures {
    /// A server of the shipped rules serving the default match.
    pub fn new() -> RoomFixtures {
        RoomFixtures::made(Made::default())
    }

    /// A server held to server rules serving a match rules' matches.
    pub fn of(rules: Option<ServerRules>, served: Option<MatchRules>) -> RoomFixtures {
        RoomFixtures::made(Made {
            rules,
            served,
            ..Made::default()
        })
    }

    /// A server held to server rules (the shipped ones by default) serving a match rules'
    /// matches (the default match's), drawing room codes from codes and match seeds from match
    /// seeds (`letters` and `seeds` by default).
    pub fn made(made: Made) -> RoomFixtures {
        let rules = made
            .rules
            .unwrap_or_else(|| ServerRules::load_default(&common::data_root()).unwrap());
        let match_rules = Arc::new(made.served.unwrap_or_else(default_rules));
        let clock = NetClock::new();
        let seeds = Reseedable::seeded(SEED);
        let letters = Reseedable::seeded(LETTERS_SEED);
        let inner = LoopbackTransport::new(
            SERVER_PEER,
            clock.clone(),
            NetConditions::default(),
            SeedStreams::derive_seat(SEED, 0),
        );
        let server_end = Arc::new(Mutex::new(ServerEnd {
            inner,
            stalled: BTreeSet::new(),
            spoil: made.spoil,
        }));
        let wire: Arc<Mutex<dyn Transport + Send>> = server_end.clone();
        let server = RoomServer::new(
            wire,
            rules.clone(),
            net(),
            Arc::clone(&match_rules),
            made.match_seeds
                .unwrap_or_else(|| Box::new(Reseedable(Arc::clone(&seeds)))),
            made.codes
                .unwrap_or_else(|| Box::new(Reseedable(Arc::clone(&letters)))),
            None,
        )
        .expect("a server of readable data");
        let mut server = server;
        server.bake_on_the_beat(true);
        let codec =
            RoomCodec::new(&RoomServer::data_hash(&match_rules, &net()).expect("readable data"));
        RoomFixtures {
            clock,
            rules,
            match_rules,
            seeds,
            letters,
            server_end,
            server,
            codec,
            said: Vec::new(),
            finished: Vec::new(),
            slots: Vec::new(),
            next_peer: SERVER_PEER + 1,
        }
    }

    /// A new end connected to the server, for packets made by hand.
    pub fn raw_end(&mut self) -> Arc<Mutex<LoopbackTransport>> {
        let end = LoopbackTransport::new(
            self.next_peer,
            self.clock.clone(),
            NetConditions::default(),
            SeedStreams::derive_seat(SEED, self.next_peer),
        );
        self.next_peer += 1;
        LoopbackTransport::link(&held(&self.server_end).inner, &end);
        Arc::new(Mutex::new(end))
    }

    /// A client known by a display name connected to the server, of a data's matches played
    /// to net rules (the server's when `None`). It says hello on the next beat.
    pub fn connect_client(&mut self, display_name: &str) -> Player {
        self.connect_with(display_name, None, None)
    }

    pub fn connect_with(
        &mut self,
        display_name: &str,
        data: Option<MatchRules>,
        net_rules: Option<NetRules>,
    ) -> Player {
        let end = self.raw_end();
        let data = data.map_or_else(|| Arc::clone(&self.match_rules), Arc::new);
        let wire: Arc<Mutex<dyn Transport + Send>> = end.clone();
        let client = RoomClient::new(wire, data, net_rules.unwrap_or_else(net), display_name)
            .expect("a client of readable data");
        self.slots.push(Slot {
            client,
            end,
            hushed: false,
            told: Vec::new(),
        });
        Player(self.slots.len() - 1)
    }

    pub fn client(&mut self, player: Player) -> &mut RoomClient {
        &mut self.slots[player.0].client
    }

    /// The end a client talks through.
    pub fn end_of(&self, player: Player) -> Arc<Mutex<LoopbackTransport>> {
        Arc::clone(&self.slots[player.0].end)
    }

    /// The peer a client is to the server.
    pub fn peer_of(&self, player: Player) -> i32 {
        held(&self.slots[player.0].end).peer
    }

    /// Parts a client from the server, as a process killed mid-match would be.
    pub fn cut(&mut self, player: Player) {
        let end = self.end_of(player);
        LoopbackTransport::unlink(&held(&self.server_end).inner, &held(&end));
    }

    /// Has clients say their match has loaded, as a scene's first frame does: an idle frame
    /// each for tick 0, taken on the next beat. A match steps once all its players have (ADR 0118).
    pub fn load(&mut self, players: &[Player]) {
        let idle = InputFrame::new(0, 0, Vec2i::new(0, 0), 0, 0);
        let bytes = self.codec.wire.encode_inputs(&[idle]);
        for player in players {
            held(&self.end_of(*player)).send(SERVER_PEER, &bytes);
        }
    }

    /// Silences a client for good, its connection left open: a machine gone without closing
    /// its socket. It is polled no more, so it answers nothing.
    pub fn hush(&mut self, player: Player) {
        self.slots[player.0].hushed = true;
    }

    fn poll_all(&mut self) {
        for slot in self.slots.iter_mut().filter(|slot| !slot.hushed) {
            slot.client.poll();
            slot.told.extend(slot.client.take_events());
        }
    }

    /// So many beats.
    pub fn beat(&mut self, count: i32) {
        for _ in 0..count {
            self.clock.advance(Ticks::SECONDS_PER_TICK);
            self.poll_all();
            self.server.step();
            for event in self.server.take_events() {
                match event {
                    ServerEvent::Logged(line) => self.said.push(line),
                    ServerEvent::MatchFinished(code) => self.finished.push(code),
                }
            }

            self.poll_all();
        }
    }

    /// So many clients welcomed in one room, the first its creator and host.
    pub fn room_of(&mut self, count: usize) -> Vec<Player> {
        let players: Vec<Player> = (0..count)
            .map(|index| self.connect_client(&format!("Player {index}")))
            .collect();
        self.beat(1);
        self.client(players[0]).create_room();
        self.beat(1);
        let code = self.code_of(players[0]);
        for player in &players[1..] {
            self.client(*player).join_room(&code);
        }

        self.beat(1);
        players
    }

    /// The code of the room a client is in.
    pub fn code_of(&mut self, player: Player) -> String {
        self.client(player)
            .roster
            .as_ref()
            .expect("a client in a room")
            .code
            .clone()
    }

    /// Where a client's events stand now: what it is told from here on is after it.
    pub fn mark(&mut self, player: Player) -> usize {
        let slot = &mut self.slots[player.0];
        slot.told.extend(slot.client.take_events());
        slot.told.len()
    }

    fn told_since(&mut self, player: Player, from: usize) -> &[ClientEvent] {
        let slot = &mut self.slots[player.0];
        slot.told.extend(slot.client.take_events());
        &slot.told[from..]
    }

    /// The reasons a client was refused for since a mark, as they came (C#'s `Refusals`).
    pub fn refusals(&mut self, player: Player, from: usize) -> Vec<i32> {
        let told = self.told_since(player, from);
        told.iter()
            .filter_map(|event| match event {
                ClientEvent::Refused(reason) => Some(*reason),
                _ => None,
            })
            .collect()
    }

    /// The matches a client began since a mark, and its seat in each.
    pub fn begun(&mut self, player: Player, from: usize) -> Vec<(Arc<MatchConfig>, i32)> {
        let told = self.told_since(player, from);
        told.iter()
            .filter_map(|event| match event {
                ClientEvent::Began { config, seat } => Some((Arc::clone(config), *seat)),
                _ => None,
            })
            .collect()
    }

    /// The reasons a client's connection closed for since a mark.
    pub fn closings(&mut self, player: Player, from: usize) -> Vec<i32> {
        let told = self.told_since(player, from);
        told.iter()
            .filter_map(|event| match event {
                ClientEvent::Closed(reason) => Some(*reason),
                _ => None,
            })
            .collect()
    }

    /// Whether a client was welcomed since a mark.
    pub fn welcomed(&mut self, player: Player, from: usize) -> bool {
        let told = self.told_since(player, from);
        told.iter()
            .any(|event| matches!(event, ClientEvent::Welcomed))
    }

    /// The server's room a client is in.
    pub fn room(&mut self, player: Player) -> &mut net::Room {
        let code = self.code_of(player);
        self.server.room_of_mut(&code).expect("the client's room")
    }

    /// Whether the server logged a line holding a text.
    pub fn logged(&self, text: &str) -> bool {
        self.said.iter().any(|line| line.contains(text))
    }

    /// The reason of the REFUSED an end has been sent, or -1 when none came.
    pub fn refusal(&self, end: &Arc<Mutex<LoopbackTransport>>) -> i64 {
        let mut reason = -1;
        for packet in held(end).receive() {
            if let Some(message) = self.codec.decode(&packet.bytes) {
                if message.kind == Kind::Refused {
                    reason = message.value;
                }
            }
        }

        reason
    }

    /// A HELLO from an end, said and answered.
    pub fn hello(&mut self, end: &Arc<Mutex<LoopbackTransport>>, display_name: &str) {
        let hello = self.codec.encode_hello(display_name);
        held(end).send(SERVER_PEER, &hello);
        self.beat(1);
        held(end).receive();
    }
}
