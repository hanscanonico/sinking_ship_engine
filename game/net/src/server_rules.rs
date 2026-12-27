//! Unity's `ServerRules` (SH12, R9): every client may be hostile. Seconds, counted in beats.

use crate::room_choices::{is_name, RoomChoices, TIMES};
use crate::wire_codec::WireCodec;
use shoal_net::Limits;
use sim::data::{DataError, DataFiles, DataReader, JsonValue};
use sim::ticks::Ticks;

#[derive(Clone, Debug, PartialEq)]
pub struct ServerRules {
    pub port: i32,
    /// The loopback address keeps a dev server off the network.
    pub bind_address: String,
    /// What the Online screen offers when the player has saved none; "" for this machine's.
    pub default_server_url: String,
    /// The socket is read once a frame; the match steps at 30 Hz among them.
    pub headless_fps: i32,
    pub max_connections: i32,
    pub max_rooms: i32,
    /// Players and watchers alike, at most the match's seats.
    pub players_per_room: i32,
    pub name_length: i32,
    /// CREATEs and JOINs in one burst: what bounds the room codes a connection may guess.
    pub room_attempts: i32,
    pub attempt_refill: f64,
    /// Server wide: building a match stalls every room. Past it, or the cooldown, BUSY.
    pub starts_per_second: i32,
    pub start_cooldown: f64,
    /// Rooms closed mid-bake included; past it, BUSY (ours, ADR 0118).
    pub max_bakes: i32,
    /// A larger packet ends the connection.
    pub packet_bytes: i32,
    pub packets_per_second: i32,
    /// Past it, the client has stopped reading and is dropped.
    pub outbound_backlog: i32,
    pub handshake_timeout: f64,
    pub hello_timeout: f64,
    /// In no room.
    pub lobby_timeout: f64,
    pub idle_room_timeout: f64,
    /// No input nor pong for so long: gone, its seat a bot's. At least two pings and a second.
    pub silence_timeout: f64,
    /// BEGIN to first input, its client baking her sinking; at least `silence_timeout`.
    pub load_timeout: f64,
    /// From its first player aboard (QUICK); then bots take the empty seats.
    pub quick_wait: f64,
    pub finished_linger: f64,
    /// Time a refused client has to read why.
    pub refusal_linger: f64,
    pub ping_interval: f64,
    pub log_interval: f64,
    /// The match data's fast_clock, until a private room's host chooses (CHOICES).
    pub fast: bool,
    /// Bonuses (#307) as the match data brings them, until a private room's host chooses.
    pub bonuses: bool,
    /// Round robin server wide, so no seed's draw is spent on it; empty for the rules' own.
    pub quick_ships: Vec<String>,
    /// A `room_choices::TIMES` code, until a private room's host chooses.
    pub time_of_day: String,
    /// Ships whose rooms cost the server many times another's (the titanic: ~6 ms a tick, 120 MB).
    pub heavy_ships: Vec<String>,
    /// Matches of `heavy_ships` playing at once; past it a START is BUSY.
    pub max_heavy_rooms: i32,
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
            heavy_ships: Vec::new(),
            max_heavy_rooms: 0,
        }
    }
}

impl ServerRules {
    pub const RULES_PATH: &'static str = "net/server.json";

    /// The extra ones are told SERVER_FULL before they close (ours, ADR 0118).
    const SOCKETS_PER_CONNECTION: usize = 2;

    /// When the data has none (the reference's server bakes on the beat).
    const DEFAULT_MAX_BAKES: i32 = 2;

    /// Besides letters and digits.
    pub const NAME_PUNCTUATION: &'static str = " -_.'";

    pub fn read(value: &JsonValue, where_: &str) -> Result<ServerRules, DataError> {
        let mut reader = DataReader::new(value, "ServerRules", where_)?;
        let made = ServerRules {
            port: reader.read_int("port")?,
            bind_address: reader.read_string("bind_address")?,
            default_server_url: reader.read_string("default_server_url")?,
            headless_fps: reader.read_int("headless_fps")?,
            max_connections: reader.read_int("max_connections")?,
            max_rooms: reader.read_int("max_rooms")?,
            players_per_room: reader.read_int("players_per_room")?,
            name_length: reader.read_int("name_length")?,
            room_attempts: reader.read_int("room_attempts")?,
            attempt_refill: reader.read_double("attempt_refill")?,
            starts_per_second: reader.read_int("starts_per_second")?,
            start_cooldown: reader.read_double("start_cooldown")?,
            max_bakes: if value.field("max_bakes").is_some() {
                reader.read_int("max_bakes")?
            } else {
                ServerRules::DEFAULT_MAX_BAKES
            },
            packet_bytes: reader.read_int("packet_bytes")?,
            packets_per_second: reader.read_int("packets_per_second")?,
            outbound_backlog: reader.read_int("outbound_backlog")?,
            handshake_timeout: reader.read_double("handshake_timeout")?,
            hello_timeout: reader.read_double("hello_timeout")?,
            lobby_timeout: reader.read_double("lobby_timeout")?,
            idle_room_timeout: reader.read_double("idle_room_timeout")?,
            silence_timeout: reader.read_double("silence_timeout")?,
            load_timeout: reader.read_double("load_timeout")?,
            quick_wait: reader.read_double("quick_wait")?,
            finished_linger: reader.read_double("finished_linger")?,
            refusal_linger: reader.read_double("refusal_linger")?,
            ping_interval: reader.read_double("ping_interval")?,
            log_interval: reader.read_double("log_interval")?,
            fast: reader.read_bool("fast")?,
            bonuses: reader.read_bool("bonuses")?,
            // Ours (ADR 0118): the reference has neither, its quick games on its one ship.
            quick_ships: if value.field("quick_ships").is_some() {
                reader.read_strings("quick_ships")?
            } else {
                Vec::new()
            },
            time_of_day: if value.field("time_of_day").is_some() {
                reader.read_string("time_of_day")?
            } else {
                TIMES[0].to_string()
            },
            heavy_ships: if value.field("heavy_ships").is_some() {
                reader.read_strings("heavy_ships")?
            } else {
                Vec::new()
            },
            max_heavy_rooms: if value.field("max_heavy_rooms").is_some() {
                reader.read_int("max_heavy_rooms")?
            } else {
                0
            },
        };

        // The reference's rules of a timeline sent a page at a time: none is (ADR 0118).
        for unsent in ["timeline_lead", "timeline_bytes_per_beat"] {
            if value.field(unsent).is_some() {
                reader.skip(unsent)?;
            }
        }

        reader.end()?;
        Ok(made)
    }

    pub fn load_default(data_root: &str) -> Result<ServerRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        Self::read(&value, Self::RULES_PATH)
    }

    pub fn copy(&self) -> ServerRules {
        self.clone()
    }

    /// A room's until its host chooses, and a quick game's but for its ship.
    pub fn standard_choices(&self) -> RoomChoices {
        RoomChoices {
            fast: self.fast,
            bonuses: self.bonuses,
            time: self.time_of_day.clone(),
            ..RoomChoices::default()
        }
    }

    /// "" when empty, too long, or holding anything but ASCII alphanumerics and NAME_PUNCTUATION.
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

    /// Godot's strip_edges.
    pub fn strip_edges(text: &str) -> String {
        text.trim_matches(|letter: char| letter <= ' ').to_string()
    }

    /// As the C# `WebSocketTransport.Listen` sizes them.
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

        // A waiting player is heard only through its pongs, a ping_interval and a round trip apart.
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

        if !self.heavy_ships.iter().all(|ship| is_name(ship)) {
            found.push("server: heavy_ships must name ships, each a plain name".to_string());
        }

        if !self.heavy_ships.is_empty() && self.max_heavy_rooms < 1 {
            found.push("server: max_heavy_rooms must be at least 1".to_string());
        }

        // A quick game starts with no START to refuse.
        if self
            .quick_ships
            .iter()
            .any(|ship| self.heavy_ships.contains(ship))
        {
            found.push("server: no quick_ships may be heavy_ships".to_string());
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
