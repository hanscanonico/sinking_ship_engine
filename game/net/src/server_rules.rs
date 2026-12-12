//! What a server lets its clients do (SH12, R9; the Unity port's `ServerRules`), every one of
//! whom may be hostile: connections, rooms, packets' size and pace, silences, backlogs. Times are
//! authored in seconds and counted in the server's beats, a tick each; `data/net/server.json`.

use crate::net_loaders::NetLoaders;
use crate::room_choices::{is_name, TIMES};
use crate::wire_codec::WireCodec;
use shoal_net::Limits;
use sim::data::{DataError, DataFiles};
use sim::ticks::Ticks;

#[derive(Clone, Debug, PartialEq)]
pub struct ServerRules {
    /// The port a server listens on and the address it binds, unless told otherwise; the
    /// loopback address keeps a dev server off the network.
    pub port: i32,
    pub bind_address: String,
    /// The server a native build's Online screen offers when the player has saved none, or ""
    /// for this machine's own on `port`.
    pub default_server_url: String,
    /// Frames a second a headless server or client runs at: its socket is looked at once a
    /// frame, and the match stepped at 30 Hz among them.
    pub headless_fps: i32,
    pub max_connections: i32,
    pub max_rooms: i32,
    /// Members a room holds — players and watchers alike — at most the match's seats: bots take
    /// the seats nobody plays.
    pub players_per_room: i32,
    pub name_length: i32,
    /// CREATEs and JOINs one connection may send at once before it is turned away, and how long
    /// it waits for one more: what bounds the codes it may guess.
    pub room_attempts: i32,
    pub attempt_refill: f64,
    /// STARTs the whole server takes in any one second of beats, and how long one connection
    /// waits between two (building a match stalls every room); past either, START is told BUSY.
    pub starts_per_second: i32,
    pub start_cooldown: f64,
    /// Sinkings the server bakes at once, each on a thread of its own, those of rooms closed
    /// mid-bake included: past it, START is told BUSY (ours, ADR 0118; 2 when the data has none).
    pub max_bakes: i32,
    /// The largest packet a client may send; a larger one ends its connection.
    pub packet_bytes: i32,
    /// Packets a client may send in any one second of beats.
    pub packets_per_second: i32,
    /// Bytes the server holds for one client that has not yet left: past it, the client has
    /// stopped reading and is dropped.
    pub outbound_backlog: i32,
    /// How long a socket may take over its WebSocket handshake, then over its HELLO.
    pub handshake_timeout: f64,
    pub hello_timeout: f64,
    /// How long a client may stay in no room, and a room wait for its match.
    pub lobby_timeout: f64,
    pub idle_room_timeout: f64,
    /// How long a player in a room may send neither an input nor a pong before it is gone and
    /// its seat a bot's (`load_timeout` while its match loads). At least two pings and a second.
    pub silence_timeout: f64,
    /// How long a player may say nothing from BEGIN to its first input, its client baking her
    /// sinking and building the scene; the match waits for it so long. At least `silence_timeout`.
    pub load_timeout: f64,
    /// How long a quick game waits for more players once its first is aboard (QUICK), then
    /// starts with bots on the seats nobody holds (at once when it fills); again after each match.
    pub quick_wait: f64,
    /// How long a finished match keeps sending its last snapshot before its room waits again.
    pub finished_linger: f64,
    /// How long a refused client has to read why before its connection is closed.
    pub refusal_linger: f64,
    pub ping_interval: f64,
    /// How often the server logs each room's tick time, round trips and bandwidth.
    pub log_interval: f64,
    /// Whether its rooms' matches sink on the match data's fast_clock rather than her paced
    /// clock: the server's to say for a quick game and a private room until its host chooses
    /// (CHOICES), BEGIN telling each player (`RoomChoices`).
    pub fast: bool,
    /// Whether bonuses come aboard its rooms' matches (#307) as the match data's bonus rules
    /// bring them, or none at all: the server's to say, as the pace is. A private room's host
    /// may choose otherwise (CHOICES); a quick game plays as the server says.
    pub bonuses: bool,
    /// The ships its quick games play, in turn: each quick match the next of the list, server
    /// wide (round robin, so no seed's draw is spent on it); empty for the match rules' own.
    pub quick_ships: Vec<String>,
    /// The time of day its rooms' matches are drawn in, by its code (`room_choices::TIMES`):
    /// a quick game's, and a private room's until its host chooses.
    pub time_of_day: String,
}

impl Default for ServerRules {
    fn default() -> Self {
        ServerRules {
            port: 0,
            bind_address: String::new(),
            default_server_url: String::new(),
            headless_fps: 0,
            max_connections: 0,
            max_rooms: 0,
            players_per_room: 0,
            name_length: 0,
            room_attempts: 0,
            attempt_refill: 0.0,
            starts_per_second: 0,
            start_cooldown: 0.0,
            max_bakes: ServerRules::DEFAULT_MAX_BAKES,
            packet_bytes: 0,
            packets_per_second: 0,
            outbound_backlog: 0,
            handshake_timeout: 0.0,
            hello_timeout: 0.0,
            lobby_timeout: 0.0,
            idle_room_timeout: 0.0,
            silence_timeout: 0.0,
            load_timeout: 0.0,
            quick_wait: 15.0,
            finished_linger: 0.0,
            refusal_linger: 0.0,
            ping_interval: 0.0,
            log_interval: 0.0,
            fast: false,
            bonuses: true,
            quick_ships: Vec::new(),
            time_of_day: TIMES[0].to_string(),
        }
    }
}

impl ServerRules {
    pub const RULES_PATH: &'static str = "net/server.json";

    /// Sockets a server holds open for each of its max_connections (ours, ADR 0118): as many
    /// again as `RoomServer` tells SERVER_FULL before it lets them go, past which it closes them.
    pub const SOCKETS_PER_CONNECTION: usize = 2;

    /// The bakes at once of rules that do not say (the reference's: its server bakes on the beat).
    pub const DEFAULT_MAX_BAKES: i32 = 2;

    /// The characters a display name may hold besides letters and digits.
    pub const NAME_PUNCTUATION: &'static str = " -_.'";

    /// The server rules of the data folder at a path.
    pub fn load_default(data_root: &str) -> Result<ServerRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        NetLoaders::read_server_rules(&value, Self::RULES_PATH)
    }

    /// A copy of the rules, for a test to change without changing the loaded ones.
    pub fn copy(&self) -> ServerRules {
        self.clone()
    }

    /// A typed name as a display name, trimmed as Godot's strip_edges trims; "" when it cannot
    /// be one: empty, longer than `name_length`, or holding anything but ASCII letters, digits
    /// and `NAME_PUNCTUATION`.
    pub fn clean_name(&self, typed: &str) -> String {
        let cleaned = Self::strip_edges(typed);
        // C# counts a text's UTF-16 units; a name of anything but ASCII is refused below anyway.
        let length = cleaned.encode_utf16().count();
        if length == 0 || length > usize::try_from(self.name_length).unwrap_or(0) {
            return String::new();
        }

        let allowed = cleaned.chars().all(|letter| {
            letter.is_ascii_alphanumeric() || Self::NAME_PUNCTUATION.contains(letter)
        });
        if !allowed {
            return String::new();
        }

        cleaned
    }

    /// A text with every character up to the space taken off both ends, as Godot's strip_edges
    /// takes them.
    pub fn strip_edges(text: &str) -> String {
        text.trim_matches(|letter: char| letter <= ' ').to_string()
    }

    /// A server socket's buffers as its rules size them (the C# `WebSocketTransport.Listen`):
    /// a second's packets unread at most, a way out of twice outbound_backlog, so a client that
    /// stopped reading is dropped before it fills, and as many packets as hold the smallest.
    pub fn limits(&self) -> Limits {
        let count = |value: i32| usize::try_from(value).unwrap_or(0);
        Limits::server(
            count(self.packet_bytes),
            count(self.packets_per_second),
            count(self.outbound_backlog),
            std::time::Duration::from_secs_f64(self.handshake_timeout.max(0.0)),
            2 + WireCodec::HASH_BYTES,
            Self::SOCKETS_PER_CONNECTION * count(self.max_connections),
        )
    }

    /// Seconds in server beats.
    pub fn beats(seconds: f64) -> i32 {
        Ticks::from_seconds(seconds)
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.port < 1 || self.port > 0xFFFF {
            found.push("server: port must be within 1…65535".to_string());
        }

        let counts = [
            ("headless_fps", self.headless_fps),
            ("max_connections", self.max_connections),
            ("max_rooms", self.max_rooms),
            ("players_per_room", self.players_per_room),
            ("name_length", self.name_length),
            ("room_attempts", self.room_attempts),
            ("starts_per_second", self.starts_per_second),
            ("max_bakes", self.max_bakes),
            ("packet_bytes", self.packet_bytes),
            ("packets_per_second", self.packets_per_second),
            ("outbound_backlog", self.outbound_backlog),
        ];
        for (key, value) in counts {
            if value < 1 {
                found.push(format!("server: {key} must be at least 1"));
            }
        }

        let times = [
            ("handshake_timeout", self.handshake_timeout),
            ("hello_timeout", self.hello_timeout),
            ("lobby_timeout", self.lobby_timeout),
            ("idle_room_timeout", self.idle_room_timeout),
            ("silence_timeout", self.silence_timeout),
            ("load_timeout", self.load_timeout),
            ("attempt_refill", self.attempt_refill),
            ("start_cooldown", self.start_cooldown),
            ("finished_linger", self.finished_linger),
            ("quick_wait", self.quick_wait),
            ("refusal_linger", self.refusal_linger),
            ("ping_interval", self.ping_interval),
            ("log_interval", self.log_interval),
        ];
        for (key, value) in times {
            if Self::beats(value) < 1 {
                found.push(format!("server: {key} must be at least a tick"));
            }
        }

        // A player in a waiting room is heard from only through the pongs it answers, at most
        // a ping_interval apart plus the round trip.
        if self.silence_timeout < 2.0 * self.ping_interval + 1.0 {
            found.push(
                "server: silence_timeout must be at least 2 × ping_interval + 1 s".to_string(),
            );
        }

        if self.load_timeout < self.silence_timeout {
            found.push("server: load_timeout must be at least silence_timeout".to_string());
        }

        // A name travels behind one length byte, and a roster lists its players in one.
        if self.name_length > 0xFF {
            found.push("server: name_length must be at most 255".to_string());
        }

        if self.players_per_room > 0xFE {
            found.push("server: players_per_room must be at most 254".to_string());
        }

        if !self.quick_ships.iter().all(|ship| is_name(ship)) {
            found.push("server: quick_ships must name ships, each a plain name".to_string());
        }

        if !TIMES.contains(&self.time_of_day.as_str()) {
            found.push(format!(
                "server: time_of_day must be one of {}",
                TIMES.join(", ")
            ));
        }

        found
    }
}
