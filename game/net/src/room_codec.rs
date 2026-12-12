//! The room protocol (SH12; the Unity port's `RoomCodec`), in packets opened as every other
//! (`WireCodec`): HELLO, CREATE, JOIN, START, WATCH, QUICK and LEAVE from a client; WELCOME,
//! REFUSED, ROSTER, BEGIN and TIMELINE from the server; PING and PONG time the round trip.

// BEGIN carries the match's seed, its seat count, the client's seat (none for a watcher), its
// pace and bonuses (the server's to say: ServerRules) and the digest of the sinking's timeline,
// which follows a TIMELINE packet a section, its header first (SinkTimeline, D11).

// Every packet is read as hostile, the server's too: `decode` answers `None` for anything that
// is not exactly one message of this protocol and match, text travels as printable ASCII only,
// and every seat or place a message names is one it has.

use crate::room_roster::{Player, RoomRoster};
use crate::server_rules::ServerRules;
use crate::wire_codec::{Kind, Reader, WireCodec, Writer};

/// Why the server refused a client something. `Version` to `Timeline` end the connection
/// (`ends_connection`); the rest leave the client where it was, but `ServerFull` before WELCOME.
/// `Timeline` is the client's own: the server's timeline was not what its digest said.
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
}

/// One message, decoded: its kind and what that kind carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub kind: Kind,
    /// HELLO's display name; JOIN's code as typed; BEGIN's timeline digest, hex, "" for none.
    pub text: String,
    /// REFUSED's reason, BEGIN's seed, PING's and PONG's stamp, TIMELINE's section, and WATCH's
    /// word: 1 to watch, 0 to play.
    pub value: i64,
    /// TIMELINE's section's bytes.
    pub bytes: Vec<u8>,
    /// BEGIN's seat count, and the seat it gives the client: -1 for none, a watcher's.
    pub seats: i32,
    pub seat: i32,
    /// BEGIN's pace: whether her sinking plays on the match data's fast_clock.
    pub fast: bool,
    /// BEGIN's bonuses: whether they come aboard as the match data's bonus rules bring them.
    pub bonuses: bool,
    pub roster: Option<RoomRoster>,
}

impl Message {
    pub fn new(message_kind: Kind) -> Message {
        Message {
            kind: message_kind,
            text: String::new(),
            value: 0,
            bytes: Vec::new(),
            seats: 0,
            seat: -1,
            fast: false,
            bonuses: true,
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

    /// How many refusals there are.
    pub const REFUSAL_COUNT: i32 = 18;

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

    /// BEGIN: the client's seat, -1 for a watcher's none; whether her sinking plays on the fast
    /// clock, whether bonuses come aboard, and the sinking's timeline's digest, hex
    /// (SinkTimeline::digest), "" for a match with none. C#'s defaults: false, true, "".
    pub fn encode_begin(
        &self,
        match_seed: i64,
        seats: i32,
        seat: i32,
        fast: bool,
        bonuses: bool,
        timeline_digest: &str,
    ) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Begin);
        output.put_u32(match_seed & 0xFFFF_FFFF);
        output.put_u8(seats);
        output.put_u8(if seat >= 0 { seat } else { Self::NO_SEAT });
        output.put_u8(i32::from(fast));
        output.put_u8(i32::from(bonuses));
        let decoded = WireCodec::hex_decode(timeline_digest);
        let mut digest = [0u8; Self::DIGEST_BYTES];
        let length = decoded.len().min(Self::DIGEST_BYTES);
        digest[..length].copy_from_slice(&decoded[..length]);
        output.put_data(&digest);
        output.into_data()
    }

    /// A section of the sinking's timeline (0 its header) and its bytes.
    pub fn encode_timeline(&self, section: i32, bytes: &[u8]) -> Vec<u8> {
        let mut output = self.wire.header(Kind::Timeline);
        output.put_u32(i64::from(section));
        output.put_u32(bytes.len() as i64);
        output.put_data(bytes);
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
                message.seats = reader.byte();
                let seat = reader.byte();
                message.seat = if seat == Self::NO_SEAT { -1 } else { seat };
                let pace = reader.byte();
                message.fast = pace == 1;
                let bonuses = reader.byte();
                message.bonuses = bonuses == 1;
                let digest = reader.bytes(Self::DIGEST_BYTES as i64);
                let zeros = digest.iter().filter(|value| **value == 0).count();
                if zeros < Self::DIGEST_BYTES {
                    message.text = WireCodec::hex_encode(&digest);
                }

                if message.seat >= message.seats || pace > 1 || bonuses > 1 {
                    return None;
                }
            }
            Kind::Timeline => {
                message.value = reader.u32();
                let count = reader.u32();
                message.bytes = reader.bytes(count);
            }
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

        if Self::normalize_code(&roster.code) != roster.code
            || roster.you >= roster.players.len() as i32
        {
            reader.ok = false;
        }

        roster
    }
}
