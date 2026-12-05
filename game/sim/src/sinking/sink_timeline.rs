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
//! Ported from the C# `Sinking/SinkTimeline.cs`.

use crate::match_config::sha256;
use crate::quat::Quat;
use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_bake::SinkBake;
use crate::sinking::sink_stepper::SinkStepper;
use crate::vec2::Vec2;
use std::collections::HashSet;
use std::sync::{Arc, OnceLock};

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
        Event {
            seconds: at,
            kind: event_kind,
            name: event_name.to_string(),
            heel_deg: heel,
            lasts: length,
            warned: at,
            along: Vec2::ZERO,
            piece: 0,
        }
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
    pub fn new(bake: &mut SinkBake, held: &[i64], level: f64, turn_deg: f64, air: f64) -> Self {
        let cells = bake.cells();
        let leaves_of = bake.leaves();
        let leaves = leaves_of.len() as i32;
        let true_seas = bake.seas();
        let true_heads = bake.heads();
        let true_pockets = bake.pockets();
        let leaf_cells: Vec<i32> = leaves_of.iter().map(|&leaf| bake.cells_of(leaf)).collect();
        let half = Attitude::sine_of_degrees(turn_deg * 0.25);
        let close = 1.0 - (2.0 * half * half);
        let rotations = bake.rotations();
        let first_cell = (1 + (leaves * SinkTimeline::POSE)) as usize;
        let cells_n = cells as usize;
        let width = first_cell + (cells_n * 3);
        let mut q = [0.0; 4];
        let states = bake.times().len();
        let mut fit = Fit {
            times: Vec::new(),
            true_seas,
            true_heads,
            true_pockets,
            true_turns: Vec::new(),
            seas: Vec::new(),
            heads: Vec::new(),
            pockets: Vec::new(),
            turns: Vec::new(),
            leaf_cells,
            cells,
            leaves,
            level,
            air,
            close,
        };
        for state in 0..states {
            let at = state * width;
            fit.times.push(seconds_of(held[at]));
            for leaf in 0..leaves as usize {
                let pose = at + 1 + (leaf * SinkTimeline::POSE as usize);
                fit.seas.push(held[pose] as f64 / SinkTimeline::PER_METRE);
                for (part, slot) in q.iter_mut().enumerate() {
                    *slot = held[pose + 1 + part] as f64 / SinkTimeline::PER_UNIT;
                }

                unit(&mut q);
                fit.turns.extend_from_slice(&q);
                let true_at = ((state * leaves as usize) + leaf) * 9;
                fit.true_turns.extend(SinkTimeline::quaternion_of(
                    &rotations[true_at..true_at + 9],
                ));
            }

            for cell in 0..cells_n {
                fit.heads
                    .push(held[at + first_cell + cell] as f64 / SinkTimeline::PER_METRE);
            }

            for cell in 0..cells_n {
                fit.pockets
                    .push(held[at + first_cell + cells_n + cell] as f64 / SinkTimeline::PER_METRE);
            }
        }

        fit
    }

    pub fn holds(&self, from: i32, to: i32) -> bool {
        let (from, to) = (from as usize, to as usize);
        let leaves = self.leaves as usize;
        let cells = self.cells as usize;
        let span = self.times[to] - self.times[from];
        let mut sea_offs = vec![0.0; leaves];
        for state in from + 1..to {
            let weight = if span > 0.0 {
                (self.times[state] - self.times[from]) / span
            } else {
                1.0
            };
            for (leaf, sea_off) in sea_offs.iter_mut().enumerate() {
                let a = (from * leaves) + leaf;
                let b = (to * leaves) + leaf;
                let here = (state * leaves) + leaf;
                let sea = self.seas[a] + ((self.seas[b] - self.seas[a]) * weight);
                if SimMath::abs(sea - self.true_seas[here]) > self.level {
                    return false;
                }

                let q = blended(&self.turns, a, &self.turns, b, weight);
                let mut dot = 0.0;
                for (part, value) in q.iter().enumerate() {
                    dot += value * self.true_turns[(here * 4) + part];
                }

                if SimMath::abs(dot) < self.close {
                    return false;
                }

                *sea_off = sea - self.true_seas[here];
            }

            let mut leaf_of = 0usize;
            let mut leaf_ends = self.leaf_cells[0] as usize;
            for cell in 0..cells {
                while cell >= leaf_ends {
                    leaf_of += 1;
                    leaf_ends += self.leaf_cells[leaf_of] as usize;
                }

                let sea_off = sea_offs[leaf_of];
                let a = self.heads[(from * cells) + cell];
                let mut off = a + ((self.heads[(to * cells) + cell] - a) * weight);
                off -= self.true_heads[(state * cells) + cell];

                // Up her, and in the world: her height in the sea moves the water with her.
                if SimMath::abs(off) > self.level || SimMath::abs(off - sea_off) > self.level {
                    return false;
                }

                let pocket = pocket_between(
                    self.pockets[(from * cells) + cell],
                    self.pockets[(to * cells) + cell],
                    weight,
                );
                let truth = self.true_pockets[(state * cells) + cell];
                if (pocket > 0.0) != (truth > 0.0) || SimMath::abs(pocket - truth) > self.air {
                    return false;
                }
            }
        }

        true
    }
}

/// Integers as zigzag varints, any 64-bit one, the small ones in a byte.
#[derive(Clone, Debug, Default)]
struct Writer {
    pub bytes: Vec<u8>,
}

impl Writer {
    pub fn integer(&mut self, value: i64) {
        let mut zigzag = value.wrapping_shl(1) ^ (value >> 63);
        loop {
            let low = zigzag & 0x7F;
            zigzag = (zigzag >> 7) & 0x01FF_FFFF_FFFF_FFFF;
            if zigzag == 0 {
                self.bytes.push(low as u8);
                return;
            }

            self.bytes.push((low | 0x80) as u8);
        }
    }

    pub fn raw(&mut self, more: &[u8]) {
        self.bytes.extend_from_slice(more);
    }

    pub fn text(&mut self, value: &str) {
        let utf8 = value.as_bytes();
        self.integer(utf8.len() as i64);
        self.bytes.extend_from_slice(utf8);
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
        Reader {
            ok: !read.is_empty(),
            bytes: read.to_vec(),
            at: 0,
        }
    }

    pub fn integer(&mut self) -> i64 {
        let mut zigzag: i64 = 0;
        let mut shift = 0u32;
        while shift < 64 {
            if self.at as usize >= self.bytes.len() {
                self.ok = false;
                return 0;
            }

            let next = self.bytes[self.at as usize] as i64;
            self.at += 1;
            zigzag |= (next & 0x7F).wrapping_shl(shift);
            if (next & 0x80) == 0 {
                break;
            }

            shift += 7;
        }

        ((zigzag >> 1) & 0x7FFF_FFFF_FFFF_FFFF) ^ (zigzag & 1).wrapping_neg()
    }

    /// A length: one past MostBytes, or negative, breaks it.
    pub fn count(&mut self) -> i32 {
        let value = self.integer();
        if value < 0 || value > SinkTimeline::MOST_BYTES as i64 {
            self.ok = false;
            return 0;
        }

        value as i32
    }

    pub fn bytes(&mut self, length_of: i32) -> Vec<u8> {
        if self.at as usize + length_of as usize > self.bytes.len() {
            self.ok = false;
            return Vec::new();
        }

        self.at += length_of;
        self.bytes[(self.at - length_of) as usize..self.at as usize].to_vec()
    }

    pub fn text(&mut self) -> String {
        let count = self.count();
        String::from_utf8_lossy(&self.bytes(count)).into_owned()
    }

    pub fn finished(&self) -> bool {
        self.ok && self.at as usize == self.bytes.len()
    }
}

/// The baked sinking (§5b.4, D7): what SinkBake made of the stepper's run from the hit to the end — states where the sinking needs them, each its physics second, and per piece of her hull that never broke (a leaf) where the sea stands up it and its attitude, then the head of every leaf's every cell's water, the pressure of every cell's pocket and what lights every cell, and how fast water passed each opening getting there; and every event at its exact second; where along her each piece runs, what it broke from and when; and the worst her bending came to. Kept compact, as integers in pages behind a header (D11); Digest() pins every byte.
///
/// Its sections, worked out on first asking for a timeline made here (C#'s `_sections`), sit
/// in a `OnceLock` so a shared timeline (`Arc<SinkTimeline>`) answers its digest through
/// `&self`; a timeline opened from bytes keeps the sections it was handed in `sections`.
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
    /// The openings the whole ship's stepper moves water through, by name, in its order; and per state kept, per one, the m³ a second that passed it either way since the state kept before (Flow, SinkBake.Passed).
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
    /// The sections of a timeline opened from bytes: its header and the pages that came.
    sections: Vec<Vec<u8>>,
    /// The sections of a timeline made here, laid out on first asking.
    made_sections: OnceLock<Vec<Vec<u8>>>,
    /// A timeline whose pages are coming: each page's digest as its header claims it.
    claims: Vec<Vec<u8>>,
}

impl Default for SinkTimeline {
    /// The C# field initializers.
    fn default() -> Self {
        SinkTimeline {
            cells: 0,
            spans: Vec::new(),
            parents: vec![-1],
            born: vec![0.0],
            leaves: vec![0],
            leaf_cells: Vec::new(),
            times: Vec::new(),
            seas: Vec::new(),
            rotations: Vec::new(),
            heads: Vec::new(),
            pockets: Vec::new(),
            lits: Vec::new(),
            passages: Vec::new(),
            flows: Vec::new(),
            events: Vec::new(),
            bending: 0.0,
            bending_x: 0.0,
            end: TimelineEnd::Capped,
            gone_at: -1.0,
            rest: 0.0,
            steps: 0,
            states: 0,
            sunk: Vec::new(),
            origin: Vec::new(),
            quaternions: Vec::new(),
            held: Vec::new(),
            length: 0.0,
            total: 0,
            sections: Vec::new(),
            made_sections: OnceLock::new(),
            claims: Vec::new(),
        }
    }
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
    pub fn bake(stepper: Shared<SinkStepper>, sea: &Arc<SeaPhysics>, cap: f64) -> SinkTimeline {
        let mut bake = SinkBake::new(stepper, Arc::clone(sea), cap, None);
        Arc::unwrap_or_clone(bake.timeline())
    }

    /// The timeline a bake made, a state dropped where its neighbours reproduce it within so many metres of level, degrees of turn and metres of a pocket's pressure — none dropped at 0.
    pub fn made(bake: &mut SinkBake, level: f64, turn_deg: f64, air: f64) -> SinkTimeline {
        let mut timeline = SinkTimeline {
            cells: bake.cells(),
            events: bake.events(),
            end: bake.end(),
            ..Default::default()
        };
        timeline.gone_at = if bake.gone_at() >= 0.0 {
            seconds_of(microseconds(bake.gone_at()))
        } else {
            -1.0
        };
        timeline.rest =
            SimMath::round_to_long(bake.rest() * Self::PER_METRE) as f64 / Self::PER_METRE;
        timeline.steps = bake.steps();
        timeline.states = bake.times().len() as i32;
        timeline.bending =
            SimMath::round_to_long(bake.bending() * Self::PER_UNIT) as f64 / Self::PER_UNIT;
        timeline.bending_x =
            SimMath::round_to_long(bake.bending_x() * Self::PER_METRE) as f64 / Self::PER_METRE;
        let sunk_at = sunk_of(bake.times(), &bake.water_held, bake.gone_at());
        timeline.sunk = sunk_at
            .iter()
            .map(|&second| seconds_of(microseconds(second)))
            .collect();
        let spans_of = bake.spans();
        timeline.spans = spans_of
            .iter()
            .skip(2)
            .map(|&span| SimMath::round_to_long(span * Self::PER_METRE) as f64 / Self::PER_METRE)
            .collect();
        timeline.parents = bake.parents().to_vec();
        timeline.born = bake
            .born()
            .iter()
            .map(|&second| seconds_of(microseconds(second)))
            .collect();
        timeline.leaves = bake.leaves();
        timeline.leaf_cells = timeline
            .leaves
            .iter()
            .map(|&leaf| bake.cells_of(leaf))
            .collect();

        // Every number as its integers say it, so the timeline baked here and the one a
        // client reads back from its bytes are one (D11).
        for happened in &mut timeline.events {
            happened.seconds = seconds_of(microseconds(happened.seconds));
            happened.warned = seconds_of(microseconds(happened.warned));
            happened.lasts = seconds_of(microseconds(happened.lasts));
            happened.heel_deg = SimMath::round_to_long(happened.heel_deg * Self::PER_DEGREE) as f64
                / Self::PER_DEGREE;
            happened.along = Vec2::new(
                SimMath::round_to_long(happened.along.x * Self::PER_UNIT) as f64 / Self::PER_UNIT,
                SimMath::round_to_long(happened.along.y * Self::PER_UNIT) as f64 / Self::PER_UNIT,
            );
        }

        timeline.passages = bake.passages.clone();
        let held = held_states(bake);
        let kept = kept(bake, &held, &timeline.events, level, turn_deg, air);
        let width = (timeline.width() - timeline.passages.len() as i32) as usize;
        let times = bake.times().to_vec();
        let count_of = timeline.passages.len();
        for at in 0..kept.len() {
            let state = kept[at] as usize;
            for column in 0..width {
                timeline.held.push(held[(state * width) + column]);
            }

            // Each passage's flow, on average since the state kept before.
            let from = kept[if at > 0 { at - 1 } else { 0 }] as usize;
            let span = times[state] - times[from];
            for passage in 0..count_of {
                let mut volume = 0.0;
                for step in from + 1..state + 1 {
                    volume += bake.passed[(step * count_of) + passage];
                }

                timeline.held.push(if span > 0.0 {
                    SimMath::round_to_long(volume / span * Self::PER_FLOW)
                } else {
                    0
                });
            }
        }

        timeline.total = kept.len() as i32;
        timeline.length = seconds_of(held[((held.len() / width) - 1) * width]);
        timeline.decode(0);
        timeline
    }

    /// A timeline from its bytes (ToBytes), or `None` when they are not one whole.
    pub fn from_bytes(bytes: &[u8]) -> Option<SinkTimeline> {
        let sections = split(bytes);
        if sections.is_empty() {
            return None;
        }

        let mut timeline = Self::opened(&sections[0])?;
        if timeline.claims.len() != sections.len() - 1 {
            return None;
        }

        for page in &sections[1..] {
            if !timeline.add_page(page) {
                return None;
            }
        }

        Some(timeline)
    }

    /// A timeline from its header alone (Sections()[0]), its pages to come (AddPage); `None` when it is not one — among its pieces past the whole ship, each break's two after the piece it broke, and no piece broken twice.
    pub fn opened(header: &[u8]) -> Option<SinkTimeline> {
        let mut reader = Reader::new(&unpacked(header));
        let mut timeline = SinkTimeline::default();
        if reader.integer() != Self::FORMAT as i64 {
            return None;
        }

        timeline.cells = reader.count();
        let end_of = reader.integer();
        let gone = reader.integer();
        timeline.gone_at = if gone >= 0 { seconds_of(gone) } else { -1.0 };
        timeline.rest = reader.integer() as f64 / Self::PER_METRE;
        timeline.steps = reader.integer() as i32;
        timeline.states = reader.integer() as i32;
        timeline.length = seconds_of(reader.integer());
        timeline.total = reader.integer() as i32;
        timeline.bending = reader.integer() as f64 / Self::PER_UNIT;
        timeline.bending_x = reader.integer() as f64 / Self::PER_METRE;
        let sunk_count = reader.count();
        timeline.sunk = (0..sunk_count)
            .map(|_| seconds_of(reader.integer()))
            .collect();
        let pieces = reader.count();
        let mut spans = Vec::new();
        let mut parents = vec![-1];
        let mut born = vec![0.0];
        for piece in 1..pieces {
            spans.push(reader.integer() as f64 / Self::PER_METRE);
            spans.push(reader.integer() as f64 / Self::PER_METRE);
            let parent = reader.integer();
            if parent < 0 || parent >= piece as i64 {
                return None;
            }

            parents.push(parent as i32);
            born.push(seconds_of(reader.integer()));
        }

        let mut piece = 1;
        while piece < pieces {
            let parent = parents[piece as usize];
            if piece + 1 >= pieces || parents[piece as usize + 1] != parent {
                return None;
            }

            let times = parents.iter().filter(|&&other| other == parent).count();
            if times != 2 {
                return None;
            }

            piece += 2;
        }

        timeline.spans = spans;
        timeline.parents = parents;
        timeline.born = born;
        timeline.leaves = timeline.find_leaves();
        let mut leaf_total = 0;
        timeline.leaf_cells = Vec::with_capacity(timeline.leaves.len());
        for _ in 0..timeline.leaves.len() {
            let count = reader.count();
            timeline.leaf_cells.push(count);
            leaf_total += count;
        }

        if leaf_total != timeline.cells {
            return None;
        }

        let origin_count = reader.count();
        timeline.origin = (0..origin_count).map(|_| reader.integer()).collect();
        let passage_count = reader.count();
        for _ in 0..passage_count {
            let named = reader.text();
            timeline.passages.push(named);
        }

        let mut names = Vec::new();
        let name_count = reader.count();
        for _ in 0..name_count {
            names.push(reader.text());
        }

        let mut at: i64 = 0;
        let event_count = reader.count();
        for _ in 0..event_count {
            at = at.wrapping_add(reader.integer());
            let kind = reader.integer();
            let named = reader.integer();
            if kind < 0
                || kind >= Self::KIND_COUNT as i64
                || named < 0
                || named >= names.len() as i64
            {
                return None;
            }

            let mut happened = Event::new(
                seconds_of(at),
                EventKind::from_i32(kind as i32).expect("a kind in range"),
                &names[named as usize],
                0.0,
                0.0,
            );
            happened.warned = seconds_of(at.wrapping_sub(reader.integer()));
            happened.heel_deg = reader.integer() as f64 / Self::PER_DEGREE;
            happened.lasts = seconds_of(reader.integer());
            let along_x = reader.integer() as f64 / Self::PER_UNIT;
            happened.along = Vec2::new(along_x, reader.integer() as f64 / Self::PER_UNIT);
            let piece = reader.integer();
            if piece < 0 || piece >= pieces as i64 {
                return None;
            }

            happened.piece = piece as i32;
            timeline.events.push(happened);
        }

        let page_count = reader.count();
        for _ in 0..page_count {
            let claim = reader.bytes(32);
            timeline.claims.push(claim);
        }

        timeline.sections.push(header.to_vec());
        if !reader.finished() || end_of < 0 || end_of >= Self::END_COUNT as i64 {
            return None;
        }

        timeline.end = TimelineEnd::from_i32(end_of as i32).expect("an end in range");
        Some(timeline)
    }

    /// The digest of a timeline's sections: SHA-256 of its header, then of each page's own SHA-256 — so a byte changed anywhere changes it, and a client holding the header checks each page as it comes against the digest the header claims for it.
    pub fn digest_of(sections: &[Vec<u8>]) -> String {
        if sections.is_empty() {
            return String::new();
        }

        let mut hashed = sections[0].clone();
        for page in &sections[1..] {
            hashed.extend_from_slice(&sha256(page));
        }

        hex(&sha256(&hashed))
    }

    /// The digest a header — a timeline's first section — claims for its timeline: of the header, then of the digests it claims for its pages; "" when it is no header. A client holding only the header checks it against the digest it was given.
    pub fn digest_claimed(header: &[u8]) -> String {
        let Some(timeline) = Self::opened(header) else {
            return String::new();
        };

        let mut hashed = header.to_vec();
        for claim in &timeline.claims {
            hashed.extend_from_slice(claim);
        }

        hex(&sha256(&hashed))
    }

    /// The digest of some bytes as ToBytes lays a timeline out; of the bytes as they are, where they cannot be cut into its sections.
    pub fn digest_of_bytes(bytes: &[u8]) -> String {
        let sections = split(bytes);
        if sections.is_empty() {
            return hex(&sha256(bytes));
        }

        Self::digest_of(&sections)
    }

    /// The physics second she first holds a share of her water (Sunk) — rounded to its SunkSteps-th — or -1 for never.
    pub fn sunk_at(&self, share: f64) -> f64 {
        let step = SimMath::clamp_i32(
            SimMath::round_to_int(share * Self::SUNK_STEPS as f64) - 1,
            0,
            Self::SUNK_STEPS - 1,
        );
        if (step as usize) < self.sunk.len() {
            self.sunk[step as usize]
        } else {
            -1.0
        }
    }

    /// How many states it keeps, the hit's first — those that came, of one still coming.
    pub fn count(&self) -> i32 {
        self.times.len() as i32
    }

    /// How many it keeps in all, when every page has come.
    pub fn total(&self) -> i32 {
        self.total
    }

    /// The physics seconds it runs for.
    pub fn length(&self) -> f64 {
        self.length
    }

    /// The last kept state at or before some seconds of physics.
    pub fn frame_at(&self, seconds: f64) -> i32 {
        let mut low = 0usize;
        let mut high = self.times.len() - 1;
        if seconds >= self.times[high] {
            return high as i32;
        }

        while high - low > 1 {
            let middle = (low + high) >> 1;
            if self.times[middle] <= seconds {
                low = middle;
            } else {
                high = middle;
            }
        }

        low as i32
    }

    /// Whether she was wholly under before it ended.
    pub fn is_gone(&self) -> bool {
        self.end == TimelineEnd::Gone
    }

    /// What lights a cell at a kept state (ShipPower.Power): it changes only at a state kept for it — the step's end a cell's short falls in, or an event's — so a state's holds until the next's.
    pub fn lit(&self, frame: i32, cell: i32) -> i32 {
        self.lits[((frame * self.cells) + cell) as usize] as i32
    }

    /// A cell's pocket's pressure some weight of the way from one kept state to the next: carried between them where both hold one, else as the first has it — a pocket comes or goes at a state kept: the one way of reading it between states.
    pub fn pocket(&self, frame: i32, next: i32, weight: f64, cell: i32) -> f64 {
        pocket_between(
            self.pockets[((frame * self.cells) + cell) as usize],
            self.pockets[((next * self.cells) + cell) as usize],
            weight,
        )
    }

    /// The m³ a second passing a passage either way from one kept state to the next: the stretch's average, the one way of reading it.
    pub fn flow(&self, frame: i32, next: i32, passage: i32) -> f64 {
        let count_of = self.passages.len() as i32;
        if count_of == 0 {
            return 0.0;
        }

        self.flows[((SimMath::max_i32(frame, next) * count_of) + passage) as usize]
    }

    /// A leaf's rotation some weight of the way from one kept state to the next: the two quaternions blended and made a unit again — what the compaction holds every dropped state to, so the one way of reading between states.
    /// C# defaults: leaf = 0.
    pub fn blend(&self, frame: i32, next: i32, weight: f64, leaf: i32) -> Quat {
        let q = self.blended(frame, next, weight, leaf);
        Quat::new(q[1], q[2], q[3], q[0])
    }

    /// The same blend, as four 64-bit numbers, w x y z.
    /// C# defaults: leaf = 0.
    pub fn blended(&self, frame: i32, next: i32, weight: f64, leaf: i32) -> Vec<f64> {
        let count = self.leaves.len() as i32;
        blended(
            &self.quaternions,
            ((frame * count) + leaf) as usize,
            &self.quaternions,
            ((next * count) + leaf) as usize,
            weight,
        )
        .to_vec()
    }

    /// The sea up a leaf at a kept state.
    /// C# defaults: leaf = 0.
    pub fn sea_of(&self, frame: i32, leaf: i32) -> f64 {
        self.seas[((frame * self.leaves.len() as i32) + leaf) as usize]
    }

    /// A leaf's rotation at a kept state, nine numbers (Attitude).
    /// C# defaults: leaf = 0.
    pub fn rotation_of(&self, frame: i32, leaf: i32) -> Vec<f64> {
        let at = (((frame * self.leaves.len() as i32) + leaf) * 9) as usize;
        self.rotations[at..at + 9].to_vec()
    }

    /// The place in Leaves of the leaf a piece is, or of the first leaf that broke from it: the leaf whose numbers it had while it stood.
    pub fn leaf_of(&self, piece: i32) -> i32 {
        let mut at = piece;
        while !self.leaves.contains(&at) {
            at = index_of(&self.parents, at);
        }

        index_of(&self.leaves, at)
    }

    /// Where a piece runs along her, from then to; the whole ship's past both ends.
    pub fn span_of(&self, piece: i32) -> Vec2 {
        if piece == 0 {
            return Vec2::new(f64::NEG_INFINITY, f64::INFINITY);
        }

        let at = ((piece - 1) * 2) as usize;
        Vec2::new(self.spans[at], self.spans[at + 1])
    }

    /// The pieces she is in at a physics second, aft to fore: each piece standing that has broken from the piece before it by then and not itself broken.
    pub fn pieces_at(&self, seconds: f64) -> Vec<i32> {
        let mut found = vec![0];
        for piece in 1..self.parents.len() {
            if self.born[piece] > seconds {
                continue;
            }

            if let Some(parent) = found.iter().position(|&one| one == self.parents[piece]) {
                found.remove(parent);
                found.insert(parent, piece as i32 + 1);
                found.insert(parent, piece as i32);
            }
        }

        found
    }

    /// The pieces that never broke, in order: every one no piece broke from.
    fn find_leaves(&self) -> Vec<i32> {
        (0..self.parents.len() as i32)
            .filter(|piece| !self.parents.contains(piece))
            .collect()
    }

    /// The SHA-256 of every byte it is made of (DigestOf).
    pub fn digest(&self) -> String {
        Self::digest_of(&self.sections())
    }

    /// What travels: the header, then the pages in order.
    pub fn sections(&self) -> Vec<Vec<u8>> {
        if !self.sections.is_empty() {
            return self.sections.clone();
        }

        self.made_sections
            .get_or_init(|| {
                let page_count = SimMath::ceil_to_int(self.total as f64 / Self::PAGE_STATES as f64);
                let pages: Vec<Vec<u8>> =
                    (0..page_count).map(|page| self.page_bytes(page)).collect();
                let mut made = vec![self.header_bytes(&pages)];
                made.extend(pages);
                made
            })
            .clone()
    }

    /// Every section behind its length, as four bytes, the low first.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for section in self.sections() {
            append_u32(&mut bytes, section.len() as u32);
            bytes.extend_from_slice(&section);
        }

        bytes
    }

    /// How many bytes ToBytes is.
    pub fn size(&self) -> i32 {
        self.sections()
            .iter()
            .map(|section| 4 + section.len() as i32)
            .sum()
    }

    /// The digests the header claims for its pages, in order.
    pub fn claims(&self) -> &[Vec<u8>] {
        &self.claims
    }

    /// Whether every page has come.
    pub fn is_whole(&self) -> bool {
        self.count() == self.total
    }

    /// Takes the next page of a timeline opened from its header: false, and nothing taken, when it is not the next page or not what the header claims.
    pub fn add_page(&mut self, bytes: &[u8]) -> bool {
        if self.sections.is_empty() {
            return false;
        }

        let page = self.sections.len() - 1;
        if page >= self.claims.len() || sha256(bytes)[..] != self.claims[page][..] {
            return false;
        }

        let mut reader = Reader::new(&unpacked(bytes));
        if reader.integer() != page as i64 {
            return false;
        }

        let count_in = reader.count() as usize;
        let width = self.width() as usize;
        let mut values = vec![0i64; count_in * width];
        for column in 0..width {
            let mut value: i64 = 0;
            for state in 0..count_in {
                value = value.wrapping_add(reader.integer());
                values[(state * width) + column] = value;
            }
        }

        if !reader.finished() || self.count() as usize + count_in > self.total as usize {
            return false;
        }

        let from = self.count();
        self.held.extend(values);
        self.decode(from);
        self.sections.push(bytes.to_vec());
        true
    }

    fn width(&self) -> i32 {
        1 + (self.leaves.len() as i32 * Self::POSE) + (self.cells * 3) + self.passages.len() as i32
    }

    /// Fills the readable numbers from the integers, from a state on.
    fn decode(&mut self, from: i32) {
        let width = self.width() as usize;
        let leaves = self.leaves.len();
        let cells = self.cells as usize;
        let first_cell = 1 + (leaves * Self::POSE as usize);
        let mut q = [0.0; 4];
        for state in from as usize..self.held.len() / width {
            let at = state * width;
            self.times.push(seconds_of(self.held[at]));
            for leaf in 0..leaves {
                let pose = at + 1 + (leaf * Self::POSE as usize);
                self.seas.push(self.held[pose] as f64 / Self::PER_METRE);
                for (part, slot) in q.iter_mut().enumerate() {
                    *slot = self.held[pose + 1 + part] as f64 / Self::PER_UNIT;
                }

                unit(&mut q);
                self.quaternions.extend_from_slice(&q);
                self.rotations.extend_from_slice(&rotation(&q));
            }

            for cell in 0..cells {
                self.heads
                    .push(self.held[at + first_cell + cell] as f64 / Self::PER_METRE);
            }

            for cell in 0..cells {
                self.pockets
                    .push(self.held[at + first_cell + cells + cell] as f64 / Self::PER_METRE);
            }

            for cell in 0..cells {
                self.lits
                    .push(self.held[at + first_cell + (cells * 2) + cell] as u8);
            }

            for passage in 0..self.passages.len() {
                self.flows.push(
                    self.held[at + first_cell + (cells * 3) + passage] as f64 / Self::PER_FLOW,
                );
            }
        }
    }

    fn header_bytes(&self, pages: &[Vec<u8>]) -> Vec<u8> {
        let mut writer = Writer::default();
        writer.integer(Self::FORMAT as i64);
        writer.integer(self.cells as i64);
        writer.integer(self.end as i64);
        writer.integer(if self.gone_at >= 0.0 {
            microseconds(self.gone_at)
        } else {
            -1
        });
        writer.integer(SimMath::round_to_long(self.rest * Self::PER_METRE));
        writer.integer(self.steps as i64);
        writer.integer(self.states as i64);
        writer.integer(microseconds(self.length));
        writer.integer(self.total as i64);
        writer.integer(SimMath::round_to_long(self.bending * Self::PER_UNIT));
        writer.integer(SimMath::round_to_long(self.bending_x * Self::PER_METRE));
        writer.integer(self.sunk.len() as i64);
        for &second in &self.sunk {
            writer.integer(microseconds(second));
        }

        writer.integer(self.parents.len() as i64);
        for piece in 1..self.parents.len() {
            writer.integer(SimMath::round_to_long(
                self.spans[(piece - 1) * 2] * Self::PER_METRE,
            ));
            writer.integer(SimMath::round_to_long(
                self.spans[((piece - 1) * 2) + 1] * Self::PER_METRE,
            ));
            writer.integer(self.parents[piece] as i64);
            writer.integer(microseconds(self.born[piece]));
        }

        for &count_of in &self.leaf_cells {
            writer.integer(count_of as i64);
        }

        writer.integer(self.origin.len() as i64);
        for &value in &self.origin {
            writer.integer(value);
        }

        writer.integer(self.passages.len() as i64);
        for named in &self.passages {
            writer.text(named);
        }

        let mut names: Vec<&str> = Vec::new();
        for happened in &self.events {
            if !names.contains(&happened.name.as_str()) {
                names.push(&happened.name);
            }
        }

        writer.integer(names.len() as i64);
        for named in &names {
            writer.text(named);
        }

        writer.integer(self.events.len() as i64);
        let mut at: i64 = 0;
        for happened in &self.events {
            let seconds = microseconds(happened.seconds);
            writer.integer(seconds.wrapping_sub(at));
            at = seconds;
            writer.integer(happened.kind as i64);
            let named = names
                .iter()
                .position(|&name| name == happened.name)
                .expect("a name listed") as i64;
            writer.integer(named);
            writer.integer(seconds.wrapping_sub(microseconds(happened.warned)));
            writer.integer(SimMath::round_to_long(happened.heel_deg * Self::PER_DEGREE));
            writer.integer(microseconds(happened.lasts));
            writer.integer(SimMath::round_to_long(happened.along.x * Self::PER_UNIT));
            writer.integer(SimMath::round_to_long(happened.along.y * Self::PER_UNIT));
            writer.integer(happened.piece as i64);
        }

        writer.integer(pages.len() as i64);
        for page in pages {
            writer.raw(&sha256(page));
        }

        packed(&writer.bytes)
    }

    fn page_bytes(&self, page: i32) -> Vec<u8> {
        let width = self.width() as usize;
        let first = (page * Self::PAGE_STATES) as usize;
        let last = SimMath::min_i32((page + 1) * Self::PAGE_STATES, self.total) as usize;
        let mut writer = Writer::default();
        writer.integer(page as i64);
        writer.integer((last - first) as i64);
        for column in 0..width {
            let mut before: i64 = 0;
            for state in first..last {
                let value = self.held[(state * width) + column];
                writer.integer(value.wrapping_sub(before));
                before = value;
            }
        }

        packed(&writer.bytes)
    }

    /// The unit quaternion, w x y z, of a rotation — an Attitude, nine numbers row by row — from its largest diagonal, with square roots alone (D4).
    pub fn quaternion_of(r: &[f64]) -> Vec<f64> {
        let trace = r[0] + r[4] + r[8];
        let mut q;
        if trace > 0.0 {
            let s = SimMath::sqrt(trace + 1.0) * 2.0;
            q = [
                s / 4.0,
                (r[7] - r[5]) / s,
                (r[2] - r[6]) / s,
                (r[3] - r[1]) / s,
            ];
        } else if r[0] > r[4] && r[0] > r[8] {
            let s = SimMath::sqrt(1.0 + r[0] - r[4] - r[8]) * 2.0;
            q = [
                (r[7] - r[5]) / s,
                s / 4.0,
                (r[1] + r[3]) / s,
                (r[2] + r[6]) / s,
            ];
        } else if r[4] > r[8] {
            let s = SimMath::sqrt(1.0 + r[4] - r[0] - r[8]) * 2.0;
            q = [
                (r[2] - r[6]) / s,
                (r[1] + r[3]) / s,
                s / 4.0,
                (r[5] + r[7]) / s,
            ];
        } else {
            let s = SimMath::sqrt(1.0 + r[8] - r[0] - r[4]) * 2.0;
            q = [
                (r[3] - r[1]) / s,
                (r[2] + r[6]) / s,
                (r[5] + r[7]) / s,
                s / 4.0,
            ];
        }

        unit(&mut q);
        q.to_vec()
    }
}

/// The second of some times she first holds each SunkSteps-th of the most of held, her water in m³ at each of them (Sunk), by the second she is gone — her cells fill on as she goes down, past what sank her — or by the end, when she never goes: empty for none.
fn sunk_of(times: &[f64], held: &[f64], gone_at: f64) -> Vec<f64> {
    let mut most = 0.0;
    for state in 0..times.len() {
        if gone_at >= 0.0 && times[state] > gone_at {
            break;
        }

        most = SimMath::max(most, held[state]);
    }

    if most <= 0.0 {
        return Vec::new();
    }

    let steps = SinkTimeline::SUNK_STEPS;
    let mut found = vec![0.0; steps as usize];
    let mut at = 0usize;
    for step in 0..steps {
        let share = most * ((step as f64 + 1.0) / steps as f64);
        while held[at] < share {
            at += 1;
        }

        found[step as usize] = times[at];
    }

    found
}

/// Every state of a bake as the integers it is kept as, each leaf's quaternion turned the same way round as its one before it.
fn held_states(bake: &mut SinkBake) -> Vec<i64> {
    let mut held = Vec::new();
    let times = bake.times().to_vec();
    let seas = bake.seas();
    let rotations = bake.rotations();
    let all_heads = bake.heads();
    let all_pockets = bake.pockets();
    let all_lits = bake.lits();
    let cells_in = bake.cells() as usize;
    let count = bake.leaves().len();
    let mut befores = vec![[1.0, 0.0, 0.0, 0.0]; count];
    for state in 0..times.len() {
        held.push(microseconds(times[state]));
        for (leaf, before) in befores.iter_mut().enumerate() {
            let at = (state * count) + leaf;
            held.push(SimMath::round_to_long(seas[at] * SinkTimeline::PER_METRE));
            let mut q = SinkTimeline::quaternion_of(&rotations[at * 9..at * 9 + 9]);
            if (q[0] * before[0]) + (q[1] * before[1]) + (q[2] * before[2]) + (q[3] * before[3])
                < 0.0
            {
                for part in q.iter_mut() {
                    *part = -*part;
                }
            }

            *before = [q[0], q[1], q[2], q[3]];
            for part in &q {
                held.push(SimMath::round_to_long(part * SinkTimeline::PER_UNIT));
            }
        }

        for cell in 0..cells_in {
            held.push(SimMath::round_to_long(
                all_heads[(state * cells_in) + cell] * SinkTimeline::PER_METRE,
            ));
        }

        for cell in 0..cells_in {
            held.push(SimMath::round_to_long(
                all_pockets[(state * cells_in) + cell] * SinkTimeline::PER_METRE,
            ));
        }

        for cell in 0..cells_in {
            held.push(all_lits[(state * cells_in) + cell] as i64);
        }
    }

    held
}

/// The states of a bake to keep, in order: the first, the last, every one an event happens at or what lights a cell changes at — a short falls inside its step (#112), so the state ending it is kept for it — and in between as few as reproduce the rest — each dropped state's sea, and each cell's water both up her and against the sea, within some metres of level, its rotation within some degrees, and each cell's pocket — held or not as it is — within some metres of air, of its kept neighbours' held values read between them. Each stretch runs as far as it holds: doubled while it does, then halved back to the last that did.
fn kept(
    bake: &mut SinkBake,
    held: &[i64],
    kept_events: &[Event],
    level: f64,
    turn_deg: f64,
    air: f64,
) -> Vec<i32> {
    let count_of = bake.times().len();
    let mut pinned = vec![0u8; count_of];
    pinned[0] = 1;
    pinned[count_of - 1] = 1;
    let at_event: HashSet<i64> = kept_events
        .iter()
        .map(|happened| microseconds(happened.seconds))
        .collect();
    let cells = bake.cells() as usize;
    let width = 1 + (bake.leaves().len() * SinkTimeline::POSE as usize) + (cells * 3);
    let lit_from = width - cells;
    for state in 0..count_of {
        if at_event.contains(&held[state * width]) {
            pinned[state] = 1;
        } else if state > 0 {
            for cell in 0..cells {
                if held[(state * width) + lit_from + cell] != held[(state * width) - cells + cell] {
                    pinned[state] = 1;
                    break;
                }
            }
        }
    }

    let fit = Fit::new(bake, held, level, turn_deg, air);
    let mut kept = vec![0];
    let mut from = 0i32;
    while from < count_of as i32 - 1 {
        let mut limit = from + 1;
        while pinned[limit as usize] == 0 {
            limit += 1;
        }

        let mut good = from + 1;
        let mut probe = from + 2;
        while probe <= limit && fit.holds(from, probe) {
            good = probe;
            probe = from + ((probe - from) * 2);
        }

        let mut bad = SimMath::min_i32(probe, limit + 1);
        while bad - good > 1 {
            let middle = (good + bad) >> 1;
            if fit.holds(from, middle) {
                good = middle;
            } else {
                bad = middle;
            }
        }

        kept.push(good);
        from = good;
    }

    kept
}

/// A pocket's pressure some weight of the way from one to another, as Pocket() reads it.
fn pocket_between(from: f64, to: f64, weight: f64) -> f64 {
    if from > 0.0 && to > 0.0 {
        return from + ((to - from) * weight);
    }

    from
}

/// A quaternion of a first list blended some weight of the way to a quaternion of a second, made a unit: w x y z.
fn blended(first: &[f64], frame: usize, second: &[f64], next: usize, weight: f64) -> [f64; 4] {
    let mut q = [0.0; 4];
    for (part, slot) in q.iter_mut().enumerate() {
        let a = first[(frame * 4) + part];
        *slot = a + ((second[(next * 4) + part] - a) * weight);
    }

    unit(&mut q);
    q
}

fn unit(q: &mut [f64; 4]) {
    let length = SimMath::sqrt((q[0] * q[0]) + (q[1] * q[1]) + (q[2] * q[2]) + (q[3] * q[3]));
    for part in q.iter_mut() {
        *part /= length;
    }
}

/// The rotation, nine numbers row by row, of a unit quaternion, w x y z.
fn rotation(q: &[f64; 4]) -> [f64; 9] {
    let (w, x, y, z) = (q[0], q[1], q[2], q[3]);
    [
        1.0 - (2.0 * ((y * y) + (z * z))),
        2.0 * ((x * y) - (w * z)),
        2.0 * ((x * z) + (w * y)),
        2.0 * ((x * y) + (w * z)),
        1.0 - (2.0 * ((x * x) + (z * z))),
        2.0 * ((y * z) - (w * x)),
        2.0 * ((x * z) - (w * y)),
        2.0 * ((y * z) + (w * x)),
        1.0 - (2.0 * ((x * x) + (y * y))),
    ]
}

/// C#'s `Array.IndexOf`: the first place a value stands, or -1.
fn index_of(values: &[i32], value: i32) -> i32 {
    values
        .iter()
        .position(|&one| one == value)
        .map_or(-1, |at| at as i32)
}

fn microseconds(seconds: f64) -> i64 {
    SimMath::round_to_long(seconds * SinkTimeline::PER_SECOND)
}

fn seconds_of(microseconds: i64) -> f64 {
    microseconds as f64 / SinkTimeline::PER_SECOND
}

/// Bytes as lower-case hexadecimal, two digits each: Godot's hex_encode.
fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for &value in bytes {
        text.push(DIGITS[(value >> 4) as usize] as char);
        text.push(DIGITS[(value & 0x0F) as usize] as char);
    }

    text
}

fn append_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn decode_u32(bytes: &[u8], at: usize) -> i64 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as i64
}

/// Bytes behind their own length, four bytes, the low first. Not compressed: see the module's note.
fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut made = Vec::with_capacity(bytes.len() + 4);
    append_u32(&mut made, bytes.len() as u32);
    made.extend_from_slice(bytes);
    made
}

/// What a packed section holds; empty when it holds nothing it could.
fn unpacked(packed: &[u8]) -> Vec<u8> {
    if packed.len() < 4 {
        return Vec::new();
    }

    let size_of = decode_u32(packed, 0);
    if size_of > SinkTimeline::MOST_BYTES as i64 || packed.len() as i64 - 4 != size_of {
        return Vec::new();
    }

    packed[4..].to_vec()
}

/// Bytes cut into the sections ToBytes laid out; empty when they do not cut.
fn split(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut sections = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        if at + 4 > bytes.len() {
            return Vec::new();
        }

        let size_of = decode_u32(bytes, at) as usize;
        if at + 4 + size_of > bytes.len() {
            return Vec::new();
        }

        sections.push(bytes[at + 4..at + 4 + size_of].to_vec());
        at += 4 + size_of;
    }

    sections
}

#[cfg(test)]
mod tests {
    //! The timeline's bytes on a timeline made by hand (SinkTimelineTests' bake cases wait
    //! for the bake): read back exactly, page by page, and every byte in its digest.

    use super::*;

    /// A timeline of two leaves — the whole ship broken in two at 3 s — and three cells, its
    /// states as integers, so many of them that it takes more than two pages.
    fn made_by_hand(states: i32) -> SinkTimeline {
        let mut timeline = SinkTimeline {
            cells: 3,
            spans: vec![-50.0, 1.5, 1.5, 60.0],
            parents: vec![-1, 0, 0],
            born: vec![0.0, 3.0, 3.0],
            leaves: vec![1, 2],
            leaf_cells: vec![2, 1],
            passages: vec!["door".to_string()],
            end: TimelineEnd::Gone,
            gone_at: 12.5,
            rest: 1.234,
            steps: 900,
            states: states * 2,
            sunk: (1..=SinkTimeline::SUNK_STEPS)
                .map(|step| step as f64 * 0.25)
                .collect(),
            origin: vec![3, -1, 7],
            ..Default::default()
        };
        let mut lurch = Event::new(4.0, EventKind::Lurched, "", 2.5, 1.5);
        lurch.warned = 3.0;
        timeline.events.push(lurch);
        let mut fall = Event::new(5.25, EventKind::FunnelFalling, "fore funnel", 0.0, 2.0);
        fall.along = Vec2::new(0.6, -0.8);
        fall.piece = 2;
        timeline.events.push(fall);
        timeline
            .events
            .push(Event::new(6.0, EventKind::Full, "hold", 0.0, 0.0));
        for state in 0..states as i64 {
            timeline.held.push(state * 50_000);
            for leaf in 0..2 {
                timeline.held.push(-1200 + state * 3 + leaf);
                let turn = (state * 997) % 40_000;
                timeline
                    .held
                    .extend([1_000_000 - turn / 50, turn, -turn / 2, leaf * 10]);
            }
            for cell in 0..3 {
                timeline.held.push(state * 7 + cell * 100);
            }
            for cell in 0..3 {
                timeline
                    .held
                    .push(if cell == 1 && state > 10 { 9_800 } else { 0 });
            }
            for cell in 0..3 {
                timeline
                    .held
                    .push(if state > 20 && cell == 0 { 0 } else { 3 });
            }
            timeline.held.push(state * 11);
        }

        timeline.total = states;
        let width = timeline.width() as usize;
        assert_eq!(timeline.held.len(), states as usize * width);
        timeline.length = seconds_of(timeline.held[((states as usize) - 1) * width]);
        timeline.decode(0);
        timeline
    }

    #[test]
    fn its_bytes_read_back_exactly() {
        let made = made_by_hand(600);
        assert_eq!(made.count(), 600);
        assert!(made.is_whole());
        let bytes = made.to_bytes();
        assert_eq!(made.size() as usize, bytes.len());
        let back = SinkTimeline::from_bytes(&bytes).expect("a timeline");
        assert_eq!(back.to_bytes(), bytes, "the same bytes again");
        assert_eq!(back.digest(), made.digest());
        assert_eq!(back.times, made.times);
        assert_eq!(back.seas, made.seas);
        assert_eq!(back.rotations, made.rotations);
        assert_eq!(back.heads, made.heads);
        assert_eq!(back.pockets, made.pockets);
        assert_eq!(back.lits, made.lits);
        assert_eq!(back.flows, made.flows);
        assert_eq!(back.passages, made.passages);
        assert_eq!(back.origin, made.origin);
        assert_eq!(back.sunk, made.sunk);
        assert_eq!(back.end, made.end);
        assert_eq!(back.leaves, vec![1, 2]);
        assert_eq!(back.leaf_cells, made.leaf_cells);
        assert_eq!(
            [back.gone_at, back.rest, back.length(), back.bending],
            [made.gone_at, made.rest, made.length(), made.bending]
        );
        assert_eq!(back.events.len(), 3);
        for (one, other) in back.events.iter().zip(&made.events) {
            assert_eq!(one.kind, other.kind);
            assert_eq!(one.name, other.name);
            assert_eq!(one.piece, other.piece);
            assert_eq!(one.along, other.along);
            assert_eq!(
                [one.seconds, one.heel_deg, one.lasts, one.warned],
                [other.seconds, other.heel_deg, other.lasts, other.warned]
            );
        }
    }

    #[test]
    fn its_pages_come_one_at_a_time() {
        let made = made_by_hand(600);
        let sections = made.sections();
        assert_eq!(sections.len(), 4, "a header and three pages");
        let mut coming = SinkTimeline::opened(&sections[0]).expect("a header");
        assert_eq!(coming.count(), 0);
        assert_eq!(coming.total(), 600);
        assert_eq!(coming.sunk, made.sunk, "paced from the header alone");
        assert_eq!(
            SinkTimeline::digest_claimed(&sections[0]),
            made.digest(),
            "the header claims the whole"
        );
        assert!(
            !coming.add_page(&sections[2]),
            "the second page before the first"
        );
        for page in &sections[1..] {
            assert!(coming.add_page(page));
            assert!(!coming.add_page(page), "never twice");
        }

        assert!(coming.is_whole());
        assert_eq!(coming.digest(), made.digest());
        assert_eq!(coming.heads, made.heads);
    }

    #[test]
    fn every_byte_moves_its_digest() {
        let bytes = made_by_hand(40).to_bytes();
        let digest = SinkTimeline::digest_of_bytes(&bytes);
        for index in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[index] ^= 0x01 << (index % 8);
            assert_ne!(
                SinkTimeline::digest_of_bytes(&changed),
                digest,
                "byte {index}"
            );
        }

        let mut tampered = bytes.clone();
        let at = tampered.len() - 3;
        tampered[at] ^= 0x10;
        assert!(
            SinkTimeline::from_bytes(&tampered).is_none(),
            "a page not as its header claims is refused"
        );
        assert!(SinkTimeline::from_bytes(&bytes[..bytes.len() - 1]).is_none());
        assert!(SinkTimeline::opened(&[]).is_none());
    }

    #[test]
    fn varints_carry_any_integer() {
        let values = [
            0,
            1,
            -1,
            63,
            -64,
            64,
            1 << 40,
            -(1 << 40),
            i64::MAX,
            i64::MIN,
        ];
        let mut writer = Writer::default();
        for value in values {
            writer.integer(value);
        }

        writer.text("pièce");
        assert_eq!(writer.bytes[0], 0);
        let mut reader = Reader::new(&writer.bytes);
        for value in values {
            assert_eq!(reader.integer(), value);
        }

        assert_eq!(reader.text(), "pièce");
        assert!(reader.finished());
        assert_eq!(reader.integer(), 0, "short: nothing");
        assert!(!reader.finished());
    }

    #[test]
    fn its_pieces_and_leaves() {
        let made = made_by_hand(4);
        assert_eq!(made.pieces_at(2.0), vec![0], "whole before she breaks");
        assert_eq!(made.pieces_at(3.0), vec![1, 2], "aft to fore after");
        assert_eq!(
            made.leaf_of(0),
            0,
            "the whole ship's numbers are the first leaf's"
        );
        assert_eq!(made.leaf_of(2), 1);
        assert_eq!(made.span_of(1), Vec2::new(-50.0, 1.5));
        assert_eq!(made.span_of(0).x, f64::NEG_INFINITY);
        assert_eq!(made.frame_at(0.06), 1);
        assert_eq!(made.frame_at(100.0), 3);
        assert_eq!(made.lit(2, 1), 3);
        assert_eq!(made.flow(1, 2, 0), 22.0 / SinkTimeline::PER_FLOW);
        assert_eq!(made.sunk_at(0.5), 5.0);
        assert_eq!(made.sunk_at(0.0), 0.25);
    }

    #[test]
    fn a_quaternion_turns_back_into_its_rotation() {
        let made = made_by_hand(30);
        for frame in 0..made.count() {
            for leaf in 0..2 {
                let r = made.rotation_of(frame, leaf);
                let q = SinkTimeline::quaternion_of(&r);
                let blended = made.blended(frame, frame, 0.0, leaf);
                let dot: f64 = q.iter().zip(&blended).map(|(a, b)| a * b).sum();
                assert!((dot.abs() - 1.0).abs() < 1e-12, "frame {frame} leaf {leaf}");
            }
        }
    }
}
