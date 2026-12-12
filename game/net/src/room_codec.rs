//! The room protocol (SH12; the Unity port's `RoomCodec`), in packets opened as every other
//! (`WireCodec`): HELLO, CREATE, JOIN, START, WATCH, QUICK, CHOICES and LEAVE from a client;
//! WELCOME, REFUSED, ROSTER and BEGIN from the server; PING and PONG time the round trip.

// BEGIN carries the match's seed, the client's seat (none for a watcher), the room's choices
// (ROSTER shows them too), its match hash and the digest of the sinking's timeline, which the
// client bakes and checks. No TIMELINE goes (ADR 0118): one is read as no message.

// Every packet is read as hostile, the server's too: `decode` answers `None` for anything that
// is not exactly one message of this protocol and match, text travels as printable ASCII only,
// and every seat or place a message names is one it has.

use crate::room_choices::RoomChoices;
use crate::room_roster::{Player, RoomRoster};
use crate::server_rules::ServerRules;
use crate::wire_codec::{Kind, Reader, WireCodec, Writer};

/// Why the server refused a client something. `Version` to `Timeline` end the connection
/// (`ends_connection`); the rest leave the client where it was, but `ServerFull` before WELCOME.
/// `Timeline` is the client's own: the sinking it baked was not what BEGIN's digest said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum Refusal {
    Version = 0,
    Data = 1,
    Malformed = 2,
    Name = 3,
    Timeout = 4,
    Attempts = 5,
    Flood = 6,
    NotReading = 7,
    Timeline = 8,
    /// A server holding all the connections it may.
    ServerFull = 9,
    NoRoom = 10,
    RoomFull = 11,
    Playing = 12,
    NotHost = 13,
    InRoom = 14,
    RoomClosed = 15,
    /// The server makes no more rooms or matches just now; CREATE or START again later.
    Busy = 16,
    /// Everyone in the room watches, and a match needs a player.
    NoPlayers = 17,
    /// The host's choices make no match this server plays (`RoomOffer::check`), or a quick
    /// game's are the server's; START, when the room has more players than its seats.
    Choices = 18,
}

/// One message, decoded: its kind and what that kind carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub kind: Kind,
    /// HELLO's display name; JOIN's code as typed; BEGIN's timeline digest, hex, "" for none.
    pub text: String,
    /// BEGIN's match hash, hex: the first `WireCodec::HASH_BYTES` of its `match_hash`.
    pub hash: String,
    /// REFUSED's reason, BEGIN's seed, PING's and PONG's stamp, and WATCH's word: 1 to watch,
    /// 0 to play.
    pub value: i64,
    /// BEGIN's seat count (its choices'), and the seat it gives the client: -1 for none, a
    /// watcher's.
    pub seats: i32,
    pub seat: i32,
    /// CHOICES' and BEGIN's choices.
    pub choices: Option<RoomChoices>,
    pub roster: Option<RoomRoster>,
}

impl Message {
    pub fn new(message_kind: Kind) -> Message {
        Message {
            kind: message_kind,
            text: String::new(),
            hash: String::new(),
            value: 0,
            seats: 0,
            seat: -1,
            choices: None,
            roster: None,
        }
    }
}

pub struct RoomCodec {
    pub wire: WireCodec,
}

impl RoomCodec {
    pub const CODE_LENGTH: usize = 4;

    /// A room code's letters: I and O left out, so none reads as 1 or 0.
    pub const CODE_LETTERS: &'static str = "ABCDEFGHJKLMNPQRSTUVWXYZ";
    pub const FIRST_PRINTABLE: u8 = 0x20;
    pub const LAST_PRINTABLE: u8 = 0x7E;

    /// A player not in the roster, in a ROSTER's byte for whose it is.
    pub const NOBODY: i32 = 0xFF;
    pub const HOST_FLAG: i32 = 1;
    pub const BOT_FLAG: i32 = 2;
    pub const WATCH_FLAG: i32 = 4;

    /// No seat, in a BEGIN's byte for the client's: it watches.
    pub const NO_SEAT: i32 = 0xFF;

    /// A timeline's digest's bytes (SHA-256): all zero in a BEGIN for a match with none.
    pub const DIGEST_BYTES: usize = 32;

    /// The flags of a choices' byte: fast, bonuses, a crowd.
    pub const FAST_FLAG: i32 = 1;
    pub const BONUSES_FLAG: i32 = 2;
    pub const CROWD_FLAG: i32 = 4;

    /// How many refusals there are.
    pub const REFUSAL_COUNT: i32 = 19;

    /// Each refusal by the name the Godot game logs it by (Refusal.keys()).
    pub const REFUSAL_NAMES: [&'static str; Self::REFUSAL_COUNT as usize] = [
        "VERSION",
        "DATA",
        "MALFORMED",
        "NAME",
        "TIMEOUT",
        "ATTEMPTS",
        "FLOOD",
        "NOT_READING",
        "TIMELINE",
        "SERVER_FULL",
        "NO_ROOM",
        "ROOM_FULL",
        "PLAYING",
        "NOT_HOST",
        "IN_ROOM",
        "ROOM_CLOSED",
        "BUSY",
        "NO_PLAYERS",
        "CHOICES",
    ];

    /// The room protocol of the server whose RoomServer.DataHash() is the hash given: the same
    /// for every match of its data, whatever the seed.
    pub fn new(data_hash: &str) -> RoomCodec {
        RoomCodec {
            wire: WireCodec::new(data_hash),
        }
    }

    /// Whether a refusal for a reason ends the connection: the server closes it, and the client
    /// lets it go.
    pub fn ends_connection(reason: i64) -> bool {
        reason < Refusal::ServerFull as i64
    }

    /// A typed text as a room code, upper case so a code is the same however it is typed; ""
    /// when it cannot be one.
    pub fn normalize_code(typed: &str) -> String {
        // C#'s ToUpperInvariant maps a character to one: a letter whose upper case is more stays.
        let code: String = ServerRules::strip_edges(typed)
            .chars()
            .map(|letter| {
                let mut upper = letter.to_uppercase();
                match (upper.next(), upper.next()) {
                    (Some(one), None) => one,
                    _ => letter,
                }
            })
            .collect();
        let letters = code.chars().count();
        if letters != Self::CODE_LENGTH || !code.chars().all(|c| Self::CODE_LETTERS.contains(c)) {
            return String::new();
        }

        code
    }

    /// A packet of a kind that carries nothing more: WELCOME, CREATE, LEAVE, START or QUICK.
    pub fn encode_bare(&self, kind: Kind) -> Vec<u8> {
        self.wire.header(kind).into_data()
    }

    pub fn encode_hello(&self, display_name: &str) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Hello);
        Self::put_text(&mut output, display_name);
        output.into_data()
    }

    pub fn encode_join(&self, code: &str) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Join);
        Self::put_text(&mut output, code);
        output.into_data()
    }

    /// WATCH: the sender only watches the room's matches when on, else plays.
    pub fn encode_watch(&self, on: bool) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Watch);
        output.put_u8(i32::from(on));
        output.into_data()
    }

    pub fn encode_refused(&self, reason: Refusal) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Refused);
        output.put_u8(reason as i32);
        output.into_data()
    }

    /// PING or PONG, as the kind says, carrying a stamp.
    pub fn encode_stamp(&self, kind: Kind, stamp: i64) -> Vec<u8> {
        let mut output = self.wire.header(kind);
        output.put_u32(stamp & 0xFFFF_FFFF);
        output.into_data()
    }

    /// CHOICES: the host's choices for the room's match.
    pub fn encode_choices(&self, choices: &RoomChoices) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Choices);
        Self::put_choices(&mut output, choices);
        output.into_data()
    }

    /// BEGIN: the match's seed, the client's seat (-1 for a watcher's none), the room's
    /// choices, the match's hash, hex (`WireCodec::match_hash`, its first `HASH_BYTES` sent),
    /// and her sinking's timeline's digest, hex (SinkTimeline::digest), "" for a match with none.
    pub fn encode_begin(
        &self,
        match_seed: i64,
        seat: i32,
        choices: &RoomChoices,
        match_hash: &str,
        timeline_digest: &str,
    ) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Begin);
        output.put_u32(match_seed & 0xFFFF_FFFF);
        output.put_u8(if seat >= 0 { seat } else { Self::NO_SEAT });
        Self::put_choices(&mut output, choices);
        Self::put_hex(&mut output, match_hash, WireCodec::HASH_BYTES);
        Self::put_hex(&mut output, timeline_digest, Self::DIGEST_BYTES);
        output.into_data()
    }

    pub fn encode_roster(&self, roster: &RoomRoster) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Roster);
        Self::put_text(&mut output, &roster.code);
        output.put_u8(i32::from(roster.playing));
        output.put_u8(i32::from(roster.quick));
        output.put_u32(roster.starts_in.max(0));
        output.put_u8(if roster.you >= 0 {
            roster.you
        } else {
            Self::NOBODY
        });
        output.put_u8(roster.players.len() as i32);
        for player in &roster.players {
            Self::put_text(&mut output, &player.name);
            let host = if player.host { Self::HOST_FLAG } else { 0 };
            let bot = if player.bot { Self::BOT_FLAG } else { 0 };
            let watch = if player.watching { Self::WATCH_FLAG } else { 0 };
            output.put_u8(host | bot | watch);
        }

        Self::put_choices(&mut output, &roster.choices);
        output.into_data()
    }

    /// The message bytes hold; `None` when they are not exactly one message of this protocol
    /// and match. INPUT and SNAPSHOT come back by kind alone: `WireCodec` reads what they carry.
    pub fn decode(&self, bytes: &[u8]) -> Option<Message> {
        let kind = Kind::from_i32(self.wire.kind_of(bytes))?;
        let mut message = Message::new(kind);
        let mut reader = self.wire.open(bytes, kind)?;
        match kind {
            Kind::Input | Kind::Snapshot => return Some(message),
            Kind::Hello | Kind::Join => message.text = Self::text(&mut reader),
            Kind::Refused => {
                message.value = i64::from(reader.byte());
                if message.value >= i64::from(Self::REFUSAL_COUNT) {
                    return None;
                }
            }
            Kind::Ping | Kind::Pong => message.value = reader.u32(),
            Kind::Watch => {
                message.value = i64::from(reader.byte());
                if message.value > 1 {
                    return None;
                }
            }
            Kind::Begin => {
                message.value = reader.u32();
                let seat = reader.byte();
                message.seat = if seat == Self::NO_SEAT { -1 } else { seat };
                let choices = Self::read_choices(&mut reader);
                message.seats = choices.seats;
                message.hash = WireCodec::hex_encode(&reader.bytes(WireCodec::HASH_BYTES as i64));
                let digest = reader.bytes(Self::DIGEST_BYTES as i64);
                let zeros = digest.iter().filter(|value| **value == 0).count();
                if zeros < Self::DIGEST_BYTES {
                    message.text = WireCodec::hex_encode(&digest);
                }

                if message.seat >= message.seats || message.seats < 1 || choices.crowd {
                    return None;
                }

                message.choices = Some(choices);
            }
            Kind::Choices => message.choices = Some(Self::read_choices(&mut reader)),
            Kind::Timeline => return None,
            Kind::Roster => message.roster = Some(Self::read_roster(&mut reader)),
            Kind::Welcome | Kind::Create | Kind::Leave | Kind::Start | Kind::Quick => {}
        }

        reader.finished().then_some(message)
    }

    /// A text as UTF-8 behind its length: anything but printable ASCII goes as typed, for the
    /// other end to refuse rather than for this one to mangle.
    fn put_text(output: &mut Writer, text: &str) {
        let bytes = text.as_bytes();
        let length = bytes.len().min(0xFF);
        output.put_u8(length as i32);
        output.put_data(&bytes[..length]);
    }

    /// So many bytes of a hex text, cut or padded with zeros to fit.
    fn put_hex(output: &mut Writer, hex: &str, count: usize) {
        let decoded = WireCodec::hex_decode(hex);
        let mut bytes = vec![0u8; count];
        let length = decoded.len().min(count);
        bytes[..length].copy_from_slice(&decoded[..length]);
        output.put_data(&bytes);
    }

    /// A room's choices: ship, scenario, bot tier and time of day by name, the seats, and a
    /// byte of flags.
    fn put_choices(output: &mut Writer, choices: &RoomChoices) {
        Self::put_text(output, &choices.ship);
        Self::put_text(output, &choices.scenario);
        Self::put_text(output, &choices.bot_tier);
        Self::put_text(output, &choices.time);
        output.put_u8(choices.seats.clamp(0, 0xFF));
        let fast = if choices.fast { Self::FAST_FLAG } else { 0 };
        let bonuses = if choices.bonuses {
            Self::BONUSES_FLAG
        } else {
            0
        };
        let crowd = if choices.crowd { Self::CROWD_FLAG } else { 0 };
        output.put_u8(fast | bonuses | crowd);
    }

    /// A room's choices, each name of `RoomChoices::NAME_LENGTH` at most and no flag but
    /// theirs; anything else breaks the packet.
    fn read_choices(reader: &mut Reader) -> RoomChoices {
        let ship = Self::text(reader);
        let scenario = Self::text(reader);
        let bot_tier = Self::text(reader);
        let time = Self::text(reader);
        let seats = reader.byte();
        let flags = reader.byte();
        let longest = [&ship, &scenario, &bot_tier, &time]
            .iter()
            .map(|name| name.len())
            .max()
            .unwrap_or(0);
        let all = Self::FAST_FLAG | Self::BONUSES_FLAG | Self::CROWD_FLAG;
        if longest > RoomChoices::NAME_LENGTH || flags & !all != 0 {
            reader.ok = false;
        }

        RoomChoices {
            ship,
            scenario,
            bot_tier,
            seats,
            fast: flags & Self::FAST_FLAG != 0,
            bonuses: flags & Self::BONUSES_FLAG != 0,
            crowd: flags & Self::CROWD_FLAG != 0,
            time,
        }
    }

    /// A length-prefixed run of printable ASCII; anything else breaks the packet.
    fn text(reader: &mut Reader) -> String {
        let length = reader.byte();
        let ascii = reader.bytes(i64::from(length));
        let printable = Self::FIRST_PRINTABLE..=Self::LAST_PRINTABLE;
        if !ascii.iter().all(|code| printable.contains(code)) {
            reader.ok = false;
            return String::new();
        }

        ascii.iter().map(|code| char::from(*code)).collect()
    }

    /// A roster, its code one a room may have and its `you` one of its players or nobody;
    /// anything else breaks the packet.
    fn read_roster(reader: &mut Reader) -> RoomRoster {
        let code = Self::text(reader);
        let playing = reader.byte() != 0;
        let mut roster = RoomRoster {
            code,
            playing,
            ..RoomRoster::default()
        };
        let quick = reader.byte();
        roster.quick = quick == 1;
        roster.starts_in = reader.u32();
        if quick > 1 || (roster.starts_in > 0 && !roster.quick) {
            reader.ok = false;
        }

        let you = reader.byte();
        roster.you = if you == Self::NOBODY { -1 } else { you };
        let count = reader.byte();
        for _ in 0..count {
            let player_name = Self::text(reader);
            let flags = reader.byte();
            roster.players.push(Player::new(
                &player_name,
                flags & Self::HOST_FLAG != 0,
                flags & Self::BOT_FLAG != 0,
                flags & Self::WATCH_FLAG != 0,
            ));
        }

        roster.choices = Self::read_choices(reader);
        if Self::normalize_code(&roster.code) != roster.code
            || roster.you >= roster.players.len() as i32
            || roster.choices.crowd
        {
            reader.ok = false;
        }

        roster
    }
}
