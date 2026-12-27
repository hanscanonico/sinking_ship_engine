//! The server (SH12; the Unity port's `RoomServer`); every client is hostile until not (R9).

mod hall;

use hall::described;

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
use sim::ai::bot_profile::BotProfile;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::snapshot_digest::sha256_hex;
use sim::ticks::Ticks;
use std::any::Any;
use std::collections::{BTreeSet, VecDeque};
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// C#'s events, a queue the caller drains in the order they happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerEvent {
    Logged(String),
    /// Let go: its linger over, or everyone gone.
    MatchFinished(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Hello,
    Lobby,
    Room,
    Leaving,
}

#[derive(Clone, Debug)]
pub struct Connection {
    pub peer: i32,
    pub stage: Stage,
    pub name: String,
    /// The room's code, where C# holds the room: a room and the hall are two borrows.
    pub room: Option<String>,
    /// The beat its stage began at.
    pub since: i32,
    /// The beat it last sent an input or a pong at, or its stage began at if later.
    pub heard: i32,
    /// Its client is building the match: held to load_timeout rather than silence_timeout.
    pub loading: bool,
    /// -1 when not loading.
    pub load_ends: i32,
    /// Of room_attempts; one given back each attempt_refill, counted from `attempts_from`.
    pub attempts: i32,
    pub attempts_from: i32,
    /// The beat it last started a match at; -1 when it never has.
    pub started: i32,
    pub packets: PerSecond,
    /// The last PING's stamp, beat and microseconds; -1 when none is out.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerSecond {
    /// The beat the second began at.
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

    pub fn at(&mut self, beat: i32) -> i32 {
        if beat.wrapping_sub(self.from) >= Ticks::RATE {
            self.from = beat;
            self.count = 0;
        }

        self.count
    }

    pub fn add(&mut self, beat: i32) -> i32 {
        self.count = self.at(beat) + 1;
        self.count
    }
}

/// Everything of the server but its rooms, so a room borrowed from the map is a second borrow.
struct Hall {
    wire: Arc<Mutex<dyn Transport + Send>>,
    rules: ServerRules,
    net: NetRules,
    offer: RoomOffer,
    /// How many quick matches have taken their ship from quick_ships.
    rotation: usize,
    codec: RoomCodec,
    /// Apart from `codes`, so no seed a player is shown says anything of a code.
    seeds: Box<dyn Draws + Send>,
    codes: Box<dyn Draws + Send>,
    microseconds: Microseconds,
    beat: i32,
    /// Counted as a u32.
    pings: i64,
    /// The matches built in the current second.
    starts: PerSecond,
    /// By peer id.
    connections: IndexMap<i32, Connection>,
    /// Peer id → the beat it was turned away, the server full; closed refusal_linger later.
    full: IndexMap<i32, i32>,
    events: Vec<ServerEvent>,
    bake_on_beat: bool,
    bake: Bake,
    bakes: usize,
    /// The bakes of rooms closed mid-bake.
    orphans: Vec<Baking>,
    /// Rooms of a heavy ship baking or playing, as counted by the START now asked.
    heavy_rooms: usize,
}

pub struct RoomServer {
    hall: Hall,
    /// By code.
    rooms: IndexMap<String, Room>,
}

/// Tuned without a release: no match reads it but through BEGIN, so the HELLO hash leaves it out.
const SERVER_OWN: &str = "net/server.json";

impl RoomServer {
    pub const RTT_SAMPLES: usize = 512;

    /// A free code comes at the first draw but for a sliver of the time, unless `Draws` is broken.
    pub const CODE_DRAWS: i32 = 16;

    /// The caller keeps its own clone of `wire` to poll a socket; no `microseconds`, all zero.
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
                heavy_rooms: 0,
            },
            rooms: IndexMap::new(),
        })
    }

    /// What a client's data must match at its HELLO.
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

        // The rules as read, which a tool or a test may change, whatever the files say.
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

    /// Carriage returns dropped, so a checkout's line endings never part a client; once a process.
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

    /// A test brings the count to its wrap, as Godot's test sets the field.
    pub fn set_pings(&mut self, stamp: i64) {
        self.hall.pings = stamp;
    }

    pub fn take_events(&mut self) -> Vec<ServerEvent> {
        std::mem::take(&mut self.hall.events)
    }

    /// A room whose step panics is closed (ROOM_CLOSED); the others play on.
    pub fn step(&mut self) {
        self.hall.beat = self.hall.beat.wrapping_add(1);
        self.take_in();
        self.hall.reap();
        let codes: Vec<String> = self.rooms.keys().cloned().collect();
        for code in codes {
            let Self { hall, rooms } = self;
            // Unwind safe: a room that panics is dropped; the hall's counters stay whole.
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

    /// BEGIN on the beat of START as in C#: a test's beats go the same whatever its threads' pace.
    pub fn bake_on_the_beat(&mut self, on: bool) {
        self.hall.bake_on_beat = on;
    }

    /// A test's, to hold a bake until it lets it go, or to make one panic.
    pub fn bake_by(&mut self, bake: Bake) {
        self.hall.bake = bake;
    }

    /// The starting rooms' and those of rooms closed mid-bake.
    pub fn bake_count(&self) -> usize {
        self.hall.bakes
    }

    /// Between beats as well as on them: a pong is timed as it comes.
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
        let done = match message.kind {
            Kind::Input => {
                // Read as the connection's seat's, never the packet's (R9).
                connection.heard = beat;
                connection.loading = false;
                let at = connection
                    .room
                    .as_ref()
                    .and_then(|code| self.rooms.get(code));
                if let Some(at) = at.filter(|at| at.phase == RoomPhase::Playing) {
                    held(&at.wire).deliver(packet);
                }
                Ok(())
            }
            Kind::Pong => {
                connection.heard = beat;
                self.hall.pong(peer, message.value);
                Ok(())
            }
            Kind::Create => self.create(peer),
            Kind::Quick => self.quick_game(peer),
            Kind::Join => self.join(peer, &message.text),
            Kind::Start => self.start_match(peer),
            Kind::Choices => {
                let asked = message.choices.unwrap_or_default();
                self.choose(peer, &asked)
            }
            Kind::Watch => self.watch(peer, message.value == 1),
            Kind::Leave => {
                self.leave(peer);
                Ok(())
            }
            _ => {
                self.turn_away(peer, Refusal::Malformed);
                Ok(())
            }
        };
        if let Err(why) = done {
            self.hall.refuse(peer, why);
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

    fn create(&mut self, peer: i32) -> Result<(), Refusal> {
        if !self.attempt(peer)? {
            return Ok(());
        }

        let code = self.new_room(peer)?;
        let choices = self.hall.standard_choices();
        self.rooms[&code].choices = choices;
        self.seat(peer, &code);
        Ok(())
    }

    /// The oldest waiting quick game with room for it, or a new one.
    fn quick_game(&mut self, peer: i32) -> Result<(), Refusal> {
        if !self.attempt(peer)? {
            return Ok(());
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
            return Ok(());
        }

        let code = self.new_room(peer)?;
        let choices = self.hall.quick_choices();
        let ship = choices.ship.clone();
        let created = &mut self.rooms[&code];
        created.quick = true;
        created.choices = choices;
        self.hall.wait_again(created);
        self.hall
            .say(format!("room {code} is a quick game on the {ship}"));
        self.seat(peer, &code);
        Ok(())
    }

    /// Refused when the rooms are capped or no free code is drawn.
    fn new_room(&mut self, peer: i32) -> Result<String, Refusal> {
        if self.rooms.len() >= usize::try_from(self.hall.rules.max_rooms).unwrap_or(0) {
            return Err(Refusal::ServerFull);
        }

        let code = self.new_code();
        if code.is_empty() {
            let line = format!(
                "no free room code drawn for {}",
                self.hall.connection(peer).who()
            );
            self.hall.say(line);
            return Err(Refusal::Busy);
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
        Ok(code)
    }

    fn join(&mut self, peer: i32, typed: &str) -> Result<(), Refusal> {
        if !self.attempt(peer)? {
            return Ok(());
        }

        let code = RoomCodec::normalize_code(typed);
        let players_per_room = self.hall.rules.players_per_room as usize;
        let joined = self.rooms.get(&code).ok_or(Refusal::NoRoom)?;
        if joined.phase != RoomPhase::Waiting {
            return Err(Refusal::Playing);
        }

        if joined.members.len() >= players_per_room || joined.players() >= joined.choices.seats {
            return Err(Refusal::RoomFull);
        }

        self.seat(peer, &code);
        Ok(())
    }

    /// A CREATE or JOIN; false, and the connection turned away, when it is one too many.
    fn attempt(&mut self, peer: i32) -> Result<bool, Refusal> {
        if self.hall.connection(peer).room.is_some() {
            return Err(Refusal::InRoom);
        }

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
            return Ok(false);
        }

        Ok(true)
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

    fn start_match(&mut self, peer: i32) -> Result<(), Refusal> {
        let Self { hall, rooms } = self;
        hall.heavy_rooms = rooms
            .values()
            .filter(|room| room.heavy && room.phase != RoomPhase::Waiting)
            .count();
        let at = hall.room_in(rooms, peer)?.hosted_by(peer)?.waiting()?;
        if !at.has_players() {
            return Err(Refusal::NoPlayers);
        }

        if at.players() > at.choices.seats {
            return Err(Refusal::Choices);
        }

        if !hall.may_build(Some(peer)) || !hall.begin_match(at, Some(peer)) {
            return Err(Refusal::Busy);
        }

        Ok(())
    }

    /// Checked by `RoomOffer`; refused, the room's are left as they were.
    fn choose(&mut self, peer: i32, asked: &RoomChoices) -> Result<(), Refusal> {
        let Self { hall, rooms } = self;
        let at = hall.room_in(rooms, peer)?.hosted_by(peer)?.waiting()?;
        let checked = if at.quick {
            Err("a quick game plays the server's ships".to_string())
        } else {
            hall.offer.check(asked, at.players())
        };
        let chosen = match checked {
            Ok(chosen) => chosen,
            Err(why) => {
                hall.say(format!("room {}: choices refused: {why}", at.code));
                return Err(Refusal::Choices);
            }
        };
        if chosen == at.choices {
            return Ok(());
        }

        at.choices = chosen;
        at.since = hall.beat;
        let line = format!("room {}: {}", at.code, described(&at.choices));
        hall.say(line);
        hall.send_rosters(at);
        Ok(())
    }

    /// Its own say, while the room waits.
    fn watch(&mut self, peer: i32, on: bool) -> Result<(), Refusal> {
        let Self { hall, rooms } = self;
        let at = hall.room_in(rooms, peer)?.waiting()?;
        let watching = at
            .member_of(peer)
            .expect("a connection's room has it")
            .watching;
        if watching == on {
            return Ok(());
        }

        if !on && at.players() >= at.choices.seats {
            return Err(Refusal::RoomFull);
        }

        let member = at.member_of_mut(peer).expect("a connection's room has it");

        member.watching = on;
        at.since = hall.beat;
        let does = if on { "watches" } else { "plays" };
        let line = format!("room {}: {} {does}", at.code, hall.connection(peer).who());
        hall.say(line);
        hall.send_rosters(at);
        Ok(())
    }

    fn leave(&mut self, peer: i32) {
        if self.hall.connection(peer).room.is_none() {
            return;
        }

        self.leave_room(peer);
        self.hall.enter(peer, Stage::Lobby);
    }

    /// The room's other players are told, or the room closed when nobody is left in it.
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

    fn keep_time(&mut self) {
        let beat = self.hall.beat;
        let linger = ServerRules::beats(self.hall.rules.refusal_linger);
        let full: Vec<(i32, i32)> = self.hall.full.iter().map(|(p, at)| (*p, *at)).collect();
        for (peer, at) in full {
            if beat.wrapping_sub(at) >= linger {
                self.hall.full.shift_remove(&peer);
                held(&self.hall.wire).close(peer);
            }
        }

        let peers: Vec<i32> = self.hall.connections.keys().copied().collect();
        for peer in peers {
            self.keep_peer(peer);
        }
        self.close_idle_rooms();

        if beat % ServerRules::beats(self.hall.rules.log_interval) == 0 {
            for running in self.rooms.values() {
                if running.phase == RoomPhase::Playing {
                    self.hall.report(running, "so far");
                }
            }
        }
    }

    fn keep_peer(&mut self, peer: i32) {
        let beat = self.hall.beat;
        let linger = ServerRules::beats(self.hall.rules.refusal_linger);
        let silence = ServerRules::beats(self.hall.rules.silence_timeout);
        let loading = ServerRules::beats(self.hall.rules.load_timeout);
        let ping_beats = ServerRules::beats(self.hall.rules.ping_interval);
        let Some(connection) = self.hall.connections.get_mut(&peer) else {
            return;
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
            // It held the match that long: let go, so it cannot hold the next one too.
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
            // One out twice the interval was lost, or its pong was: a new one replaces it.
            _ if beat % ping_beats == 0 && ping_due => self.hall.ping(peer),
            _ => {}
        }
    }

    fn close_idle_rooms(&mut self) {
        let beat = self.hall.beat;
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
    }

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

    /// "" when the `Draws` cannot draw, or `CODE_DRAWS` codes were all taken.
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

    /// Closed refusal_linger later: a socket closed at once can lose what was sent last.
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
