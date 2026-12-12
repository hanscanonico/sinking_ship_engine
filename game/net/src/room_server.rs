//! The server (SH12; the Unity port's `RoomServer`): rooms over one `Transport`, stepped a beat
//! at a time (each beat one tick of every match on) by whatever keeps its time. Nothing here is
//! the engine's: the tests drive it over a loopback, a server process over a socket.

// Every client is hostile until it is not (R9): its first packet must be a HELLO of this
// protocol and data with a name ServerRules accepts, or it is refused (VERSION and DATA name the
// mismatch) and closed; so is one whose packet is too big, unreadable or of a server's kind.

// So is one sending too many packets a second or too many CREATEs and JOINs, silent too long or
// no longer reading. A client's input only reaches its own seat: the seat is the connection's,
// never the packet's, and one who watches has none.

// A room holds players_per_room members, watchers among them, and no more players than its
// match's seats (ROOM_FULL). A room whose step panics is closed; the others play on.

// Rooms and connections are capped (a client past the cap told so), an idle room closed, a
// finished match let go, a player silent too long given up for gone, and the matches built a
// second, and by one connection, capped.

// A QUICK game needs no code: the client joins the oldest waiting quick game with room for it,
// or a new one, which starts on its own quick_wait after it was made or once full, bots on the
// rest, and again quick_wait after each match. Its host may start it sooner; its code still works.

// A private room's host chooses its match (CHOICES, checked by `RoomOffer`), shown to its members
// in ROSTER and carried by BEGIN; a quick game plays the next of the rules' quick_ships, in turn.

// Codes and seeds come from separate `Draws`, so no seed a player is shown says anything of a
// code. Each room's match speaks its own clone of the room codec's `WireCodec` (one in C#): its
// state is a cache of what it last put, so a clone says the same bytes.

// C#'s events (`Logged`, `MatchFinished`) are a queue the caller drains (`take_events`), in the
// order they happened; each log_interval it logs every running room's tick time, round trips
// and bandwidth, timed by the clock in microseconds the server is given (none: every time 0).

// Part from the reference: no timeline goes to the players, who bake her sinking themselves and
// check it against BEGIN's digest; the server bakes its own off the beat (`Baking`, ADR 0118).

// Rust's borrows: what the server is besides its rooms is a `Hall`, so a room borrowed from the
// map and the hall are two borrows; a connection's room is its code, where C# holds the room.

use crate::draws::Draws;
use crate::net_rules::NetRules;
use crate::room::{default_bake, no_clock, Bake, Baking, Microseconds, Room, RoomPhase};
use crate::room_choices::{RoomChoices, RoomOffer};
use crate::room_codec::{Refusal, RoomCodec};
use crate::server_rules::ServerRules;
use crate::shared_source::held;
use crate::wire_codec::{Kind, Mismatch, WireCodec};
use indexmap::IndexMap;
use shoal_net::{Packet, Transport};
use sim::ai::bot_input_source::BotInputSource;
use sim::ai::bot_profile::BotProfile;
use sim::fleet::Fleet;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::sim_text::SimText;
use sim::snapshot_digest::sha256_hex;
use sim::ticks::Ticks;
use std::any::Any;
use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// What the server tells whoever runs it, in the order it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerEvent {
    /// A line for the server's log.
    Logged(String),
    /// A room's match has finished and been let go: its linger over, or everyone gone.
    MatchFinished(String),
}

/// Where a connection is: waiting for its HELLO, welcomed and in no room, in a room, or refused
/// and about to be closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Hello,
    Lobby,
    Room,
    Leaving,
}

/// One client's connection.
#[derive(Clone, Debug)]
pub struct Connection {
    pub peer: i32,
    pub stage: Stage,
    pub name: String,
    /// The code of the room it is in; `None` in none.
    pub room: Option<String>,
    /// The beat its stage began at.
    pub since: i32,
    /// The beat it last sent an input or a pong at, or its stage began at if later.
    pub heard: i32,
    /// Whether its match has begun and no input of it has come yet: its client is building the
    /// match, held to load_timeout rather than silence_timeout.
    pub loading: bool,
    /// The beat its loading ends at, load_timeout after its match began: a watcher's, sending
    /// no input, then over; a player still loading then let go. -1 when not loading.
    pub load_ends: i32,
    /// The CREATEs and JOINs it has used of room_attempts, and the beat the next one given back
    /// is counted from: one each attempt_refill.
    pub attempts: i32,
    pub attempts_from: i32,
    /// The beat it last started a match at; -1 when it never has.
    pub started: i32,
    /// Its packets in the current second.
    pub packets: PerSecond,
    /// The last PING's stamp, the beat it went at and when, in microseconds; -1 when none is out.
    pub ping_stamp: i64,
    pub ping_beat: i32,
    pub ping_usec: i64,
    pub rtt_ms: VecDeque<f64>,
}

impl Connection {
    pub fn new(peer_id: i32, beat: i32) -> Connection {
        Connection {
            peer: peer_id,
            stage: Stage::Hello,
            name: String::new(),
            room: None,
            since: beat,
            heard: beat,
            loading: false,
            load_ends: -1,
            attempts: 0,
            attempts_from: beat,
            started: -1,
            packets: PerSecond::new(beat),
            ping_stamp: -1,
            ping_beat: 0,
            ping_usec: 0,
            rtt_ms: VecDeque::new(),
        }
    }

    fn who(&self) -> String {
        if self.name.is_empty() {
            return format!("peer {}", self.peer);
        }

        format!("{} (peer {})", self.name, self.peer)
    }
}

/// A count over the current second of beats, begun again once a second is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerSecond {
    /// The beat the second began at, and the count in it.
    pub from: i32,
    pub count: i32,
}

impl PerSecond {
    pub fn new(beat: i32) -> PerSecond {
        PerSecond {
            from: beat,
            count: 0,
        }
    }

    /// The count of the second a beat is in.
    pub fn at(&mut self, beat: i32) -> i32 {
        if beat.wrapping_sub(self.from) >= Ticks::RATE {
            self.from = beat;
            self.count = 0;
        }

        self.count
    }

    /// Counts one more on a beat; the count then.
    pub fn add(&mut self, beat: i32) -> i32 {
        self.count = self.at(beat) + 1;
        self.count
    }
}

/// Everything of the server but its rooms.
struct Hall {
    wire: Arc<Mutex<dyn Transport + Send>>,
    rules: ServerRules,
    net: NetRules,
    /// The ships and tiers its rooms may play, and what checks a host's choices.
    offer: RoomOffer,
    /// How many quick matches have taken their ship from quick_ships: the next takes the next.
    rotation: usize,
    codec: RoomCodec,
    seeds: Box<dyn Draws + Send>,
    codes: Box<dyn Draws + Send>,
    microseconds: Microseconds,
    beat: i32,
    /// The stamp of the last ping sent, counted as a u32.
    pings: i64,
    /// The matches built in the current second.
    starts: PerSecond,
    /// Peer id → Connection.
    connections: IndexMap<i32, Connection>,
    /// Peer id → the beat it was turned away at, the server full: closed refusal_linger later,
    /// once it has read why. Never more than max_connections at once.
    full: IndexMap<i32, i32>,
    events: Vec<ServerEvent>,
    /// Whether a beat waits for a bake begun on it (`bake_on_the_beat`); what a bake runs; the
    /// bakes not yet over, the starting rooms' and those of rooms closed mid-bake (`orphans`).
    bake_on_beat: bool,
    bake: Bake,
    bakes: usize,
    orphans: Vec<Baking>,
}

pub struct RoomServer {
    hall: Hall,
    /// Code → Room.
    rooms: IndexMap<String, Room>,
}

/// The server's own rules, tuned without a release of the game: none of a match is read from
/// them but what BEGIN carries (its choices), so the HELLO hash leaves them out.
const SERVER_OWN: &str = "net/server.json";

impl RoomServer {
    /// The most round trips a connection keeps, oldest dropped first.
    pub const RTT_SAMPLES: usize = 512;

    /// Codes drawn for one room before the server gives up on it: a free one comes at the first
    /// draw but for a sliver of the time, unless the `Draws` are broken.
    pub const CODE_DRAWS: i32 = 16;

    /// A server of a match rules' matches over a wire (shared: the caller keeps its own clone to
    /// poll a socket), seeds drawn from seeds and codes' letters from codes, its ticks and round
    /// trips timed in microseconds (none: all zero); why not, where its data does not read.
    pub fn new(
        wire: Arc<Mutex<dyn Transport + Send>>,
        server_rules: ServerRules,
        net_rules: NetRules,
        match_rules: Arc<MatchRules>,
        seeds: Box<dyn Draws + Send>,
        codes: Box<dyn Draws + Send>,
        microseconds: Option<Microseconds>,
    ) -> Result<RoomServer, String> {
        let codec = RoomCodec::new(&Self::data_hash(&match_rules, &net_rules)?);
        Ok(RoomServer {
            hall: Hall {
                wire,
                rules: server_rules,
                net: net_rules,
                offer: RoomOffer::new(&match_rules),
                rotation: 0,
                codec,
                seeds,
                codes,
                microseconds: microseconds.unwrap_or_else(no_clock),
                beat: 0,
                pings: 0,
                starts: PerSecond::new(0),
                connections: IndexMap::new(),
                full: IndexMap::new(),
                events: Vec::new(),
                bake_on_beat: false,
                bake: default_bake(),
                bakes: 0,
                orphans: Vec::new(),
            },
            rooms: IndexMap::new(),
        })
    }

    /// The hash a client's data must match at its HELLO: every data file but `locale/` and
    /// SERVER_OWN by path and bytes, `SIM_BUILD`, the protocol, and the `match_hash` of each
    /// pace's match of the match rules' own ship; why not, where none reads.
    pub fn data_hash(
        match_rules: &Arc<MatchRules>,
        net_rules: &NetRules,
    ) -> Result<String, String> {
        let files = Self::files_hash(Path::new(&match_rules.data_root))
            .map_err(|error| format!("data: {}: {error}", match_rules.data_root))?;
        let mut described = vec![
            WireCodec::SIM_BUILD.to_string(),
            WireCodec::PROTOCOL_VERSION.to_string(),
            files,
        ];

        // The rules as read, which a tool's or a test's may change: so is a client's whose paced
        // or fast clock, bonus rules or kinds, or net rules differ refused, whatever its files.
        let over = MatchChoices::new();
        for fast in [false, true] {
            let choices = RoomChoices {
                fast,
                ..RoomChoices::default()
            };
            let config = choices.config(match_rules, &over, 0)?;
            described.push(WireCodec::match_hash(&config, net_rules));
        }

        Ok(WireCodec::sha256_text(&described.join("|")))
    }

    /// The hash of a data folder's files but `locale/`'s and SERVER_OWN, each by its path (`/`
    /// between folders) and bytes, a carriage return none, in path order; read once a process.
    fn files_hash(data_root: &Path) -> io::Result<String> {
        static READ: OnceLock<Mutex<IndexMap<PathBuf, String>>> = OnceLock::new();
        let read = READ.get_or_init(Mutex::default);
        if let Some(hash) = held(read).get(data_root) {
            return Ok(hash.clone());
        }

        let mut paths = Vec::new();
        Self::files_under(data_root, "", &mut paths)?;
        if paths.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no data files"));
        }

        paths.sort();
        let mut all = Vec::new();
        for path in &paths {
            let mut bytes = fs::read(data_root.join(path))?;
            bytes.retain(|byte| *byte != b'\r');
            all.extend_from_slice(path.as_bytes());
            all.push(0);
            all.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            all.extend_from_slice(&bytes);
        }

        let hash = sha256_hex(&all);
        held(read).insert(data_root.to_path_buf(), hash.clone());
        Ok(hash)
    }

    /// The files of a folder and its folders, by their paths from the data folder (`under`).
    fn files_under(folder: &Path, under: &str, paths: &mut Vec<String>) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if under.is_empty() {
                name
            } else {
                format!("{under}/{name}")
            };
            let found = fs::metadata(entry.path())?;
            if found.is_dir() && path != "locale" {
                Self::files_under(&entry.path(), &path, paths)?;
            } else if found.is_file() && path != SERVER_OWN {
                paths.push(path);
            }
        }

        Ok(())
    }

    /// Every reason a server of these rules cannot run; empty when it can.
    pub fn problems(
        server_rules: &ServerRules,
        net_rules: &NetRules,
        match_rules: &Arc<MatchRules>,
    ) -> Vec<String> {
        let mut found = server_rules.problems();
        found.extend(net_rules.problems());
        found.extend(match_rules.problems());
        if found.is_empty() {
            if let Err(why) = Self::data_hash(match_rules, net_rules) {
                found.push(why);
            }

            let offer = RoomOffer::new(match_rules);
            let standard = RoomChoices::standard(server_rules);
            if let Err(why) = offer
                .check(&standard, 0)
                .and_then(|own| offer.config(&own, 0))
            {
                found.push(format!("match: {why}"));
            }

            for ship in &server_rules.quick_ships {
                let quick = RoomChoices {
                    ship: ship.clone(),
                    ..standard.clone()
                };
                if let Err(why) = offer.check(&quick, server_rules.players_per_room) {
                    found.push(format!("server: quick_ships: {why}"));
                }
            }

            if server_rules.players_per_room > match_rules.seats {
                found.push("server: players_per_room must be at most the match's seats".into());
            }

            match BotProfile::for_tier(&match_rules.data_root, &match_rules.bot_tier) {
                Ok(Some(profile)) => found.extend(profile.problems()),
                Ok(None) => found.push(format!(
                    "bot: no profile for the tier {}",
                    match_rules.bot_tier
                )),
                Err(error) => found.push(error.to_string()),
            }
        }

        found
    }

    pub fn room_of(&self, code: &str) -> Option<&Room> {
        self.rooms.get(code)
    }

    pub fn room_of_mut(&mut self, code: &str) -> Option<&mut Room> {
        self.rooms.get_mut(code)
    }

    pub fn room_count(&self) -> i32 {
        self.rooms.len() as i32
    }

    pub fn connection_count(&self) -> i32 {
        self.hall.connections.len() as i32
    }

    pub fn connection_of(&self, peer: i32) -> Option<&Connection> {
        self.hall.connections.get(&peer)
    }

    /// The stamp of the last ping sent, counted as a u32.
    pub fn pings(&self) -> i64 {
        self.hall.pings
    }

    /// Sets the ping count: a test brings it to its wrap, as Godot's test sets the field.
    pub fn set_pings(&mut self, stamp: i64) {
        self.hall.pings = stamp;
    }

    /// What has happened since the last call, in order (C#'s `Logged` and `MatchFinished`).
    pub fn take_events(&mut self) -> Vec<ServerEvent> {
        std::mem::take(&mut self.hall.events)
    }

    /// One beat: what has come taken in, every room's match a tick on, then the clocks:
    /// timeouts, pings, idle rooms, the log. A room whose step panics is closed (ROOM_CLOSED).
    pub fn step(&mut self) {
        self.hall.beat = self.hall.beat.wrapping_add(1);
        self.take_in();
        self.hall.reap();
        let codes: Vec<String> = self.rooms.keys().cloned().collect();
        for code in codes {
            let Self { hall, rooms } = self;
            // Unwind safe as asserted: a room that panics is closed and dropped, and the hall
            // keeps only counters and queues, each whole between the statements that change it.
            let stepped = panic::catch_unwind(AssertUnwindSafe(|| {
                rooms
                    .get_mut(&code)
                    .is_some_and(|room| hall.step_room(room))
            }));
            match stepped {
                Ok(false) => {}
                Ok(true) => self.close_room(&code, "her sinking's bake failed"),
                Err(payload) => {
                    let why = Self::panic_text(payload.as_ref());
                    self.close_room(&code, &format!("it panicked stepping: {why}"));
                }
            }
        }

        self.keep_time();
    }

    /// Has each beat wait for the bakes begun on it, BEGIN going on the beat of START as in C#,
    /// when on: a test's or a tool's server, whose beats go the same whatever its threads' pace.
    pub fn bake_on_the_beat(&mut self, on: bool) {
        self.hall.bake_on_beat = on;
    }

    /// Has each bake run this instead of building the match's schedule: a test's, to hold a
    /// bake until it lets it go, or to make one panic.
    pub fn bake_by(&mut self, bake: Bake) {
        self.hall.bake = bake;
    }

    /// The bakes not yet over, the starting rooms' and those of rooms closed mid-bake.
    pub fn bake_count(&self) -> usize {
        self.hall.bakes
    }

    /// Connections opened and closed, and packets taken in, between beats as well as on them: a
    /// pong is timed as it comes, and a frame waits in its seat's buffer. A peer that opened and
    /// closed since the last look is never a connection at all.
    pub fn take_in(&mut self) {
        let closed = held(&self.hall.wire).closed();
        let mut gone = BTreeSet::new();
        for peer in closed {
            gone.insert(peer);
            self.forget(peer);
        }

        let opened = held(&self.hall.wire).opened();
        for peer in opened {
            if !gone.contains(&peer) {
                self.hall.accept(peer);
            }
        }

        let packets = held(&self.hall.wire).receive();
        for packet in packets {
            self.take(packet);
        }
    }

    fn forget(&mut self, peer: i32) {
        self.hall.full.shift_remove(&peer);
        let Some(connection) = self.hall.connections.get(&peer) else {
            return;
        };
        if connection.stage != Stage::Leaving {
            let line = format!("{} disconnected", connection.who());
            self.hall.say(line);
        }

        self.leave_room(peer);
        self.hall.connections.shift_remove(&peer);
    }

    fn take(&mut self, packet: Packet) {
        let peer = packet.peer;
        let beat = self.hall.beat;
        let Some(connection) = self.hall.connections.get_mut(&peer) else {
            return;
        };
        if connection.stage == Stage::Leaving {
            return;
        }

        if connection.packets.add(beat) > self.hall.rules.packets_per_second {
            self.turn_away(peer, Refusal::Flood);
            return;
        }

        if packet.bytes.len() > usize::try_from(self.hall.rules.packet_bytes).unwrap_or(0) {
            self.turn_away(peer, Refusal::Malformed);
            return;
        }

        if connection.stage == Stage::Hello {
            self.hello(peer, &packet.bytes);
            return;
        }

        let Some(message) = self.hall.codec.decode(&packet.bytes) else {
            self.turn_away(peer, Refusal::Malformed);
            return;
        };
        match message.kind {
            Kind::Input => {
                // Only a seated player's, to their room's match, whose host reads it as the
                // connection's seat's; late ones from a room left are dropped unread.
                connection.heard = beat;
                connection.loading = false;
                let at = connection
                    .room
                    .as_ref()
                    .and_then(|code| self.rooms.get(code));
                if let Some(at) = at.filter(|at| at.phase == RoomPhase::Playing) {
                    held(&at.wire).deliver(packet);
                }
            }
            Kind::Pong => {
                connection.heard = beat;
                self.hall.pong(peer, message.value);
            }
            Kind::Create => self.create(peer),
            Kind::Quick => self.quick_game(peer),
            Kind::Join => self.join(peer, &message.text),
            Kind::Start => self.start_match(peer),
            Kind::Choices => {
                let asked = message.choices.unwrap_or_default();
                self.choose(peer, &asked);
            }
            Kind::Watch => self.watch(peer, message.value == 1),
            Kind::Leave => self.leave(peer),
            _ => self.turn_away(peer, Refusal::Malformed),
        }
    }

    fn hello(&mut self, peer: i32, bytes: &[u8]) {
        match self.hall.codec.wire.mismatch_of(bytes) {
            Mismatch::Version => {
                self.turn_away(peer, Refusal::Version);
                return;
            }
            Mismatch::Data => {
                self.turn_away(peer, Refusal::Data);
                return;
            }
            Mismatch::None | Mismatch::Malformed => {}
        }

        let message = self.hall.codec.decode(bytes);
        let Some(message) = message.filter(|message| message.kind == Kind::Hello) else {
            self.turn_away(peer, Refusal::Malformed);
            return;
        };
        let cleaned = self.hall.rules.clean_name(&message.text);
        if cleaned.is_empty() {
            self.turn_away(peer, Refusal::Name);
            return;
        }

        self.hall.connection(peer).name = cleaned;
        self.hall.enter(peer, Stage::Lobby);
        let welcome = self.hall.codec.encode_bare(Kind::Welcome);
        self.hall.send(peer, &welcome);
        let line = format!("{} said hello", self.hall.connection(peer).who());
        self.hall.say(line);
    }

    fn create(&mut self, peer: i32) {
        if self.hall.connection(peer).room.is_some() {
            self.hall.refuse(peer, Refusal::InRoom);
            return;
        }

        if !self.attempt(peer) {
            return;
        }

        if let Some(code) = self.new_room(peer) {
            let choices = self.hall.standard_choices();
            self.rooms[&code].choices = choices;
            self.seat(peer, &code);
        }
    }

    /// Puts a connection in the waiting quick game with room for it (the oldest) or in a new one.
    fn quick_game(&mut self, peer: i32) {
        if self.hall.connection(peer).room.is_some() {
            self.hall.refuse(peer, Refusal::InRoom);
            return;
        }

        if !self.attempt(peer) {
            return;
        }

        let players_per_room = self.hall.rules.players_per_room as usize;
        let waiting = self.rooms.values().find(|waiting| {
            waiting.quick
                && waiting.phase == RoomPhase::Waiting
                && waiting.members.len() < players_per_room
                && waiting.players() < waiting.choices.seats
        });
        if let Some(code) = waiting.map(|waiting| waiting.code.clone()) {
            self.seat(peer, &code);
            return;
        }

        let Some(code) = self.new_room(peer) else {
            return;
        };
        let choices = self.hall.quick_choices();
        let ship = choices.ship.clone();
        let created = &mut self.rooms[&code];
        created.quick = true;
        created.choices = choices;
        self.hall.wait_again(created);
        self.hall
            .say(format!("room {code} is a quick game on the {ship}"));
        self.seat(peer, &code);
    }

    /// A new room made for a connection, by its code; `None`, and the connection told why, when
    /// the server holds all the rooms it may or draws no free code.
    fn new_room(&mut self, peer: i32) -> Option<String> {
        if self.rooms.len() >= usize::try_from(self.hall.rules.max_rooms).unwrap_or(0) {
            self.hall.refuse(peer, Refusal::ServerFull);
            return None;
        }

        let code = self.new_code();
        if code.is_empty() {
            let line = format!(
                "no free room code drawn for {}",
                self.hall.connection(peer).who()
            );
            self.hall.say(line);
            self.hall.refuse(peer, Refusal::Busy);
            return None;
        }

        let through: Box<dyn Transport + Send> = Box::new(Arc::clone(&self.hall.wire));
        let microseconds = Some(Arc::clone(&self.hall.microseconds));
        let created = Room::new(&code, through, self.hall.beat, microseconds);
        self.rooms.insert(code.clone(), created);
        let line = format!(
            "room {code} created by {}",
            self.hall.connection(peer).who()
        );
        self.hall.say(line);
        Some(code)
    }

    fn join(&mut self, peer: i32, typed: &str) {
        if self.hall.connection(peer).room.is_some() {
            self.hall.refuse(peer, Refusal::InRoom);
            return;
        }

        if !self.attempt(peer) {
            return;
        }

        let code = RoomCodec::normalize_code(typed);
        let players_per_room = self.hall.rules.players_per_room as usize;
        match self.rooms.get(&code) {
            None => self.hall.refuse(peer, Refusal::NoRoom),
            Some(joined) if joined.phase != RoomPhase::Waiting => {
                self.hall.refuse(peer, Refusal::Playing);
            }
            Some(joined)
                if joined.members.len() >= players_per_room
                    || joined.players() >= joined.choices.seats =>
            {
                self.hall.refuse(peer, Refusal::RoomFull);
            }
            Some(_) => self.seat(peer, &code),
        }
    }

    /// Counts a CREATE or JOIN of a connection's, one of those used given back each
    /// attempt_refill; false, and the connection turned away, when it is one too many.
    fn attempt(&mut self, peer: i32) -> bool {
        let refill = ServerRules::beats(self.hall.rules.attempt_refill);
        let beat = self.hall.beat;
        let room_attempts = self.hall.rules.room_attempts;
        let connection = self.hall.connection(peer);
        let back = beat.wrapping_sub(connection.attempts_from) / refill;
        if back >= connection.attempts {
            connection.attempts = 0;
            connection.attempts_from = beat;
        } else {
            connection.attempts -= back;
            connection.attempts_from = connection.attempts_from.wrapping_add(back * refill);
        }

        connection.attempts += 1;
        if connection.attempts > room_attempts {
            self.turn_away(peer, Refusal::Attempts);
            return false;
        }

        true
    }

    fn seat(&mut self, peer: i32, code: &str) {
        let Self { hall, rooms } = self;
        let into = &mut rooms[code];
        let longest = hall.rules.name_length;
        let name = into.free_name(&hall.connection(peer).name, longest);
        into.add(peer, &name, hall.beat);
        hall.connection(peer).room = Some(code.to_string());
        hall.enter(peer, Stage::Room);
        let line = format!(
            "room {code}: {} is in ({}/{})",
            hall.connection(peer).who(),
            into.members.len(),
            hall.rules.players_per_room
        );
        hall.say(line);
        hall.send_rosters(into);
    }

    fn start_match(&mut self, peer: i32) {
        let Self { hall, rooms } = self;
        let Some(at) = hall
            .connection(peer)
            .room
            .clone()
            .and_then(|code| rooms.get_mut(&code))
        else {
            hall.refuse(peer, Refusal::NoRoom);
            return;
        };
        if at.host_peer() != peer {
            hall.refuse(peer, Refusal::NotHost);
            return;
        }

        if at.phase != RoomPhase::Waiting {
            hall.refuse(peer, Refusal::Playing);
            return;
        }

        if !at.has_players() {
            hall.refuse(peer, Refusal::NoPlayers);
            return;
        }

        if at.players() > at.choices.seats {
            hall.refuse(peer, Refusal::Choices);
            return;
        }

        if !hall.may_build(Some(peer)) {
            hall.refuse(peer, Refusal::Busy);
            return;
        }

        if !hall.begin_match(at, Some(peer)) {
            hall.refuse(peer, Refusal::Busy);
        }
    }

    /// A host's choices for its waiting private room's match: kept and shown to every member
    /// when the server plays such a match, else CHOICES refused and the room's left as they were.
    fn choose(&mut self, peer: i32, asked: &RoomChoices) {
        let Self { hall, rooms } = self;
        let Some(at) = hall
            .connection(peer)
            .room
            .clone()
            .and_then(|code| rooms.get_mut(&code))
        else {
            hall.refuse(peer, Refusal::NoRoom);
            return;
        };
        if at.host_peer() != peer {
            hall.refuse(peer, Refusal::NotHost);
            return;
        }

        if at.phase != RoomPhase::Waiting {
            hall.refuse(peer, Refusal::Playing);
            return;
        }

        let checked = if at.quick {
            Err("a quick game plays the server's ships".to_string())
        } else {
            hall.offer.check(asked, at.players())
        };
        let chosen = match checked {
            Ok(chosen) => chosen,
            Err(why) => {
                let line = format!("room {}: choices refused: {why}", at.code);
                hall.say(line);
                hall.refuse(peer, Refusal::Choices);
                return;
            }
        };
        if chosen == at.choices {
            return;
        }

        at.choices = chosen;
        at.since = hall.beat;
        let line = format!("room {}: {}", at.code, described(&at.choices));
        hall.say(line);
        hall.send_rosters(at);
    }

    /// Has a connection watch its room's matches when on, else play them: its own say, while
    /// the room waits.
    fn watch(&mut self, peer: i32, on: bool) {
        let Self { hall, rooms } = self;
        let Some(at) = hall
            .connection(peer)
            .room
            .clone()
            .and_then(|code| rooms.get_mut(&code))
        else {
            hall.refuse(peer, Refusal::NoRoom);
            return;
        };
        if at.phase != RoomPhase::Waiting {
            hall.refuse(peer, Refusal::Playing);
            return;
        }

        let watching = at
            .member_of(peer)
            .expect("a connection's room has it")
            .watching;
        if watching == on {
            return;
        }

        // A player more than the seats the room's match has.
        if !on && at.players() >= at.choices.seats {
            hall.refuse(peer, Refusal::RoomFull);
            return;
        }

        let member = at.member_of_mut(peer).expect("a connection's room has it");

        member.watching = on;
        at.since = hall.beat;
        let does = if on { "watches" } else { "plays" };
        let line = format!("room {}: {} {does}", at.code, hall.connection(peer).who());
        hall.say(line);
        hall.send_rosters(at);
    }

    fn leave(&mut self, peer: i32) {
        if self.hall.connection(peer).room.is_none() {
            return;
        }

        self.leave_room(peer);
        self.hall.enter(peer, Stage::Lobby);
    }

    /// Takes a connection out of its room, if it is in one: the room's other players are told,
    /// or the room is closed when nobody is left in it.
    fn leave_room(&mut self, peer: i32) {
        let Some(code) = self.hall.connection(peer).room.take() else {
            return;
        };
        let name = self.hall.connection(peer).name.clone();
        let beat = self.hall.beat;
        let left = &mut self.rooms[&code];
        let seat = left
            .member_of(peer)
            .expect("a connection's room has it")
            .seat;
        let hosted = left.host_peer() == peer;
        left.remove(peer, beat);
        let line = if left.phase == RoomPhase::Playing && seat < 0 {
            format!("room {code}: {name} left, watching no more")
        } else if left.phase == RoomPhase::Playing {
            format!("room {code}: {name} left · seat {seat} to a bot")
        } else {
            format!("room {code}: {name} left")
        };
        self.hall.say(line);
        if left.present().is_empty() {
            self.close_room(&code, "everyone left");
            return;
        }

        let left = &self.rooms[&code];
        if hosted {
            let hosting = left.member_of(left.host_peer()).expect("a host");
            let line = format!("room {code}: {} hosts now", hosting.name);
            self.hall.say(line);
        }

        self.hall.send_rosters(left);
    }

    /// Timeouts, backlogs, pings, idle rooms and the periodic log.
    fn keep_time(&mut self) {
        let beat = self.hall.beat;
        let linger = ServerRules::beats(self.hall.rules.refusal_linger);
        let silence = ServerRules::beats(self.hall.rules.silence_timeout);
        let loading = ServerRules::beats(self.hall.rules.load_timeout);
        let full: Vec<(i32, i32)> = self.hall.full.iter().map(|(p, at)| (*p, *at)).collect();
        for (peer, at) in full {
            if beat.wrapping_sub(at) >= linger {
                self.hall.full.shift_remove(&peer);
                held(&self.hall.wire).close(peer);
            }
        }

        let ping_beats = ServerRules::beats(self.hall.rules.ping_interval);
        let pinging = beat % ping_beats == 0;
        let peers: Vec<i32> = self.hall.connections.keys().copied().collect();
        for peer in peers {
            let Some(connection) = self.hall.connections.get_mut(&peer) else {
                continue;
            };
            let waited = beat.wrapping_sub(connection.since);
            let mut stalled = false;
            if connection.loading && connection.load_ends >= 0 && beat >= connection.load_ends {
                connection.loading = false;
                connection.load_ends = -1;
                stalled = Hall::seated(connection, &self.rooms);
            }

            // A silent player stalled goes as silent while loading, the reference's word for it.
            let still_loading = connection.loading || stalled;
            let quiet = beat.wrapping_sub(connection.heard);
            let ping_due = connection.ping_stamp == -1
                || beat.wrapping_sub(connection.ping_beat) >= 2 * ping_beats;
            match connection.stage {
                Stage::Leaving => {
                    if waited >= linger {
                        self.hall.connections.shift_remove(&peer);
                        held(&self.hall.wire).close(peer);
                    }
                }
                Stage::Hello => {
                    if waited >= ServerRules::beats(self.hall.rules.hello_timeout) {
                        self.turn_away(peer, Refusal::Timeout);
                    }
                }
                Stage::Lobby if waited >= ServerRules::beats(self.hall.rules.lobby_timeout) => {
                    self.turn_away(peer, Refusal::Timeout);
                }
                Stage::Room if quiet >= (if still_loading { loading } else { silence }) => {
                    let why = if still_loading {
                        " loading its match"
                    } else {
                        ""
                    };
                    let line = format!("{} went silent{why}", connection.who());
                    self.hall.say(line);
                    self.turn_away(peer, Refusal::Timeout);
                }
                // A player whose match it still has not loaded by load_timeout held the match
                // that long: let go, its seat a bot's, so it cannot hold the next one too.
                Stage::Room if stalled => {
                    let line = format!("{} never loaded its match", connection.who());
                    self.hall.say(line);
                    self.turn_away(peer, Refusal::Timeout);
                }
                _ if held(&self.hall.wire).backlog(peer)
                    > usize::try_from(self.hall.rules.outbound_backlog).unwrap_or(0) =>
                {
                    let line = format!("{} stopped reading", connection.who());
                    self.hall.say(line);
                    self.leave_room(peer);
                    self.hall.connections.shift_remove(&peer);
                    held(&self.hall.wire).close(peer);
                }
                _ if pinging && ping_due => {
                    // One out twice the interval was lost, or its pong was: a new one replaces it.
                    self.hall.ping(peer);
                }
                _ => {}
            }
        }

        let idle_timeout = ServerRules::beats(self.hall.rules.idle_room_timeout);
        let idle: Vec<String> = self
            .rooms
            .values()
            .filter(|waiting| {
                waiting.phase == RoomPhase::Waiting
                    && !waiting.quick
                    && beat.wrapping_sub(waiting.since) >= idle_timeout
            })
            .map(|waiting| waiting.code.clone())
            .collect();
        for code in idle {
            self.close_room(&code, "idle");
        }

        if beat % ServerRules::beats(self.hall.rules.log_interval) == 0 {
            for running in self.rooms.values() {
                if running.phase == RoomPhase::Playing {
                    self.hall.report(running, "so far");
                }
            }
        }
    }

    /// What a panic said, as far as it said it in text.
    fn panic_text(payload: &(dyn Any + Send)) -> String {
        if let Some(text) = payload.downcast_ref::<&str>() {
            return (*text).to_string();
        }

        payload
            .downcast_ref::<String>()
            .cloned()
            .unwrap_or_else(|| "no message".to_string())
    }

    fn close_room(&mut self, code: &str, why: &str) {
        let Some(mut closing) = self.rooms.shift_remove(code) else {
            return;
        };
        if let Some(baking) = closing.baking.take() {
            self.hall.orphans.push(baking);
        }

        if closing.phase == RoomPhase::Finished {
            self.hall
                .events
                .push(ServerEvent::MatchFinished(code.to_string()));
        }

        for player in closing.present() {
            let here = self.hall.connections.get(&player.peer);
            if here.is_some_and(|connection| connection.room.as_deref() == Some(code)) {
                self.hall.connection(player.peer).room = None;
                self.hall.enter(player.peer, Stage::Lobby);
                self.hall.refuse(player.peer, Refusal::RoomClosed);
            }
        }

        self.hall.say(format!("room {code} closed: {why}"));
    }

    /// A code no room has: `CODE_LENGTH` letters of `CODE_LETTERS` from the codes' `Draws`,
    /// drawn until one is free (max_rooms being a sliver of the codes there are), or "" when the
    /// `Draws` cannot draw, or `CODE_DRAWS` codes were all taken.
    fn new_code(&mut self) -> String {
        let letters: Vec<char> = RoomCodec::CODE_LETTERS.chars().collect();
        for _ in 0..Self::CODE_DRAWS {
            let mut code = String::new();
            for _ in 0..RoomCodec::CODE_LENGTH {
                let drawn = self.hall.codes.below(letters.len() as i32);
                if drawn < 0 {
                    return String::new();
                }

                code.push(letters[drawn as usize]);
            }

            if !self.rooms.contains_key(&code) {
                return code;
            }
        }

        String::new()
    }

    /// Refuses a connection for a reason and closes it once it has had refusal_linger to read
    /// why: a socket closed at once can lose what was sent last.
    fn turn_away(&mut self, peer: i32, reason: Refusal) {
        self.hall.refuse(peer, reason);
        let line = format!(
            "{} turned away: {}",
            self.hall.connection(peer).who(),
            RoomCodec::REFUSAL_NAMES[reason as usize]
        );
        self.hall.say(line);
        self.leave_room(peer);
        self.hall.enter(peer, Stage::Leaving);
    }
}

impl Hall {
    /// A connection the server holds: every caller has found it there first.
    fn connection(&mut self, peer: i32) -> &mut Connection {
        self.connections
            .get_mut(&peer)
            .expect("a connection the server holds")
    }

    fn send(&mut self, peer: i32, bytes: &[u8]) {
        held(&self.wire).send(peer, bytes);
    }

    fn say(&mut self, line: String) {
        self.events.push(ServerEvent::Logged(line));
    }

    /// A private room's choices until its host makes others: the match rules' own match at the
    /// server's pace and bonuses.
    fn standard_choices(&mut self) -> RoomChoices {
        let standard = RoomChoices::standard(&self.rules);
        self.offer.check(&standard, 0).unwrap_or(standard)
    }

    /// The next quick match's choices: the next ship of quick_ships (the match rules' own with
    /// none, or should the data no longer play her) by the server's rules.
    fn quick_choices(&mut self) -> RoomChoices {
        let ships = &self.rules.quick_ships;
        if ships.is_empty() {
            return self.standard_choices();
        }

        let quick = RoomChoices {
            ship: ships[self.rotation % ships.len()].clone(),
            ..RoomChoices::standard(&self.rules)
        };
        self.rotation = self.rotation.wrapping_add(1);
        match self.offer.check(&quick, 0) {
            Ok(checked) => checked,
            Err(why) => {
                self.say(format!("quick ship {} skipped: {why}", quick.ship));
                self.standard_choices()
            }
        }
    }

    /// Makes a peer a connection, or (the server full) tells it so and lets it go: closed at
    /// once when as many are already waiting to be.
    fn accept(&mut self, peer: i32) {
        let most = usize::try_from(self.rules.max_connections).unwrap_or(0);
        if self.connections.len() < most {
            self.connections
                .insert(peer, Connection::new(peer, self.beat));
            return;
        }

        let line = format!(
            "peer {peer} turned away: {} connections already",
            self.connections.len()
        );
        self.say(line);
        if self.full.len() < most {
            let refused = self.codec.encode_refused(Refusal::ServerFull);
            self.send(peer, &refused);
            self.full.insert(peer, self.beat);
        } else {
            held(&self.wire).close(peer);
        }
    }

    /// Starts a waiting quick game whose wait is over, or which is full: when someone in it
    /// plays and the server may build a match this beat (else on a later beat), its wait begun
    /// again when everyone in it watches or no seed is drawn.
    fn start_quick(&mut self, waiting: &mut Room) {
        let players_per_room = usize::try_from(self.rules.players_per_room).unwrap_or(0);
        if waiting.members.len() < players_per_room && self.beat < waiting.starts_at {
            return;
        }

        if waiting.has_players() && !self.may_build(None) {
            return;
        }

        if !waiting.has_players() || !self.begin_match(waiting, None) {
            self.wait_again(waiting);
            self.send_rosters(waiting);
        }
    }

    /// A quick game's wait begun again, quick_wait from this beat; no other room's.
    fn wait_again(&self, room: &mut Room) {
        if room.quick {
            room.starts_at = self
                .beat
                .wrapping_add(ServerRules::beats(self.rules.quick_wait));
        }
    }

    /// Whether a connection holds a seat in its room's match: in it, and not watching.
    fn seated(connection: &Connection, rooms: &IndexMap<String, Room>) -> bool {
        let room = connection.room.as_ref().and_then(|code| rooms.get(code));
        room.and_then(|room| room.member_of(connection.peer))
            .is_some_and(|member| !member.watching && !member.gone)
    }

    /// The bakes of rooms closed mid-bake that have ended let go (waited for, on the beat).
    fn reap(&mut self) {
        let on_beat = self.bake_on_beat;
        let before = self.orphans.len();
        self.orphans.retain_mut(|orphan| {
            if !on_beat && !orphan.is_done() {
                return true;
            }

            orphan.wait();
            false
        });
        self.bakes -= before - self.orphans.len();
    }

    /// Builds a room's match, for a connection, or for the server itself (a quick game's) when
    /// `None`: its players told at once, or once its sinking is baked off the beat, the room
    /// starting meanwhile. False, nothing built, with no seed drawn or no bake begun.
    fn begin_match(&mut self, at: &mut Room, by: Option<i32>) -> bool {
        if at.players() > at.choices.seats {
            let line = format!(
                "room {}: {} players for {} seats",
                at.code,
                at.players(),
                at.choices.seats
            );
            self.say(line);
            return false;
        }

        let match_seed = self.seeds.u32();
        if match_seed < 0 {
            self.say(format!("room {}: no match seed drawn", at.code));
            return false;
        }

        let config = match self.offer.config(&at.choices, match_seed) {
            Ok(config) => config,
            Err(why) => {
                self.say(format!("room {}: no match: {why}", at.code));
                return false;
            }
        };
        if config.choosing().is_none() {
            self.count_build(by);
            at.starts_at = -1;
            self.go(at, &config);
            return true;
        }

        if self.bakes >= usize::try_from(self.rules.max_bakes).unwrap_or(0) {
            self.say(format!("room {}: {} bakes on already", at.code, self.bakes));
            return false;
        }

        match Baking::begin(&at.code, &config, &self.bake) {
            Ok(baking) => at.baking = Some(baking),
            Err(error) => {
                self.say(format!("room {}: no thread to bake on: {error}", at.code));
                return false;
            }
        }

        self.bakes += 1;
        self.count_build(by);
        at.starts_at = -1;
        at.phase = RoomPhase::Starting;
        at.since = self.beat;
        self.say(format!(
            "room {}: baking her sinking · seed {match_seed}",
            at.code
        ));
        true
    }

    /// A starting room's match, its sinking baked: begun, or (everyone in it watching now)
    /// the room waiting again. True when the bake panicked: the room is to be closed.
    fn baked(&mut self, starting: &mut Room) -> bool {
        let on_beat = self.bake_on_beat;
        let Some(baking) = starting
            .baking
            .as_mut()
            .filter(|baking| on_beat || baking.is_done())
        else {
            return false;
        };
        let baked = baking.wait();
        let config = Arc::clone(&baking.config);
        starting.baking = None;
        self.bakes -= 1;
        if !baked {
            return true;
        }

        if starting.has_players() {
            self.go(starting, &config);
            return false;
        }

        starting.reopen(self.beat);
        self.wait_again(starting);
        self.say(format!("room {}: nobody left to play", starting.code));
        self.send_rosters(starting);
        false
    }

    /// Starts a config's match in a room and tells its players: BEGIN, with the room's choices,
    /// the match's hash and her sinking's digest.
    fn go(&mut self, at: &mut Room, config: &Arc<MatchConfig>) {
        let (fast, bonuses) = (at.choices.fast, at.choices.bonuses);
        let profile = self
            .offer
            .profile(&config.bot_tier)
            .expect("the match's bot profile (RoomOffer::check)");
        let bots = BotInputSource::fill(config, &profile, 0);
        // Each player bakes the sinking too, checked against this digest (ADR 0118).
        let digest = at.start(
            config,
            &self.net,
            bots,
            self.beat,
            Some(self.codec.wire.clone()),
        );

        let match_hash = WireCodec::match_hash(config, &self.net);

        let mut players = Vec::new();
        let mut watchers = Vec::new();
        let load_timeout = ServerRules::beats(self.rules.load_timeout);
        for player in &at.members {
            // Its silence counts from here, held to load_timeout until its first input (a
            // watcher's, sending none, for load_timeout): its client bakes her sinking and
            // builds the match, which may outlast silence_timeout.
            let beat = self.beat;
            if let Some(member) = self.connections.get_mut(&player.peer) {
                member.heard = beat;
                member.loading = true;
                member.load_ends = beat.wrapping_add(load_timeout);
            }

            if player.watching {
                watchers.push(player.name.clone());
            } else {
                players.push(format!("{} seat {}", player.name, player.seat));
            }

            let begin = self.codec.encode_begin(
                config.match_seed,
                player.seat,
                &at.choices,
                &match_hash,
                &digest,
            );
            self.send(player.peer, &begin);
        }

        let pace = if fast { "fast" } else { "paced" };
        let bonuses = if bonuses { "on" } else { "off" };
        let bots_on = if (players.len() as i32) < config.seats {
            " · bots on the rest"
        } else {
            ""
        };
        let watching = if watchers.is_empty() {
            String::new()
        } else {
            format!(" · {} watching", watchers.join(", "))
        };
        let ship = Fleet::name_of(&config.ship);
        let scenario = if at.choices.scenario.is_empty() {
            String::new()
        } else {
            format!(" · {}", at.choices.scenario)
        };
        self.say(format!(
            "room {}: match begins · {ship}{scenario} · seed {} · {} seats · {pace} sinking · bonuses {bonuses} · {}{bots_on}{watching}",
            at.code,
            config.match_seed,
            config.seats,
            players.join(", ")
        ));
        self.send_rosters(at);
    }

    /// Whether a match may be built for a connection now: no sooner than start_cooldown after
    /// its last, and no more than starts_per_second on the whole server (the last alone for a
    /// quick game starting itself, the connection `None`).
    fn may_build(&mut self, by: Option<i32>) -> bool {
        let cooldown = ServerRules::beats(self.rules.start_cooldown);
        let beat = self.beat;
        if let Some(connection) = by.and_then(|peer| self.connections.get(&peer)) {
            if connection.started >= 0 && beat.wrapping_sub(connection.started) < cooldown {
                return false;
            }
        }

        self.starts.at(beat) < self.rules.starts_per_second
    }

    /// Counts a match built for a connection against both of `may_build`'s limits: only once
    /// its seed is drawn, as a START refused before that built nothing.
    fn count_build(&mut self, by: Option<i32>) {
        let beat = self.beat;
        self.starts.add(beat);
        if let Some(connection) = by.and_then(|peer| self.connections.get_mut(&peer)) {
            connection.started = beat;
        }
    }

    /// One beat of a room; true when its sinking's bake panicked, and it is to be closed.
    fn step_room(&mut self, stepped: &mut Room) -> bool {
        // A quick game started here plays its first tick on this beat, as a START's does.
        if stepped.quick && stepped.phase == RoomPhase::Waiting {
            self.start_quick(stepped);
        }

        if stepped.phase == RoomPhase::Starting && self.baked(stepped) {
            return true;
        }

        match stepped.phase {
            RoomPhase::Playing => {
                if !self.loaded(stepped) {
                    return false;
                }

                stepped.step(self.beat);
                if stepped.phase == RoomPhase::Finished {
                    let tick = stepped.host.as_ref().expect("a match over").tick();
                    self.say(format!("room {}: match over at tick {tick}", stepped.code));
                    let text = stepped.transcript.as_ref().expect("its transcript").text();
                    for line in ServerRules::strip_edges(&text).split('\n') {
                        self.say(format!("room {} | {line}", stepped.code));
                    }

                    self.report(stepped, "match");
                }
            }
            RoomPhase::Finished => {
                stepped.step(self.beat);
                let linger = ServerRules::beats(self.rules.finished_linger);
                if self.beat.wrapping_sub(stepped.since) >= linger {
                    stepped.reopen(self.beat);
                    self.wait_again(stepped);
                    if stepped.quick {
                        stepped.choices = self.quick_choices();
                    }

                    self.say(format!("room {}: waiting for its host again", stepped.code));
                    self.send_rosters(stepped);
                    self.events
                        .push(ServerEvent::MatchFinished(stepped.code.clone()));
                }
            }
            RoomPhase::Waiting | RoomPhase::Starting => {}
        }

        false
    }

    /// Whether a room's match has loaded, and steps: every player in it still there has sent a
    /// frame, or load_timeout is over since BEGIN. Until then its countdown waits for them.
    fn loaded(&self, playing: &mut Room) -> bool {
        if !playing.loaded {
            let load_timeout = ServerRules::beats(self.rules.load_timeout);
            let waited = self.beat.wrapping_sub(playing.begun) >= load_timeout;
            playing.loaded = waited
                || playing
                    .members
                    .iter()
                    .filter(|member| !member.gone && !member.watching)
                    .all(|member| {
                        self.connections
                            .get(&member.peer)
                            .is_none_or(|connection| !connection.loading)
                    });
        }

        playing.loaded
    }

    fn ping(&mut self, peer: i32) {
        // The stamp travels as a u32: the count wraps with it, or no pong would match.
        self.pings = (self.pings + 1) & 0xFFFF_FFFF;
        let (stamp, beat, now) = (self.pings, self.beat, (self.microseconds)());
        let connection = self.connection(peer);
        connection.ping_stamp = stamp;
        connection.ping_beat = beat;
        connection.ping_usec = now;
        let ping = self.codec.encode_stamp(Kind::Ping, stamp);
        self.send(peer, &ping);
    }

    fn pong(&mut self, peer: i32, stamp: i64) {
        let now = (self.microseconds)();
        let connection = self.connection(peer);
        if stamp != connection.ping_stamp {
            return;
        }

        connection.ping_stamp = -1;
        if connection.rtt_ms.len() >= RoomServer::RTT_SAMPLES {
            connection.rtt_ms.pop_front();
        }

        connection
            .rtt_ms
            .push_back((now - connection.ping_usec) as f64 / 1000.0);
    }

    /// Logs a room's match: its tick time, and each player's round trip and the snapshots sent
    /// them (payload bytes, before what a WebSocket frame adds to each).
    fn report(&mut self, reported: &Room, about: &str) {
        let ticks = reported.step_usec.len();
        if ticks == 0 {
            return;
        }

        let tick_ms: Vec<f64> = reported
            .step_usec
            .iter()
            .map(|usec| *usec as f64 / 1000.0)
            .collect();
        let head = format!("room {} {about}", reported.code);
        self.say(format!(
            "{head}: {ticks} ticks · tick ms {}",
            spread(tick_ms)
        ));
        let seconds = Ticks::to_seconds(ticks as i32);
        for player in &reported.members {
            let (sent, packets) = {
                let wire = held(&reported.wire);
                let sent = wire.sent_bytes.get(&player.peer).copied().unwrap_or(0);
                (
                    sent,
                    wire.sent_packets.get(&player.peer).copied().unwrap_or(0),
                )
            };
            let rtt = match self.connections.get(&player.peer) {
                Some(connection) if !connection.rtt_ms.is_empty() => {
                    spread(connection.rtt_ms.iter().copied())
                }
                _ => "none".to_string(),
            };
            let place = if player.seat < 0 {
                "watching".to_string()
            } else {
                format!("seat {}", player.seat)
            };
            let gone = if player.gone { " (gone, a bot's)" } else { "" };
            let size = SimText::fixed(sent as f64 / f64::from(packets.max(1)), 0);
            let rate = SimText::fixed(sent as f64 / seconds / 1000.0, 2);
            self.say(format!(
                "{head}: {} {place}{gone} · rtt ms {rtt} · {packets} snapshots of {size} B · {rate} kB/s",
                player.name
            ));
        }
    }

    fn enter(&mut self, peer: i32, stage: Stage) {
        let beat = self.beat;
        let connection = self.connection(peer);
        connection.stage = stage;
        connection.since = beat;
        connection.heard = beat;
        connection.loading = false;
        connection.load_ends = -1;
    }

    fn refuse(&mut self, peer: i32, reason: Refusal) {
        let refused = self.codec.encode_refused(reason);
        self.send(peer, &refused);
    }

    fn send_rosters(&mut self, changed: &Room) {
        for player in changed.present() {
            let mut roster = changed.roster_for(player.peer);
            if changed.starts_at >= 0 && changed.phase == RoomPhase::Waiting {
                roster.starts_in = i64::from(changed.starts_at.wrapping_sub(self.beat).max(0));
            }

            let bytes = self.codec.encode_roster(&roster);
            self.send(player.peer, &bytes);
        }
    }
}

/// A room's choices as its log says them: "ship steamer · 8 seats · paced · bonuses on · normal".
fn described(choices: &RoomChoices) -> String {
    let scenario = if choices.scenario.is_empty() {
        String::new()
    } else {
        format!(" · {}", choices.scenario)
    };
    format!(
        "ship {}{scenario} · {} seats · {} · bonuses {} · {} bots · {}",
        choices.ship,
        choices.seats,
        if choices.fast { "fast" } else { "paced" },
        if choices.bonuses { "on" } else { "off" },
        choices.bot_tier,
        choices.time
    )
}

/// "mean m · p50 a · p95 b · max c" of some values.
fn spread(values: impl IntoIterator<Item = f64>) -> String {
    let mut sorted: Vec<f64> = values.into_iter().collect();
    sorted.sort_by(f64::total_cmp);
    let total: f64 = sorted.iter().sum();
    let count = sorted.len();
    let at = |share: f64| sorted[((count as f64 * share) as usize).min(count - 1)];
    format!(
        "mean {} · p50 {} · p95 {} · max {}",
        SimText::fixed(total / count as f64, 2),
        SimText::fixed(at(0.5), 2),
        SimText::fixed(at(0.95), 2),
        SimText::fixed(sorted[count - 1], 2)
    )
}
