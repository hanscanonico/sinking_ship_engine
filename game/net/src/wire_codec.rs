//! The wire format (D11; the Unity port's `WireCodec`), one codec per match: every packet opens
//! with the protocol version, the first `HASH_BYTES` of the match's hash and its kind; one of
//! another version or match is refused. The room protocol's kinds ride the same opening.

// An input packet carries a seat's last few frames, the newest last, so a lost packet costs
// nothing while a later one arrives. A snapshot carries the match quantized, each field at its
// kind's quantum (SnapshotField), with the client's ack: every number a 64-bit whole number.

// The numbers follow the records' own tables (MatchState's fields and those it nests), walked
// once each way a beat; a prop's only when it is not as it was (Kept). Seats are listed by id,
// so a snapshot of only some is valid. A key a table lacks is told in `pushed`, lost on the wire.

// Godot packs the numbers as 64-bit words and compresses them; the sim has no compressor, so
// each travels as a zigzag varint behind their count: the numbers are Godot's, the bytes the
// sim's own. A match's hash is the sim's too, so a Godot client is refused DATA at its HELLO.

use crate::net_rules::{NetRules, RuleValue};
use crate::snapshot_entries::SnapshotEntries;
use crate::snapshot_packet::SnapshotPacket;
use indexmap::IndexMap;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_state::MatchState;
use sim::sim_math::SimMath;
use sim::snapshot_digest::sha256_hex;
use sim::snapshot_field::{Kind as FieldKind, Row, SnapValue, Snapshot, SnapshotField};
use sim::vec2i::Vec2i;
use sim::vec3::Vec3;
use std::sync::{Arc, LazyLock};

/// What a packet is: its byte after the opening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Input = 0,
    Snapshot = 1,
    Hello = 2,
    Welcome = 3,
    Refused = 4,
    Create = 5,
    Join = 6,
    Leave = 7,
    Start = 8,
    Roster = 9,
    Begin = 10,
    Ping = 11,
    Pong = 12,
    /// The reference's TIMELINE, a section of the sinking's timeline: never sent here, where
    /// each player bakes her sinking (ADR 0118); its number kept so the others keep theirs.
    Timeline = 13,
    Watch = 14,
    Quick = 15,
    /// A host's choices for its room's match (ADR 0118 item 3).
    Choices = 16,
}

impl Kind {
    /// The kind of a number, as C#'s cast from `int`; `None` for one past `KIND_COUNT`.
    pub fn from_i32(value: i32) -> Option<Kind> {
        const ALL: [Kind; WireCodec::KIND_COUNT as usize] = [
            Kind::Input,
            Kind::Snapshot,
            Kind::Hello,
            Kind::Welcome,
            Kind::Refused,
            Kind::Create,
            Kind::Join,
            Kind::Leave,
            Kind::Start,
            Kind::Roster,
            Kind::Begin,
            Kind::Ping,
            Kind::Pong,
            Kind::Timeline,
            Kind::Watch,
            Kind::Quick,
            Kind::Choices,
        ];
        usize::try_from(value)
            .ok()
            .and_then(|index| ALL.get(index).copied())
    }
}

/// Why a packet is not one of this protocol and match: too short to tell or of no kind there
/// is, of another protocol version, or of another match's data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mismatch {
    None = 0,
    Malformed = 1,
    Version = 2,
    Data = 3,
}

/// One field of a section as the codec walks it: its key, its kind, for a list of records
/// their walk, and its kind's quantum.
#[derive(Debug)]
struct Field {
    key: String,
    kind: FieldKind,
    walk: Arc<Vec<Field>>,
    quantum: f64,
    /// Whether a whole number of it is 64-bit in a snapshot (the seed, the rng's state).
    wide: bool,
}

/// Each section — "snapshot" and the key of every list of records in it — as the codec walks
/// it. Built once from the records' tables and never changed.
static WALKS: LazyLock<IndexMap<String, Arc<Vec<Field>>>> = LazyLock::new(compile);

/// Reads a packet, noting rather than failing when it runs short.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    pub ok: bool,
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Reader<'a> {
        Reader {
            ok: true,
            bytes,
            at: 0,
        }
    }

    pub fn byte(&mut self) -> i32 {
        if self.at >= self.bytes.len() {
            self.ok = false;
            return 0;
        }

        self.at += 1;
        i32::from(self.bytes[self.at - 1])
    }

    pub fn bytes(&mut self, count: i64) -> Vec<u8> {
        let fits = usize::try_from(count)
            .ok()
            .filter(|count| self.at + count <= self.bytes.len());
        let Some(count) = fits else {
            self.ok = false;
            return Vec::new();
        };
        self.at += count;
        self.bytes[self.at - count..self.at].to_vec()
    }

    /// A zigzag varint: any 64-bit whole number, small ones in a byte.
    pub fn integer(&mut self) -> i64 {
        let mut zigzag: u64 = 0;
        let mut shift = 0;
        while self.ok && shift < 64 {
            let next = self.byte();
            zigzag |= ((next & 0x7F) as u64) << shift;
            if next & 0x80 == 0 {
                break;
            }

            shift += 7;
        }

        ((zigzag >> 1) as i64) ^ -((zigzag & 1) as i64)
    }

    /// Four bytes, the low first.
    pub fn u32(&mut self) -> i64 {
        let a = i64::from(self.byte());
        let b = i64::from(self.byte()) << 8;
        let c = i64::from(self.byte()) << 16;
        let d = i64::from(self.byte()) << 24;
        a | b | c | d
    }

    pub fn finished(&self) -> bool {
        self.ok && self.at == self.bytes.len()
    }
}

/// A packet being written, little-endian: what Godot's StreamPeerBuffer puts.
#[derive(Clone, Debug, Default)]
pub struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    pub fn new() -> Writer {
        Writer::default()
    }

    pub fn put_u8(&mut self, value: i32) {
        self.bytes.push(value as u8);
    }

    pub fn put8(&mut self, value: i32) {
        self.bytes.push(value as i8 as u8);
    }

    pub fn put_u16(&mut self, value: i32) {
        self.bytes.push(value as u8);
        self.bytes.push((value >> 8) as u8);
    }

    pub fn put_u32(&mut self, value: i64) {
        self.bytes.push(value as u8);
        self.bytes.push((value >> 8) as u8);
        self.bytes.push((value >> 16) as u8);
        self.bytes.push((value >> 24) as u8);
    }

    pub fn put_data(&mut self, data: &[u8]) {
        self.bytes.extend_from_slice(data);
    }

    /// A zigzag varint, as `Reader::integer` reads it.
    pub fn put_int(&mut self, value: i64) {
        let mut zigzag = (value.wrapping_shl(1) ^ (value >> 63)) as u64;
        loop {
            let low = (zigzag & 0x7F) as u8;
            zigzag >>= 7;
            if zigzag == 0 {
                self.bytes.push(low);
                return;
            }

            self.bytes.push(low | 0x80);
        }
    }

    pub fn size(&self) -> usize {
        self.bytes.len()
    }

    pub fn data(&self) -> Vec<u8> {
        self.bytes.clone()
    }

    /// The bytes written, the writer spent (C#'s `Data()` where the writer is done with).
    pub fn into_data(self) -> Vec<u8> {
        self.bytes
    }
}

/// A snapshot's numbers, in the tables' order, put or taken one at a time.
struct Values {
    ints: Vec<i64>,
    ok: bool,
    at: usize,
}

impl Values {
    fn new(ints: Vec<i64>) -> Values {
        Values {
            ints,
            ok: true,
            at: 0,
        }
    }

    fn put(&mut self, value: i64) {
        self.ints.push(value);
    }

    fn take(&mut self) -> i64 {
        if self.at >= self.ints.len() {
            self.ok = false;
            return 0;
        }

        self.at += 1;
        self.ints[self.at - 1]
    }

    /// The next count numbers, taken at once; none where the snapshot runs short.
    fn take_run(&mut self, count: usize) -> Vec<i64> {
        if self.at + count > self.ints.len() {
            self.ok = false;
            return Vec::new();
        }

        self.at += count;
        self.ints[self.at - count..self.at].to_vec()
    }

    fn finished(&self) -> bool {
        self.ok && self.at == self.ints.len()
    }
}

/// A snapshot's props as a codec last put or took them: each entry, and the numbers they all
/// came to, prop after prop. Put, a run of `KEPT_RUN` props as they were is their numbers then,
/// unwalked; taken, a prop whose numbers come as before is the entry made of them then.
#[derive(Clone, Default)]
struct Kept {
    entries: Vec<Option<Arc<Snapshot>>>,
    numbers: Vec<i64>,
    /// The railings' hits as last put or taken, and the numbers they came to: the Titanic's
    /// 721 are walked only on a tick that hits one (#410).
    amounts: Vec<f64>,
    amount_numbers: Vec<i64>,
}

/// The codec of one match. A clone speaks as it does, as C# shares one codec between a host
/// and its client in one process (`LoopbackMatch`).
#[derive(Clone)]
pub struct WireCodec {
    /// What the codec was asked to put and could not: a record with a key its table does not
    /// carry, or without one it does. Godot pushes an error; here whoever drives it reads them.
    pub pushed: Vec<String>,
    hash: Vec<u8>,
    sent_props: Kept,
    taken_props: Kept,
}

impl WireCodec {
    /// 14: a host sends its room's choices (CHOICES), which ROSTER shows and BEGIN carries with
    /// the match's hash; 13 the reference's, whose codec holds the number's history.
    pub const PROTOCOL_VERSION: i32 = 14;

    /// The build of what plays a match — sim, bots, net layer — bumped by hand whenever a
    /// change there would play the same data differently: part of every match's hash.
    pub const SIM_BUILD: i32 = 12;

    pub const HASH_BYTES: usize = 8;

    /// How far apart, in quanta, two values `within_quantum` may be: a rounding on each side,
    /// and a single-precision Vector3's own error at a few tens of metres.
    pub const QUANTA_APART: f64 = 1.01;

    /// The most a snapshot's numbers come to, as 64-bit words, so a forged count cannot ask for more.
    pub const MOST_BYTES: i64 = 1 << 20;

    /// How many props in a row a codec asks at once whether they are as it last had them
    /// (Kept): a laid saloon at rest is a few such questions, not one a piece.
    pub const KEPT_RUN: usize = 16;

    /// How many kinds of packet there are.
    pub const KIND_COUNT: i32 = 17;

    /// A codec for the match whose `match_hash` is the hash given.
    pub fn new(data_hash: &str) -> WireCodec {
        let units: Vec<u16> = data_hash.encode_utf16().collect();
        let opening = &units[..units.len().min(Self::HASH_BYTES * 2)];
        WireCodec {
            pushed: Vec::new(),
            hash: Self::hex_decode_units(opening),
            sent_props: Kept::default(),
            taken_props: Kept::default(),
        }
    }

    /// The hash both ends of a config's match must share to play it alike: its data
    /// (`MatchConfig::data_hash`), the net rules and `SIM_BUILD`, each rule's number by its bits.
    pub fn match_hash(config: &MatchConfig, net_rules: &NetRules) -> String {
        let mut described = vec![Self::SIM_BUILD.to_string(), config.kept_data_hash()];
        for (key, value) in net_rules.fields() {
            described.push(format!("{key}={}", Self::told(value)));
        }

        Self::sha256_text(&described.join("|"))
    }

    /// A number of a rule as the hash tells it: a whole number in decimal, a double by its bits.
    fn told(value: RuleValue) -> String {
        match value {
            RuleValue::Double(number) => format!("{:016x}", number.to_bits()),
            RuleValue::Bool(flag) => (if flag { "true" } else { "false" }).to_string(),
            RuleValue::Int(whole) => whole.to_string(),
        }
    }

    /// A text's SHA-256, as lower-case hex: Godot's sha256_text.
    pub fn sha256_text(text: &str) -> String {
        sha256_hex(text.as_bytes())
    }

    /// Bytes as lower-case hex: Godot's hex_encode.
    pub fn hex_encode(bytes: &[u8]) -> String {
        bytes.iter().map(|value| format!("{value:02x}")).collect()
    }

    /// Hex as bytes, two digits a byte: Godot's hex_decode, which gives none for a text it
    /// cannot read.
    pub fn hex_decode(hex: &str) -> Vec<u8> {
        let units: Vec<u16> = hex.encode_utf16().collect();
        Self::hex_decode_units(&units)
    }

    /// `hex_decode` over a text's UTF-16 units, as C# counts and indexes a string.
    fn hex_decode_units(hex: &[u16]) -> Vec<u8> {
        if !hex.len().is_multiple_of(2) {
            return Vec::new();
        }

        let mut bytes = Vec::with_capacity(hex.len() / 2);
        for [high, low] in hex.as_chunks::<2>().0 {
            let (high, low) = (Self::digit(*high), Self::digit(*low));
            if high < 0 || low < 0 {
                return Vec::new();
            }

            bytes.push(((high << 4) | low) as u8);
        }

        bytes
    }

    fn digit(letter: u16) -> i32 {
        match letter {
            0x30..=0x39 => i32::from(letter) - 0x30,
            0x61..=0x66 => i32::from(letter) - 0x61 + 10,
            0x41..=0x46 => i32::from(letter) - 0x41 + 10,
            _ => -1,
        }
    }

    /// The packet carrying one seat's frames for consecutive ticks, oldest first.
    pub fn encode_inputs(&self, frames: &[InputFrame]) -> Vec<u8> {
        let mut output = self.header(Kind::Input);
        output.put_int(frames.last().map_or(0, |frame| i64::from(frame.tick)));
        output.put_u8(frames.len() as i32);
        for frame in frames {
            let most = InputFrame::AXIS_MAX;
            output.put8(SimMath::clamp_i32(frame.move_.x, -most, most));
            output.put8(SimMath::clamp_i32(frame.move_.y, -most, most));
            output.put_u16(SimMath::pos_mod(frame.look_yaw, InputFrame::YAW_STEPS));
            output.put_u8(frame.buttons & 0xFF);
        }

        output.into_data()
    }

    /// The frames an input packet carries, oldest first, for a seat; none when it is not an
    /// input packet of this match and protocol, or its ticks are past a whole number's range.
    pub fn decode_inputs(&self, bytes: &[u8], seat: i32) -> Vec<InputFrame> {
        let mut frames = Vec::new();
        let Some(mut reader) = self.open(bytes, Kind::Input) else {
            return frames;
        };
        let newest = reader.integer();
        let count = reader.byte();
        // C#'s unchecked long arithmetic, wrapping as it does on a forged tick.
        let oldest = newest.wrapping_sub(i64::from(count)).wrapping_add(1);
        if oldest < i64::from(i32::MIN) || newest > i64::from(i32::MAX) {
            return frames;
        }

        for index in 0..count {
            let x = Self::signed_byte(reader.byte());
            let y = Self::signed_byte(reader.byte());
            let look = reader.byte() | (reader.byte() << 8);
            let buttons = reader.byte();
            let tick = oldest.wrapping_add(i64::from(index)) as i32;
            frames.push(InputFrame::new(seat, tick, Vec2i::new(x, y), buttons, look));
        }

        if !reader.finished() {
            frames.clear();
        }

        frames
    }

    /// The packet carrying a snapshot, whatever seats it lists, to a client whose input the
    /// host has applied up to ack and heard up to heard, early ticks ahead of need.
    pub fn encode_snapshot(
        &mut self,
        snapshot: &Snapshot,
        ack: i32,
        heard: i32,
        early: i32,
    ) -> Vec<u8> {
        let mut values = Values::new(Vec::new());
        values.put(i64::from(ack));
        values.put(i64::from(heard));
        values.put(i64::from(early));
        put_record(
            &mut values,
            snapshot,
            walk("snapshot"),
            Some(&mut self.sent_props),
            &mut self.pushed,
        );
        let mut output = self.header(Kind::Snapshot);
        output.put_u32(values.ints.len() as i64);
        for number in &values.ints {
            output.put_int(*number);
        }

        output.into_data()
    }

    /// The numbers a snapshot packet carries, in order; `None` when it is not one of this
    /// match and protocol.
    pub fn snapshot_numbers(&self, bytes: &[u8]) -> Option<Vec<i64>> {
        let mut reader = self.open(bytes, Kind::Snapshot)?;
        let count = reader.u32();
        if !reader.ok || count > Self::MOST_BYTES / 8 {
            return None;
        }

        let mut numbers = Vec::with_capacity(count as usize);
        let mut index = 0;
        while index < count && reader.ok {
            numbers.push(reader.integer());
            index += 1;
        }

        reader.finished().then_some(numbers)
    }

    /// The snapshot packet bytes hold; `None` when they are not one of this match and protocol.
    pub fn decode_snapshot(&mut self, bytes: &[u8]) -> Option<SnapshotPacket> {
        let numbers = self.snapshot_numbers(bytes)?;
        let mut values = Values::new(numbers);
        let ack = values.take();
        let heard = values.take();
        let early = values.take();
        let snapshot = record(&mut values, walk("snapshot"), Some(&mut self.taken_props));
        if !values.finished() || !in_int(ack) || !in_int(heard) || !in_int(early) {
            return None;
        }

        Some(SnapshotPacket::new(
            Arc::new(snapshot),
            ack as i32,
            heard as i32,
            early as i32,
        ))
    }

    /// What bytes are, or -1 when they are no packet of this match and protocol.
    pub fn kind_of(&self, bytes: &[u8]) -> i32 {
        if self.mismatch_of(bytes) != Mismatch::None {
            return -1;
        }

        i32::from(bytes[1 + Self::HASH_BYTES])
    }

    /// How bytes open against this protocol and match: `None` when they are one of theirs.
    /// The version is read first, so any build can tell another's packet apart.
    pub fn mismatch_of(&self, bytes: &[u8]) -> Mismatch {
        if bytes.len() < 2 + Self::HASH_BYTES {
            return Mismatch::Malformed;
        }

        if i32::from(bytes[0]) != Self::PROTOCOL_VERSION {
            return Mismatch::Version;
        }

        if self.hash.len() != Self::HASH_BYTES || bytes[1..=Self::HASH_BYTES] != self.hash[..] {
            return Mismatch::Data;
        }

        if i32::from(bytes[1 + Self::HASH_BYTES]) >= Self::KIND_COUNT {
            return Mismatch::Malformed;
        }

        Mismatch::None
    }

    /// The finest a snapshot's key under a section ("snapshot", "seats", "props", "bonuses"
    /// or "events") travels at: 0 for one carried exactly, -1 for one not carried at all.
    pub fn quantum(section: &str, key: &str) -> f64 {
        WALKS
            .get(section)
            .and_then(|walk| walk.iter().find(|field| field.key == key))
            .map_or(-1.0, |field| field.quantum)
    }

    /// Whether two records of a section ("seats" or "props") are one state as far as the wire
    /// can tell: every count and flag the same, every number within a quantum each side.
    pub fn within_quantum(section: &str, one: &Snapshot, other: &Snapshot) -> bool {
        walk(section)
            .iter()
            .all(|field| within(one.get(&field.key), other.get(&field.key), field.quantum))
    }

    /// Whether two values of a snapshot's key under a section are one as far as the wire can
    /// tell, as `within_quantum`.
    pub fn field_within_quantum(
        section: &str,
        key: &str,
        one: Option<&SnapValue>,
        other: Option<&SnapValue>,
    ) -> bool {
        within(one, other, Self::quantum(section, key))
    }

    /// A packet of a kind, opened: what follows is the caller's to put.
    pub fn header(&self, kind: Kind) -> Writer {
        let mut output = Writer::new();
        output.put_u8(Self::PROTOCOL_VERSION);
        let mut hash = [0u8; Self::HASH_BYTES];
        let length = self.hash.len().min(Self::HASH_BYTES);
        hash[..length].copy_from_slice(&self.hash[..length]);
        output.put_data(&hash);
        output.put_u8(kind as i32);
        output
    }

    /// A reader past the opening of bytes; `None` when they are not a packet of the kind, of
    /// this match and protocol.
    pub fn open<'a>(&self, bytes: &'a [u8], kind: Kind) -> Option<Reader<'a>> {
        if self.kind_of(bytes) != kind as i32 {
            return None;
        }

        let mut reader = Reader::new(bytes);
        reader.bytes(2 + Self::HASH_BYTES as i64);
        Some(reader)
    }

    fn signed_byte(value: i32) -> i32 {
        if value >= 128 {
            value - 256
        } else {
            value
        }
    }
}

fn walk(section: &str) -> &'static Arc<Vec<Field>> {
    match WALKS.get(section) {
        Some(walk) => walk,
        None => panic!("the wire has no section {section:?}"),
    }
}

fn compile() -> IndexMap<String, Arc<Vec<Field>>> {
    let mut walks = IndexMap::new();
    let snapshot = compiled(MatchState::fields(), &mut walks, true);
    walks.insert("snapshot".to_string(), snapshot);
    walks
}

/// A record's table as the codec walks it; each list of records in it is a section of its
/// own, by its key.
fn compiled(
    fields: &[Row],
    walks: &mut IndexMap<String, Arc<Vec<Field>>>,
    snapshot: bool,
) -> Arc<Vec<Field>> {
    let mut walk = Vec::with_capacity(fields.len());
    for row in fields {
        let key = SnapshotField::key_of(row);
        let mut nested = Arc::new(Vec::new());
        if row.kind == FieldKind::Records {
            let rows = row.fields.expect("a Records row has its table");
            nested = compiled(rows, walks, false);
            walks.insert(key.clone(), Arc::clone(&nested));
        }

        let wide = snapshot && (key == "seed" || key == "rng");
        walk.push(Field {
            quantum: SnapshotField::quantum(row.kind),
            key,
            kind: row.kind,
            walk: nested,
            wide,
        });
    }

    Arc::new(walk)
}

fn within(a: Option<&SnapValue>, b: Option<&SnapValue>, quantum: f64) -> bool {
    if quantum == 0.0 {
        return SnapshotEntries::same_value(a, b);
    }

    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    let apart = quantum * WireCodec::QUANTA_APART;
    match a {
        SnapValue::Vec3(here) => {
            let SnapValue::Vec3(there) = b else {
                return false;
            };
            let off = *here - *there;
            SimMath::max(
                SimMath::abs(off.x),
                SimMath::max(SimMath::abs(off.y), SimMath::abs(off.z)),
            ) <= apart
        }
        SnapValue::Amounts(these) => {
            let SnapValue::Amounts(those) = b else {
                return false;
            };
            these.len() == those.len()
                && these
                    .iter()
                    .zip(those.iter())
                    .all(|(one, other)| SimMath::abs(one - other) <= apart)
        }
        _ => SimMath::abs(to_double(Some(a)) - to_double(Some(b))) <= apart,
    }
}

fn in_int(value: i64) -> bool {
    i32::try_from(value).is_ok()
}

fn to_long(value: Option<&SnapValue>) -> i64 {
    match value {
        Some(SnapValue::Int(whole)) => i64::from(*whole),
        Some(SnapValue::Long(wide)) => *wide,
        Some(SnapValue::Bool(flag)) => i64::from(*flag),
        _ => 0,
    }
}

fn to_double(value: Option<&SnapValue>) -> f64 {
    match value {
        Some(SnapValue::Double(number)) => *number,
        Some(SnapValue::Int(whole)) => f64::from(*whole),
        Some(SnapValue::Long(wide)) => *wide as f64,
        _ => 0.0,
    }
}

fn is_true(value: Option<&SnapValue>) -> bool {
    matches!(value, Some(SnapValue::Bool(true)))
}

/// Whether a field of a kind is one number kept at a quantum.
fn scalar(kind: FieldKind) -> bool {
    matches!(
        kind,
        FieldKind::Length | FieldKind::Angle | FieldKind::Degrees | FieldKind::Amount
    )
}

/// How many numbers a record walked so comes to: every field of a prop is of a size of its own.
fn width(walk: &[Field]) -> usize {
    let mut width = 0;
    for field in walk {
        if field.kind == FieldKind::Int || field.kind == FieldKind::Bool {
            width += 1;
            continue;
        }

        let count = SnapshotField::quanta_count(field.kind);
        assert!(
            SnapshotField::quantized(field.kind) && count > 0,
            "every field of a prop of a size of its own"
        );
        width += count as usize;
    }

    width
}

/// A record's numbers, walked as its walk; its props, where it is a snapshot, as kept has them.
fn put_record(
    values: &mut Values,
    record: &Snapshot,
    walk: &[Field],
    mut kept: Option<&mut Kept>,
    pushed: &mut Vec<String>,
) {
    if record.len() != walk.len() {
        let keys: Vec<&str> = record.keys().map(String::as_str).collect();
        pushed.push(format!(
            "wire: a record of {} has keys the codec does not carry",
            keys.join(", ")
        ));
    }

    for field in walk {
        let value = record.get(&field.key);
        if value.is_none() {
            pushed.push(format!("wire: a record has no {}", field.key));
        }

        // A seat's numbers and flags are put here, as SnapshotField's quanta puts them.
        let kind = field.kind;
        if kind == FieldKind::Int {
            values.ints.push(to_long(value));
        } else if kind == FieldKind::Bool {
            values.ints.push(i64::from(is_true(value)));
        } else if kind == FieldKind::Lengths || kind == FieldKind::Speeds {
            let vector = match value {
                Some(SnapValue::Vec3(given)) => *given,
                _ => Vec3::ZERO,
            };
            values.ints.extend(SnapshotField::quanta_vec3(kind, vector));
        } else if scalar(kind) {
            values
                .ints
                .extend(SnapshotField::quanta(kind, to_double(value)));
        } else if let Some(kept) = kept.as_deref_mut().filter(|_| field.key == "props") {
            let props = match value {
                Some(SnapValue::Records(records)) => records.as_slice(),
                _ => &[],
            };
            put_kept(values, props, &field.walk, kept, pushed);
        } else if let Some(kept) = kept.as_deref_mut().filter(|_| kind == FieldKind::Amounts) {
            let amounts = match value {
                Some(SnapValue::Amounts(amounts)) => amounts.as_slice(),
                _ => &[],
            };
            put_amounts(values, amounts, field, kept, pushed);
        } else {
            put_field(values, value, field, pushed);
        }
    }
}

/// The railings' hits, as the numbers kept last put for them while they are as they were
/// then; walked as the field says, into them, when not.
fn put_amounts(
    values: &mut Values,
    amounts: &[f64],
    field: &Field,
    kept: &mut Kept,
    pushed: &mut Vec<String>,
) {
    if !SnapshotEntries::same_amounts(amounts, &kept.amounts) || kept.amount_numbers.is_empty() {
        let mut walked = Values::new(Vec::new());
        let given = SnapValue::Amounts(Arc::new(amounts.to_vec()));
        put_field(&mut walked, Some(&given), field, pushed);
        kept.amounts = amounts.to_vec();
        kept.amount_numbers = walked.ints;
    }

    values.ints.extend_from_slice(&kept.amount_numbers);
}

/// The props, as the numbers kept last put for them: only a prop not as it was is walked,
/// into them, and kept for the next.
fn put_kept(
    values: &mut Values,
    props: &[Arc<Snapshot>],
    walk: &[Field],
    kept: &mut Kept,
    pushed: &mut Vec<String>,
) {
    let count = props.len();
    let width = width(walk);
    values.put(count as i64);
    if kept.entries.len() != count {
        kept.entries.resize(count, None);
        kept.numbers.resize(count * width, 0);
    }

    for first in (0..count).step_by(WireCodec::KEPT_RUN) {
        let last = (first + WireCodec::KEPT_RUN).min(count);
        if same_run(props, &kept.entries, first, last) {
            continue;
        }

        for index in first..last {
            let record = &props[index];
            if SnapshotEntries::same(Some(record), kept.entries[index].as_deref()) {
                continue;
            }

            let mut walked = Values::new(Vec::new());
            put_record(&mut walked, record, walk, None, pushed);
            kept.numbers[index * width..(index + 1) * width].copy_from_slice(&walked.ints[..width]);
            kept.entries[index] = Some(Arc::clone(record));
        }
    }

    values.ints.extend_from_slice(&kept.numbers);
}

fn same_run(
    records: &[Arc<Snapshot>],
    entries: &[Option<Arc<Snapshot>>],
    first: usize,
    last: usize,
) -> bool {
    (first..last)
        .all(|index| SnapshotEntries::same(Some(&records[index]), entries[index].as_deref()))
}

fn put_field(
    values: &mut Values,
    value: Option<&SnapValue>,
    field: &Field,
    pushed: &mut Vec<String>,
) {
    match field.kind {
        FieldKind::Int => {
            values.put(to_long(value));
            return;
        }
        FieldKind::Bool => {
            values.put(i64::from(is_true(value)));
            return;
        }
        FieldKind::Name => {
            let text = match value {
                Some(SnapValue::Name(name)) => name.as_bytes(),
                _ => &[],
            };
            values.put(text.len() as i64);
            for code in text {
                values.put(i64::from(*code));
            }

            return;
        }
        FieldKind::Ints => {
            let ints = match value {
                Some(SnapValue::Ints(ints)) => ints.as_slice(),
                _ => &[],
            };
            values.put(ints.len() as i64);
            for item in ints {
                values.put(i64::from(*item));
            }

            return;
        }
        FieldKind::Records => {
            let records = match value {
                Some(SnapValue::Records(records)) => records.as_slice(),
                _ => &[],
            };
            values.put(records.len() as i64);
            for record in records {
                put_record(values, record, &field.walk, None, pushed);
            }

            return;
        }
        _ => {}
    }

    let quanta = match value {
        Some(SnapValue::Vec3(vector)) => SnapshotField::quanta_vec3(field.kind, *vector),
        Some(SnapValue::Amounts(amounts)) => SnapshotField::quanta_double(field.kind, amounts),
        _ => {
            if SnapshotField::quantized(field.kind) && SnapshotField::quanta_count(field.kind) < 0 {
                Vec::new()
            } else {
                SnapshotField::quanta(field.kind, to_double(value))
            }
        }
    };
    if SnapshotField::quanta_count(field.kind) < 0 {
        values.put(quanta.len() as i64);
    }

    for whole in quanta {
        values.put(whole);
    }
}

/// The record the values hold next, walked as its walk; its props, where it is a snapshot, as
/// kept has them. A whole number past an int's range, where the snapshot keeps an int, breaks it.
fn record(values: &mut Values, walk: &[Field], mut kept: Option<&mut Kept>) -> Snapshot {
    let mut record = Snapshot::with_capacity(walk.len());
    for field in walk {
        let kind = field.kind;
        let value = if kind == FieldKind::Int {
            whole(values, field.wide)
        } else if kind == FieldKind::Bool {
            SnapValue::Bool(values.take() != 0)
        } else if kind == FieldKind::Lengths || kind == FieldKind::Speeds {
            let unit = field.quantum;
            let x = values.take() as f64 * unit;
            let y = values.take() as f64 * unit;
            let z = values.take() as f64 * unit;
            SnapValue::Vec3(Vec3::new(x, y, z))
        } else if scalar(kind) {
            SnapValue::Double(values.take() as f64 * field.quantum)
        } else if let Some(kept) = kept.as_deref_mut().filter(|_| field.key == "props") {
            SnapValue::Records(Arc::new(take_kept(values, &field.walk, kept)))
        } else if let Some(kept) = kept.as_deref_mut().filter(|_| kind == FieldKind::Amounts) {
            SnapValue::Amounts(Arc::new(take_amounts(values, field, kept)))
        } else {
            take_field(values, field)
        };
        record.insert(field.key.clone(), value);
    }

    record
}

/// A whole number the values hold next: a long where wide, else an int, one past its range
/// breaking the packet.
fn whole(values: &mut Values, wide: bool) -> SnapValue {
    let value = values.take();
    if wide {
        return SnapValue::Long(value);
    }

    match i32::try_from(value) {
        Ok(value) => SnapValue::Int(value),
        Err(_) => {
            values.ok = false;
            SnapValue::Int(0)
        }
    }
}

/// The railings' hits the values hold next: the hits kept last took while their numbers come
/// as they came then, else walked and kept for the next.
fn take_amounts(values: &mut Values, field: &Field, kept: &mut Kept) -> Vec<f64> {
    let count = count(values);
    let numbers = values.take_run(count);
    if !values.ok {
        return Vec::new();
    }

    let mut whole = Vec::with_capacity(count + 1);
    whole.push(count as i64);
    whole.extend_from_slice(&numbers);
    if whole != kept.amount_numbers {
        kept.amount_numbers = whole;
        kept.amounts = SnapshotField::amounts_from_quanta(field.kind, &numbers);
    }

    kept.amounts.clone()
}

/// The props the values hold next: each whose numbers come as kept last took them the entry
/// made of them then, every other walked and kept for the next.
fn take_kept(values: &mut Values, walk: &[Field], kept: &mut Kept) -> Vec<Arc<Snapshot>> {
    let count = count(values);
    let width = width(walk);
    let numbers = values.take_run(count * width);
    if !values.ok {
        return Vec::new();
    }

    if kept.entries.len() != count || kept.numbers.len() != numbers.len() {
        kept.entries.resize(count, None);
        kept.numbers = Vec::new();
    }

    let was = std::mem::take(&mut kept.numbers);
    let any = !was.is_empty();
    for first in (0..count).step_by(WireCodec::KEPT_RUN) {
        let last = (first + WireCodec::KEPT_RUN).min(count);
        let (from, to) = (first * width, last * width);
        if any && numbers[from..to] == was[from..to] {
            continue;
        }

        for (index, entry) in kept.entries.iter_mut().enumerate().take(last).skip(first) {
            let (from, to) = (index * width, (index + 1) * width);
            if any && numbers[from..to] == was[from..to] {
                continue;
            }

            let mut walked = Values::new(numbers[from..to].to_vec());
            *entry = Some(Arc::new(record(&mut walked, walk, None)));
            if !walked.ok {
                values.ok = false;
            }
        }
    }

    kept.numbers = numbers;
    if !values.ok {
        // What a broken packet made is no entry to keep: the next is walked afresh.
        kept.numbers = Vec::new();
        return Vec::new();
    }

    kept.entries
        .iter()
        .map(|entry| entry.clone().unwrap_or_default())
        .collect()
}

fn take_field(values: &mut Values, field: &Field) -> SnapValue {
    let kind = field.kind;
    match kind {
        FieldKind::Bool => return SnapValue::Bool(values.take() != 0),
        FieldKind::Name => {
            let length = count(values);
            let mut text = Vec::with_capacity(length);
            for _ in 0..length {
                let code = values.take();
                if !(0..=0xFF).contains(&code) {
                    values.ok = false;
                }

                text.push(code as u8);
            }

            return SnapValue::Name(String::from_utf8_lossy(&text).into_owned());
        }
        FieldKind::Ints => {
            let length = count(values);
            let mut ints = Vec::with_capacity(length);
            for _ in 0..length {
                ints.push(whole(values, false).as_i32());
            }

            return SnapValue::Ints(Arc::new(ints));
        }
        FieldKind::Records => {
            let length = count(values);
            let mut records = Vec::with_capacity(length);
            for _ in 0..length {
                records.push(Arc::new(record(values, &field.walk, None)));
            }

            return SnapValue::Records(Arc::new(records));
        }
        FieldKind::Int => return whole(values, field.wide),
        _ => {}
    }

    let count = match SnapshotField::quanta_count(kind) {
        below if below < 0 => count(values),
        count => count as usize,
    };
    let quanta: Vec<i64> = (0..count).map(|_| values.take()).collect();
    if kind == FieldKind::Amounts {
        return SnapValue::Amounts(Arc::new(SnapshotField::amounts_from_quanta(kind, &quanta)));
    }

    if count == 3 {
        return SnapValue::Vec3(SnapshotField::vector_from_quanta(kind, &quanta));
    }

    SnapValue::Double(SnapshotField::from_quanta(kind, &quanta))
}

/// A list's length; a negative or an absurd one breaks the packet.
fn count(values: &mut Values) -> usize {
    let count = values.take();
    if !(0..=0xFFFF).contains(&count) {
        values.ok = false;
        return 0;
    }

    count as usize
}
