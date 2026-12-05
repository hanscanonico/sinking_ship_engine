//! The baked sinking (§5b.4, D7): what SinkBake made of the stepper's run from the hit to the
//! end — states where the sinking needs them, each its physics second, and per piece of her
//! hull that never broke (a leaf: the whole ship, while she does not break; from SH33 the two
//! or three she broke into) where the sea stands up it and its attitude, then the head of every
//! leaf's every cell's water, the pressure of every cell's pocket and what lights every cell —
//! a leaf's numbers before it broke away being those of the piece it was part of then — and how
//! fast water passed each opening getting there; and every event at its exact second, a lurch
//! and a funnel's fall with their warnings, each the piece's it happened to; where along her
//! each piece runs, what it broke from and when; and the worst her bending came to. Kept
//! compact: a state its neighbours, read between (Blended, Pocket), reproduce within keep_level
//! of water, keep_turn_deg of attitude and keep_air of a pocket's pressure (SeaPhysics, est.)
//! is dropped, but never one an event happens at. What stays is held as integers —
//! microseconds, millimetres, and millionths of a unit quaternion's components (about a
//! ten-thousandth of a degree) — each a difference from the one before, in pages behind a
//! header, so a client can play the first page while the rest is coming (D11); Digest() pins
//! every byte. Match data like the ship's: baked from (ship, scenario, seed), or received from
//! the host with its digest, and never in a snapshot (D5). SinkSchedule reads it. The Godot
//! game compresses each section (Zstandard, the engine's); the sim takes no package and the
//! runtime has no compressor that writes the same bytes on every platform, so a section here is
//! its integers behind their length, uncompressed, and its bytes are not the Godot game's.
//! Blend(), the same blend as a Godot Quaternion, waits for the slice that reads it
//! (SinkSchedule): Blended() gives its four numbers.
//!
//! Ported from the C# `Sinking/SinkTimeline.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::quat::Quat;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_bake::SinkBake;
use crate::sinking::sink_stepper::SinkStepper;
use crate::vec2::Vec2;
use std::sync::Arc;

/// How a bake ends (§5b.1): she is gone — wholly under the sea and still going down, or wholly under on the bottom; the water has stopped coming in and she floats still, upright; the cap came first; or she rests on the bottom with part of her still dry (SH32), the water stopped or the cap come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum TimelineEnd {
    #[default]
    Gone = 0,
    Afloat = 1,
    Capped = 2,
    Aground = 3,
}

impl TimelineEnd {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<TimelineEnd> {
        match value {
            0 => Some(TimelineEnd::Gone),
            1 => Some(TimelineEnd::Afloat),
            2 => Some(TimelineEnd::Capped),
            3 => Some(TimelineEnd::Aground),
            _ => None,
        }
    }
}

/// What the physics announces: a cell takes its first water, a cell is full, water first passes over a low wall or down a stair or hatch, she is gone, her main deck goes under the sea — the plunge begins, her last minutes —, a lurch is coming, she lurches (§5b.4's lurch rule), one side's lifeboats are useless (§5b.1), a cell's air is trapped, and a pocket's air is let out (SinkAir); then what gives way (SH31, SinkFailures): an opening or a wall's panel starts to leak, or gives way; a funnel creaks — the warning of its fall — and falls; her generator stops, or runs again; she is dark, nothing lighting her; a cell's water reaches its lamps; her hull creaks, its bending past stressed_share of its strength; and her hull first touches the bottom (Seabed, SH32); then a hinge starts at a weak spot, and her hull parts there (SH33, HullBreak).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EventKind {
    #[default]
    Flooding = 0,
    Full = 1,
    Spilling = 2,
    Gone = 3,
    Plunging = 4,
    Lurching = 5,
    Lurched = 6,
    BoatsUseless = 7,
    Trapped = 8,
    Vented = 9,
    Leaking = 10,
    GaveWay = 11,
    FunnelStraining = 12,
    FunnelFalling = 13,
    PowerLost = 14,
    PowerBack = 15,
    LightsOut = 16,
    Shorted = 17,
    HullStressed = 18,
    Grounded = 19,
    Hinging = 20,
    Parted = 21,
}

impl EventKind {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 22;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<EventKind> {
        match value {
            0 => Some(EventKind::Flooding),
            1 => Some(EventKind::Full),
            2 => Some(EventKind::Spilling),
            3 => Some(EventKind::Gone),
            4 => Some(EventKind::Plunging),
            5 => Some(EventKind::Lurching),
            6 => Some(EventKind::Lurched),
            7 => Some(EventKind::BoatsUseless),
            8 => Some(EventKind::Trapped),
            9 => Some(EventKind::Vented),
            10 => Some(EventKind::Leaking),
            11 => Some(EventKind::GaveWay),
            12 => Some(EventKind::FunnelStraining),
            13 => Some(EventKind::FunnelFalling),
            14 => Some(EventKind::PowerLost),
            15 => Some(EventKind::PowerBack),
            16 => Some(EventKind::LightsOut),
            17 => Some(EventKind::Shorted),
            18 => Some(EventKind::HullStressed),
            19 => Some(EventKind::Grounded),
            20 => Some(EventKind::Hinging),
            21 => Some(EventKind::Parted),
            _ => None,
        }
    }
}

/// One thing the physics did, at its second.
#[derive(Clone, Debug)]
pub struct Event {
    pub seconds: f64,
    pub kind: EventKind,
    /// The cell, or for Spilling, Leaking and GaveWay the opening, it names; for BoatsUseless the side, "port" or "starboard"; for a funnel's, the funnel; for PowerLost and PowerBack, her generator; nothing else names one.
    pub name: String,
    /// Lurching, Lurched: the list the lurch swings her by, in degrees, positive starboard down; Lurched: the seconds it lasts; FunnelFalling: the seconds the fall takes; HullStressed, Hinging: the share of her strength, positive hogging; Parted: the share of what the hinge kept. Hinging: the seconds the hinge takes to run.
    pub heel_deg: f64,
    pub lasts: f64,
    /// The second it was warned of: its own for what nothing warns of.
    pub warned: f64,
    /// FunnelStraining, FunnelFalling: the way it falls, in her deck's plane, x then z.
    pub along: Vec2,
    /// The piece of her it happened to (Spans): 0 for the whole ship.
    pub piece: i32,
}

impl Event {
    /// C# defaults: heel = 0.0, length = 0.0.
    pub fn new(at: f64, event_kind: EventKind, event_name: &str, heel: f64, length: f64) -> Self {
        todo!()
    }
}

/// Whether the states between two kept ones are reproduced, read between them.
#[derive(Clone, Debug)]
struct Fit {
    times: Vec<f64>,
    true_seas: Vec<f64>,
    true_heads: Vec<f64>,
    true_pockets: Vec<f64>,
    true_turns: Vec<f64>,
    seas: Vec<f64>,
    heads: Vec<f64>,
    pockets: Vec<f64>,
    turns: Vec<f64>,
    leaf_cells: Vec<i32>,
    cells: i32,
    leaves: i32,
    level: f64,
    air: f64,
    /// The cosine of half the turn allowed: two unit quaternions closer than it in their dot product are within the turn.
    close: f64,
}

impl Fit {
    pub fn new(bake: &mut SinkBake, held: Vec<i64>, level: f64, turn_deg: f64, air: f64) -> Self {
        todo!()
    }

    pub fn holds(&self, from: i32, to: i32) -> bool {
        todo!()
    }
}

/// Integers as zigzag varints, any 64-bit one, the small ones in a byte.
#[derive(Clone, Debug)]
struct Writer {
    pub bytes: Vec<u8>,
}

impl Writer {
    pub fn integer(&mut self, value: i64) {
        todo!()
    }

    pub fn raw(&mut self, more: &[u8]) {
        todo!()
    }

    pub fn text(&mut self, value: &str) {
        todo!()
    }
}

/// Reads what Writer wrote, noting rather than failing when it runs short.
#[derive(Clone, Debug)]
struct Reader {
    pub ok: bool,
    bytes: Vec<u8>,
    at: i32,
}

impl Reader {
    pub fn new(read: &[u8]) -> Self {
        todo!()
    }

    pub fn integer(&mut self) -> i64 {
        todo!()
    }

    /// A length: one past MostBytes, or negative, breaks it.
    pub fn count(&mut self) -> i32 {
        todo!()
    }

    pub fn bytes(&mut self, length_of: i32) -> Vec<u8> {
        todo!()
    }

    pub fn text(&mut self) -> String {
        todo!()
    }

    pub fn finished(&self) -> bool {
        todo!()
    }
}

/// The baked sinking (§5b.4, D7): what SinkBake made of the stepper's run from the hit to the end — states where the sinking needs them, each its physics second, and per piece of her hull that never broke (a leaf: the whole ship, while she does not break; from SH33 the two or three she broke into) where the sea stands up it and its attitude, then the head of every leaf's every cell's water, the pressure of every cell's pocket and what lights every cell — a leaf's numbers before it broke away being those of the piece it was part of then — and how fast water passed each opening getting there; and every event at its exact second, a lurch and a funnel's fall with their warnings, each the piece's it happened to; where along her each piece runs, what it broke from and when; and the worst her bending came to. Kept compact: a state its neighbours, read between (Blended, Pocket), reproduce within keep_level of water, keep_turn_deg of attitude and keep_air of a pocket's pressure (SeaPhysics, est.) is dropped, but never one an event happens at. What stays is held as integers — microseconds, millimetres, and millionths of a unit quaternion's components (about a ten-thousandth of a degree) — each a difference from the one before, in pages behind a header, so a client can play the first page while the rest is coming (D11); Digest() pins every byte. Match data like the ship's: baked from (ship, scenario, seed), or received from the host with its digest, and never in a snapshot (D5). SinkSchedule reads it. The Godot game compresses each section (Zstandard, the engine's); the sim takes no package and the runtime has no compressor that writes the same bytes on every platform, so a section here is its integers behind their length, uncompressed, and its bytes are not the Godot game's. Blend(), the same blend as a Godot Quaternion, waits for the slice that reads it (SinkSchedule): Blended() gives its four numbers.
#[derive(Clone, Debug)]
pub struct SinkTimeline {
    /// How many cells each state has, every leaf's together, leaf by leaf.
    pub cells: i32,
    /// Every piece of her the bake followed, the whole ship first, each break's two after the piece it broke (SinkBake.Spans): past the whole ship, where each runs along her, from then to, in ship-local metres; and for every piece the piece it broke from — -1 for the whole ship — and the physics second it did. The leaves, the pieces that never broke, in order, and how many cells each has (PieceStructure.Cut: its cells' order).
    pub spans: Vec<f64>,
    pub parents: Vec<i32>,
    pub born: Vec<f64>,
    pub leaves: Vec<i32>,
    pub leaf_cells: Vec<i32>,
    /// Per state kept, from the hit on: its physics second; per leaf the sea's height up it and its rotation (Attitude), nine numbers; then every cell's head, leaf by leaf, each leaf's cells in their order; then every cell's pocket's pressure in metres of sea over nothing, 0 where it holds none (SinkStepper.Pressures). While a timeline's pages are still coming, only those that came.
    pub times: Vec<f64>,
    pub seas: Vec<f64>,
    pub rotations: Vec<f64>,
    pub heads: Vec<f64>,
    pub pockets: Vec<f64>,
    /// Per state kept, as heads are, what lights each cell (ShipPower.Power).
    pub lits: Vec<u8>,
    /// The openings the whole ship's stepper moves water through, by name, in its order; and per state kept, per one, the m³ a second that passed it either way since the state kept before (Flow, SinkBake.Passed): presentation reads it (ShipPose.flows), and the match its currents (Currents), through the poses the schedule hands out.
    pub passages: Vec<String>,
    pub flows: Vec<f64>,
    /// In the order they happen.
    pub events: Vec<Event>,
    /// The worst her bending came to, as a share of her strength — positive hogging, negative sagging — and where along her (HullGirder).
    pub bending: f64,
    pub bending_x: f64,
    pub end: TimelineEnd,
    /// The physics second she was wholly under, or -1 for never.
    pub gone_at: f64,
    /// Where the sea stands up her at rest, with no water in her: her level ship.
    pub rest: f64,
    /// The steps the bake took, and the states it had before any was dropped.
    pub steps: i32,
    pub states: i32,
    /// The physics second she first holds each SunkSteps-th of the most water she holds by her going — rising, the last the second she holds the most — or empty when she takes none: what her clock is paced by (SinkPacing), in the header, so a client paces a timeline whose pages are still coming.
    pub sunk: Vec<f64>,
    /// How the hit it was baked from was chosen, for a client to draw it again (MustSink): empty until the must-sink rule or a given hit says.
    pub origin: Vec<i64>,
    /// Per state kept, per leaf, its rotation as a unit quaternion, w x y z.
    quaternions: Vec<f64>,
    /// The integers: per state its microsecond, per leaf millimetres of sea and its quaternion, then every cell's heads, pockets and lights, then every passage's flow.
    held: Vec<i64>,
    length: f64,
    total: i32,
    sections: Vec<Vec<u8>>,
    /// A timeline whose pages are coming: each page's digest as its header claims it.
    claims: Vec<Vec<u8>>,
}

impl SinkTimeline {
    /// How many ways a bake ends.
    pub const END_COUNT: i32 = 4;

    /// How many kinds of event there are.
    pub const KIND_COUNT: i32 = 22;

    /// A cell's water this far over its floor, in metres, is its first.
    pub const FIRST_WATER: f64 = 0.01;

    /// Her main deck's height: ship space's origin stands on it (D6).
    pub const MAIN_DECK: f64 = 0.0;

    /// How finely her flooding is recorded (Sunk): the second she first holds each of these many equal shares of the most water she ever holds.
    pub const SUNK_STEPS: i32 = 40;

    /// The integers it is held as: microseconds, millimetres, millionths of a quaternion's component, millionths of a degree, hundredths of m³ a second. A page holds PageStates states. Format changes with the bytes' layout; a section unpacks to no more than MostBytes.
    pub const PER_SECOND: f64 = 1e6;

    pub const PER_METRE: f64 = 1e3;

    pub const PER_UNIT: f64 = 1e6;

    pub const PER_DEGREE: f64 = 1e6;

    pub const PER_FLOW: f64 = 1e2;

    pub const PAGE_STATES: i32 = 256;

    pub const FORMAT: i32 = 7;

    pub const MOST_BYTES: i32 = 1 << 24;

    /// How the four quaternion components and a state's other numbers lie in a page: per leaf, the sea up it and its quaternion.
    pub const QUATERNION: i32 = 4;

    pub const POSE: i32 = 1 + Self::QUATERNION;

    /// The timeline of a stepper baked straight through under the sea, to the end or the cap's physics seconds (SinkBake).
    pub fn bake(stepper: &SinkStepper, sea: &Arc<SeaPhysics>, cap: f64) -> SinkTimeline {
        todo!()
    }

    /// The timeline a bake made, a state dropped where its neighbours reproduce it within so many metres of level, degrees of turn and metres of a pocket's pressure — none dropped at 0.
    pub fn made(bake: &SinkBake, level: f64, turn_deg: f64, air: f64) -> SinkTimeline {
        todo!()
    }

    /// A timeline from its bytes (ToBytes), or null when they are not one whole.
    pub fn from_bytes(bytes: &[u8]) -> Option<SinkTimeline> {
        todo!()
    }

    /// A timeline from its header alone (Sections()[0]), its pages to come (AddPage); null when it is not one — among its pieces past the whole ship, each break's two after the piece it broke, and no piece broken twice.
    pub fn opened(header: &[u8]) -> Option<SinkTimeline> {
        todo!()
    }

    /// The digest of a timeline's sections: SHA-256 of its header, then of each page's own SHA-256 — so a byte changed anywhere changes it, and a client holding the header checks each page as it comes against the digest the header claims for it.
    pub fn digest_of(sections: &[Vec<u8>]) -> String {
        todo!()
    }

    /// The digest a header — a timeline's first section — claims for its timeline: of the header, then of the digests it claims for its pages; "" when it is no header. A client holding only the header checks it against the digest it was given.
    pub fn digest_claimed(header: &[u8]) -> String {
        todo!()
    }

    /// The digest of some bytes as ToBytes lays a timeline out; of the bytes as they are, where they cannot be cut into its sections.
    pub fn digest_of_bytes(bytes: &[u8]) -> String {
        todo!()
    }

    /// The physics second she first holds a share of her water (Sunk) — rounded to its SunkSteps-th — or -1 for never.
    pub fn sunk_at(&self, share: f64) -> f64 {
        todo!()
    }

    /// How many states it keeps, the hit's first — those that came, of one still coming.
    pub fn count(&self) -> i32 {
        todo!()
    }

    /// How many it keeps in all, when every page has come.
    pub fn total(&self) -> i32 {
        todo!()
    }

    /// The physics seconds it runs for.
    pub fn length(&self) -> f64 {
        todo!()
    }

    /// The last kept state at or before some seconds of physics.
    pub fn frame_at(&self, seconds: f64) -> i32 {
        todo!()
    }

    /// Whether she was wholly under before it ended.
    pub fn is_gone(&self) -> bool {
        todo!()
    }

    /// What lights a cell at a kept state (ShipPower.Power): it changes only at a state kept for it — the step's end a cell's short falls in, or an event's — so a state's holds until the next's.
    pub fn lit(&self, frame: i32, cell: i32) -> i32 {
        todo!()
    }

    /// A cell's pocket's pressure some weight of the way from one kept state to the next: carried between them where both hold one, else as the first has it — a pocket comes or goes at a state kept: the one way of reading it between states.
    pub fn pocket(&self, frame: i32, next: i32, weight: f64, cell: i32) -> f64 {
        todo!()
    }

    /// The m³ a second passing a passage either way from one kept state to the next: the stretch's average, the one way of reading it.
    pub fn flow(&self, frame: i32, next: i32, passage: i32) -> f64 {
        todo!()
    }

    /// A leaf's rotation some weight of the way from one kept state to the next: the two quaternions blended and made a unit again — what the compaction holds every dropped state to, so the one way of reading between states.
    /// C# defaults: leaf = 0.
    pub fn blend(&self, frame: i32, next: i32, weight: f64, leaf: i32) -> Quat {
        todo!()
    }

    /// The same blend, as four 64-bit numbers, w x y z.
    /// C# defaults: leaf = 0.
    pub fn blended(&self, frame: i32, next: i32, weight: f64, leaf: i32) -> Vec<f64> {
        todo!()
    }

    /// The sea up a leaf at a kept state.
    /// C# defaults: leaf = 0.
    pub fn sea_of(&self, frame: i32, leaf: i32) -> f64 {
        todo!()
    }

    /// A leaf's rotation at a kept state, nine numbers (Attitude).
    /// C# defaults: leaf = 0.
    pub fn rotation_of(&self, frame: i32, leaf: i32) -> Vec<f64> {
        todo!()
    }

    /// The place in Leaves of the leaf a piece is, or of the first leaf that broke from it: the leaf whose numbers it had while it stood.
    pub fn leaf_of(&self, piece: i32) -> i32 {
        todo!()
    }

    /// Where a piece runs along her, from then to; the whole ship's past both ends.
    pub fn span_of(&self, piece: i32) -> Vec2 {
        todo!()
    }

    /// The pieces she is in at a physics second, aft to fore: each piece standing that has broken from the piece before it by then and not itself broken.
    pub fn pieces_at(&self, seconds: f64) -> Vec<i32> {
        todo!()
    }

    /// The SHA-256 of every byte it is made of (DigestOf).
    pub fn digest(&mut self) -> String {
        todo!()
    }

    /// What travels: the header, then the pages in order.
    pub fn sections(&mut self) -> Vec<Vec<u8>> {
        todo!()
    }

    /// Every section behind its length, as four bytes, the low first.
    pub fn to_bytes(&mut self) -> Vec<u8> {
        todo!()
    }

    /// How many bytes ToBytes is.
    pub fn size(&mut self) -> i32 {
        todo!()
    }

    /// The digests the header claims for its pages, in order.
    pub fn claims(&self) -> &[Vec<u8>] {
        todo!()
    }

    /// Whether every page has come.
    pub fn is_whole(&self) -> bool {
        todo!()
    }

    /// Takes the next page of a timeline opened from its header: false, and nothing taken, when it is not the next page or not what the header claims.
    pub fn add_page(&mut self, bytes: &[u8]) -> bool {
        todo!()
    }

    /// The unit quaternion, w x y z, of a rotation — an Attitude, nine numbers row by row — from its largest diagonal, with square roots alone (D4).
    pub fn quaternion_of(r: &[f64]) -> Vec<f64> {
        todo!()
    }
}
