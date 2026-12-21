//! The baked sinking, integer deltas in pages so a client plays the first while the rest comes.

use crate::match_config::sha256;
use crate::quat::Quat;
use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_bake::SinkBake;
use crate::sinking::sink_stepper::SinkStepper;
use crate::vec2::Vec2;
use indexmap::IndexSet;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum TimelineEnd {
    #[default]
    /// Wholly under and still going down, or wholly under on the bottom.
    Gone = 0,
    /// The water stopped and she floats still, upright.
    Afloat = 1,
    Capped = 2,
    /// On the bottom with part of her still dry.
    Aground = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EventKind {
    #[default]
    /// A cell takes its first water.
    Flooding = 0,
    Full = 1,
    /// Water first passes an opening over a low wall, or down a stair or hatch.
    Spilling = 2,
    Gone = 3,
    /// Her main deck goes under: the plunge begins, her last minutes.
    Plunging = 4,
    /// A lurch's warning.
    Lurching = 5,
    Lurched = 6,
    /// A label, never a rule.
    BoatsUseless = 7,
    Trapped = 8,
    Vented = 9,
    Leaking = 10,
    GaveWay = 11,
    /// A funnel creaks: the warning of its fall.
    FunnelStraining = 12,
    FunnelFalling = 13,
    PowerLost = 14,
    PowerBack = 15,
    /// Nothing lights her.
    LightsOut = 16,
    /// A cell's water reaches its lamps.
    Shorted = 17,
    /// Her bending past `stressed_share` of its strength.
    HullStressed = 18,
    Grounded = 19,
    Hinging = 20,
    Parted = 21,
    /// A room strains: the warning that it bursts.
    Straining = 22,
    /// A room bursts, by the opening named; `heel_deg` the metres of sea on it.
    Burst = 23,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub seconds: f64,
    pub kind: EventKind,
    /// A cell, opening, side ("port", "starboard"), funnel or generator, by kind.
    pub name: String,
    /// By kind: a lurch's list (starboard down), a share of her strength or of a hinge's kept.
    pub heel_deg: f64,
    pub lasts: f64,
    /// Its own second for what nothing warns of.
    pub warned: f64,
    /// A funnel's fall, in her deck's plane, x then z.
    pub along: Vec2,
    /// 0 for the whole ship.
    pub piece: i32,
}

impl Event {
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
    /// Cosine of half the turn allowed: quaternions with a dot over it are within the turn.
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

/// Zigzag varints: any 64-bit integer, the small ones in a byte.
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

/// Digest() pins every byte; match data, never in a snapshot.
#[derive(Clone, Debug)]
pub struct SinkTimeline {
    /// Per state, every leaf's together.
    pub cells: i32,
    /// Per piece, from and to along her; the whole ship's left out.
    pub spans: Vec<f64>,
    /// -1 for the whole ship.
    pub parents: Vec<i32>,
    pub born: Vec<f64>,
    pub leaves: Vec<i32>,
    pub leaf_cells: Vec<i32>,
    pub times: Vec<f64>,
    pub seas: Vec<f64>,
    /// Nine numbers per leaf per state.
    pub rotations: Vec<f64>,
    pub heads: Vec<f64>,
    /// Metres of sea, else 0.
    pub pockets: Vec<f64>,
    /// ShipPower.Power, laid out as heads are.
    pub lits: Vec<u8>,
    pub passages: Vec<String>,
    /// m³/s either way since the state kept before.
    pub flows: Vec<f64>,
    pub events: Vec<Event>,
    /// Share of her strength: positive hogging, negative sagging.
    pub bending: f64,
    pub bending_x: f64,
    pub end: TimelineEnd,
    /// -1 for never.
    pub gone_at: f64,
    /// The sea up her at rest with no water in her.
    pub rest: f64,
    pub steps: i32,
    /// Before any was dropped.
    pub states: i32,
    /// Seconds she first holds each SUNK_STEPS-th of her most water: her pace, in the header.
    pub sunk: Vec<f64>,
    /// How the hit was chosen, for a client to draw it again (MustSink).
    pub origin: Vec<i64>,
    /// w x y z.
    quaternions: Vec<f64>,
    /// Per state: microsecond, per leaf sea and quaternion, then cells, then passage flows.
    held: Vec<i64>,
    length: f64,
    sections: OnceLock<Vec<Vec<u8>>>,
}

impl Default for SinkTimeline {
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
            sections: OnceLock::new(),
        }
    }
}

impl SinkTimeline {
    pub const END_COUNT: i32 = 4;

    /// Metres over its floor.
    pub const FIRST_WATER: f64 = 0.01;

    /// Ship space's origin stands on it.
    pub const MAIN_DECK: f64 = 0.0;

    pub const SUNK_STEPS: i32 = 40;

    /// Microseconds; then millimetres, millionths, millionths of a degree, hundredths of m³/s.
    pub const PER_SECOND: f64 = 1e6;

    pub const PER_METRE: f64 = 1e3;

    pub const PER_UNIT: f64 = 1e6;

    pub const PER_DEGREE: f64 = 1e6;

    pub const PER_FLOW: f64 = 1e2;

    pub const PAGE_STATES: i32 = 256;

    /// Changes with the bytes' layout.
    pub const FORMAT: i32 = 7;

    /// Per leaf in a page: the sea up it, then its quaternion.
    pub const QUATERNION: i32 = 4;

    pub const POSE: i32 = 1 + Self::QUATERNION;

    pub fn bake(stepper: Shared<SinkStepper>, sea: &Arc<SeaPhysics>, cap: f64) -> SinkTimeline {
        let mut bake = SinkBake::new(stepper, Arc::clone(sea), cap, None);
        Arc::unwrap_or_clone(bake.timeline())
    }

    /// A state dropped where its neighbours reproduce it within the tolerances; none at 0.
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

        // Rounded as its integers say, so this and a client's read-back timeline are one.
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

        timeline.length = seconds_of(held[((held.len() / width) - 1) * width]);
        timeline.decode();
        timeline
    }

    /// SHA-256 of the header, then of each page's SHA-256: a client checks each page as it comes.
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

    /// share rounded to its SUNK_STEPS-th; -1 for never.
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

    pub fn count(&self) -> i32 {
        self.times.len() as i32
    }

    pub fn length(&self) -> f64 {
        self.length
    }

    /// The last kept state at or before.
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

    pub fn is_gone(&self) -> bool {
        self.end == TimelineEnd::Gone
    }

    /// Changes only at a state kept for it, so a state's holds until the next's.
    pub fn lit(&self, frame: i32, cell: i32) -> i32 {
        self.lits[((frame * self.cells) + cell) as usize] as i32
    }

    /// Blended where both hold one, else the first's: a pocket comes or goes at a kept state.
    pub fn pocket(&self, frame: i32, next: i32, weight: f64, cell: i32) -> f64 {
        pocket_between(
            self.pockets[((frame * self.cells) + cell) as usize],
            self.pockets[((next * self.cells) + cell) as usize],
            weight,
        )
    }

    /// m³/s either way: the stretch's average.
    pub fn flow(&self, frame: i32, next: i32, passage: i32) -> f64 {
        let count_of = self.passages.len() as i32;
        if count_of == 0 {
            return 0.0;
        }

        self.flows[((SimMath::max_i32(frame, next) * count_of) + passage) as usize]
    }

    /// Blended and normalised: the one reading between states that compaction holds to.
    pub fn blend(&self, frame: i32, next: i32, weight: f64, leaf: i32) -> Quat {
        let q = self.blended(frame, next, weight, leaf);
        Quat::new(q[1], q[2], q[3], q[0])
    }

    /// w x y z.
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

    pub fn sea_of(&self, frame: i32, leaf: i32) -> f64 {
        self.seas[((frame * self.leaves.len() as i32) + leaf) as usize]
    }

    /// Nine numbers (Attitude).
    pub fn rotation_of(&self, frame: i32, leaf: i32) -> Vec<f64> {
        let at = (((frame * self.leaves.len() as i32) + leaf) * 9) as usize;
        self.rotations[at..at + 9].to_vec()
    }

    /// The leaf it is, or the first that broke from it: whose numbers it had while it stood.
    pub fn leaf_of(&self, piece: i32) -> i32 {
        let mut at = piece;
        while !self.leaves.contains(&at) {
            at = index_of(&self.parents, at);
        }

        index_of(&self.leaves, at)
    }

    /// The whole ship's runs past both ends.
    pub fn span_of(&self, piece: i32) -> Vec2 {
        if piece == 0 {
            return Vec2::new(f64::NEG_INFINITY, f64::INFINITY);
        }

        let at = ((piece - 1) * 2) as usize;
        Vec2::new(self.spans[at], self.spans[at + 1])
    }

    /// Aft to fore.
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

    pub fn digest(&self) -> String {
        Self::digest_of(&self.sections())
    }

    /// The header, then the pages in order.
    pub fn sections(&self) -> Vec<Vec<u8>> {
        self.sections
            .get_or_init(|| {
                let page_count =
                    SimMath::ceil_to_int(self.count() as f64 / Self::PAGE_STATES as f64);
                let pages: Vec<Vec<u8>> =
                    (0..page_count).map(|page| self.page_bytes(page)).collect();
                let mut made = vec![self.header_bytes(&pages)];
                made.extend(pages);
                made
            })
            .clone()
    }

    /// Each section behind its length as four bytes, low first.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for section in self.sections() {
            append_u32(&mut bytes, section.len() as u32);
            bytes.extend_from_slice(&section);
        }

        bytes
    }

    fn width(&self) -> i32 {
        1 + (self.leaves.len() as i32 * Self::POSE) + (self.cells * 3) + self.passages.len() as i32
    }

    fn decode(&mut self) {
        let width = self.width() as usize;
        let leaves = self.leaves.len();
        let cells = self.cells as usize;
        let first_cell = 1 + (leaves * Self::POSE as usize);
        let mut q = [0.0; 4];
        for state in 0..self.held.len() / width {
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
        writer.integer(self.count() as i64);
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
        let last = SimMath::min_i32((page + 1) * Self::PAGE_STATES, self.count()) as usize;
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

    /// w x y z, from its largest diagonal, with square roots alone.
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

/// Most water counted until she is gone: her cells fill on past what sank her. Empty for none.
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

/// Each leaf's quaternion turned the same way round as its one before.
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

/// First, last, every event or light change, and as few between as reproduce the rest.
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
    let at_event: IndexSet<i64> = kept_events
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

/// As pocket() reads it.
fn pocket_between(from: f64, to: f64, weight: f64) -> f64 {
    if from > 0.0 && to > 0.0 {
        return from + ((to - from) * weight);
    }

    from
}

/// Made a unit: w x y z.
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

/// Nine numbers row by row.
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

/// C#'s `Array.IndexOf`.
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

/// Godot's hex_encode.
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

/// Behind their length as four bytes, low first; not compressed.
fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut made = Vec::with_capacity(bytes.len() + 4);
    append_u32(&mut made, bytes.len() as u32);
    made.extend_from_slice(bytes);
    made
}

#[cfg(test)]
mod tests {
    //! The bytes of a timeline made by hand (SinkTimelineTests' bake cases wait for the bake).

    use super::*;

    /// Broken in two at 3 s, three cells, enough states for more than two pages.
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

        let width = timeline.width() as usize;
        assert_eq!(timeline.held.len(), states as usize * width);
        timeline.length = seconds_of(timeline.held[((states as usize) - 1) * width]);
        timeline.decode();
        timeline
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
