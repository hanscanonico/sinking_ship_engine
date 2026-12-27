//! Her water run over her decks from where the sim lets it in, held to its levels (ADR 0159).

use crate::flood_plan::{self, Deck, Link, GRID};
use crate::flood_pool::{Pool, DX, FASTEST, FILM, G, ROUGHNESS, SEEN};
use crate::hull_shape::HullShape;
use crate::inner_water;
use crate::maths::smoothstep;
use crate::stair_steps::StairSteps;
use crate::water_flow::Landing;
use sim::currents::{Currents, Joining};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Seconds a step; a frame takes at most `STEPS_MOST` and lets the rest go.
pub const STEP: f64 = 1.0 / 120.0;
const STEPS_MOST: usize = 24;
/// Seconds between two frames past which the water starts again from the sim's levels.
const GAP: f64 = 1.0;
/// Metres along her from the eye it is worked out to; down to a deck's top and up to its floor.
pub const REACH: f64 = 26.0;
const DOWN: f64 = 7.0;
const ABOVE: f64 = 0.6;
/// Rooms worked out at once at most, every floor of each: one left out has no water drawn.
const ROOMS_MOST: usize = 4;
/// Metres up or down that a metre along her counts for: the eye's own floor first, all it sees.
const ALONG: f64 = 0.1;
/// Tipped past this (her up's share of the world's), her water keeps its level sheets.
pub const STEEPEST: f64 = 0.5;
/// Seconds over which the volume is held to the sim's: by its openings, and where none lets it in.
const FILL: f64 = 1.2;
const SEEP: f64 = 3.0;
/// Seconds over which each column is eased to the sim's level: slower than a slosh dies.
const EASE: f64 = 14.0;
/// Metres of water over a hole that still fall clear of its edges.
const FALLS_CLEAR: f32 = 0.35;
/// m/s a column rises under an opening at most: the rest seeps in all over.
const RISE_MOST: f64 = 0.7;
/// Metres a fall of 1 m³/s whitens the water round it, its least and its most.
const LANDS_WIDE: f64 = 0.9;
const LANDS_LEAST: f64 = 0.35;
const LANDS_MOST: f64 = 1.6;
/// Flow times speed (m⁴/s²) from which it whitens it whole; per second, how soon.
const LANDS_HARD: f64 = 2.0;
const LANDS_AT: f32 = 8.0;
/// The most foam water pouring in makes, and columns back it churns before it goes.
const POURED_WHITE: f32 = 0.8;
const DRAWN_FROM: usize = 5;
/// Metres of water over a body that hide its stir.
const SUNK: f32 = 0.5;
/// Metres water wells up through a hole over its deck's own.
const WELLS_MOST: f32 = 0.22;
/// Metres of water's depth a body takes along with it.
const SWEPT: f32 = 0.5;
/// Metres down from a stair's top step that water from over it comes in on.
const HEAD: f32 = 0.45;
/// Metres a second laid on a stair's head, least and most.
const STEPS_WET: f64 = 0.06;
const STEPS_SOAK: f64 = 0.5;

/// A body in her water; ship space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wader {
    pub feet: Vec3,
    pub vel: Vec3,
    pub radius: f64,
    pub height: f64,
}

/// Of a wave's depth: how high its foot stands, and its crest; metres from the one to the other.
const WAVE_FOOT: f32 = 0.35;
const WAVE_CREST: f32 = 1.12;
const WAVE_STEEP: f32 = 0.9;
/// Metres it is broken white over behind its front, and its lumps stand.
const WAVE_WHITE: f64 = 3.2;
const WAVE_LUMPS: f32 = 0.09;

/// A film's head of water: the columns in its box held to a face, the sea as if behind them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    /// Ship space: its lowest corner and its highest, and a point its face goes through.
    pub within: [Vec3; 2],
    pub face: Vec3,
    /// m/s its box grows, zero for a head that stands: that side of it is a wave's front.
    pub comes: Vec3,
}

impl Head {
    fn on(&self, deck: &Deck) -> bool {
        (self.within[0].y..=self.within[1].y).contains(&deck.floor)
    }

    fn holds(&self, x: f64, z: f64) -> bool {
        let [low, high] = self.within;
        (low.x..=high.x).contains(&x) && (low.z..=high.z).contains(&z)
    }

    /// Metres a place is behind its front; none for a head that stands.
    fn behind(&self, x: f64, z: f64) -> Option<f64> {
        let fast = self.comes.x.hypot(self.comes.z);
        let (way_x, way_z) = (self.comes.x / fast, self.comes.z / fast);
        let [low, high] = self.within;
        let lead = (low.x * way_x).max(high.x * way_x) + (low.z * way_z).max(high.z * way_z);
        (fast > 0.1).then_some(lead - x * way_x - z * way_z)
    }
}

/// What a frame's water is worked out from; `levels` at world heights, `eye` in ship space.
pub struct Flooding<'a> {
    pub levels: &'a [f64],
    pub up: Vec3,
    pub rise: f64,
    pub pose: &'a ShipPose,
    pub seconds: f64,
    pub eye: Vec3,
    pub waders: &'a [Wader],
    /// Where water falling into her lands.
    pub landings: &'a [Landing],
    pub heads: &'a [Head],
}

impl Flooding<'_> {
    /// A cell's, or the sea's, as an elevation.
    fn level(&self, cell: i32) -> f64 {
        let level = usize::try_from(cell)
            .ok()
            .and_then(|cell| self.levels.get(cell).copied());
        level.unwrap_or(0.0) - self.rise
    }
}

/// Where an opening lets water into a deck, and its way in along x and z (none from above).
struct Mouth {
    passage: usize,
    cell: i32,
    other: i32,
    deck: usize,
    columns: Vec<usize>,
    way: [f32; 2],
    /// Ship y.
    foot: f64,
    /// Its columns are a stair's head.
    stair: bool,
}

/// A column with no floor: the cell its water stands in or falls to, and the column it lands on.
#[derive(Clone, Copy, Debug)]
struct Hole {
    at: usize,
    cell: i32,
    under: Option<(usize, usize)>,
    /// The opening it is, of the structure's; none inside a cell.
    opening: Option<usize>,
}

pub struct FloodField {
    structure: Arc<ShipStructure>,
    decks: Vec<Deck>,
    pools: Vec<Option<Pool>>,
    holes: Vec<Vec<Hole>>,
    /// Each with its water's speed and whether it stands open.
    links: Vec<(Link, f32, bool)>,
    mouths: Vec<Mouth>,
    /// Per opening of the structure, its place among the passages the sim's flows are kept by.
    passages: Vec<Option<usize>>,
    /// How many passages `mouths` were found from.
    mouthed: usize,
    currents: Currents,
    seconds: f64,
    owed: f64,
    pub up: Vec3,
}

impl FloodField {
    pub fn new(
        layout: &ShipLayout,
        structure: Arc<ShipStructure>,
        shell: Option<&HullShape>,
        currents: Currents,
    ) -> FloodField {
        let mut decks = Vec::new();
        let stepped = StairSteps::drawn(layout);
        for cell in 0..structure.cells.len() {
            decks.extend(flood_plan::decks(layout, &stepped, &structure, shell, cell));
        }
        let holes = (0..decks.len())
            .map(|index| holes_of(&structure, &decks, index))
            .collect();
        FloodField {
            pools: decks.iter().map(|_| None).collect(),
            holes,
            links: flood_plan::links(&structure, &decks)
                .into_iter()
                .map(|link| (link, 0.0, false))
                .collect(),
            decks,
            passages: vec![None; structure.openings.len()],
            structure,
            mouths: Vec::new(),
            mouthed: usize::MAX,
            currents,
            seconds: f64::NAN,
            owed: 0.0,
            up: Vec3::UP,
        }
    }

    pub fn awake(&self) -> impl Iterator<Item = (usize, &Deck, &Pool)> {
        let pairs = self.decks.iter().zip(&self.pools).enumerate();
        pairs
            .filter_map(|(index, (deck, pool))| Some((index, deck, pool.as_ref()?)))
            .filter(|(_, _, pool)| pool.awake)
    }

    /// Asleep ones too.
    pub fn decks(&self) -> &[Deck] {
        &self.decks
    }

    pub fn fouled(&self, cell: usize) -> bool {
        inner_water::fouled(self.structure.cells[cell].kind)
    }

    pub fn open(&self, cell: usize) -> bool {
        inner_water::open(self.structure.cells[cell].kind)
    }

    /// The doorways standing open between two decks side by side, a column of each.
    pub fn passing(&self) -> impl Iterator<Item = &Link> {
        self.links
            .iter()
            .filter_map(|(link, _, open)| open.then_some(link))
    }

    /// Along her, from where to where a cell's water is drawn from here and not as a sheet.
    pub fn covers(&self, cell: usize) -> Option<(f64, f64)> {
        let (_, deck, pool) = self.awake().find(|(_, deck, _)| deck.cell == cell)?;
        let box_ = &self.structure.cells[cell];
        let (from, to) = pool.window;
        let low = if from == 0 {
            box_.low.x
        } else {
            deck.x(from) - GRID * 0.5
        };
        let high = if to == deck.along {
            box_.high.x
        } else {
            deck.x(to) - GRID * 0.5
        };
        Some((low, high))
    }

    /// Whether a stair stands under a point, on a deck whose water is drawn from here.
    pub fn on_stair(&self, at: Vec3) -> bool {
        self.awake().any(|(_, deck, pool)| {
            let near = (deck.floor..deck.top + 0.6).contains(&at.y);
            let column = deck.column_of(at.x, at.z).filter(|_| near);
            column.is_some_and(|at| pool.within(deck, at) && deck.stair(at))
        })
    }

    pub fn show(&mut self, now: &Flooding) {
        let step = now.seconds - self.seconds;
        let fresh = !(0.0..=GAP).contains(&step);
        self.seconds = now.seconds;
        self.up = now.up;
        let awake = if now.up.y < STEEPEST {
            Vec::new()
        } else {
            self.near(now)
        };
        for (deck, pool) in self.pools.iter_mut().enumerate() {
            if let Some(pool) = pool.as_mut().filter(|_| !awake.contains(&deck)) {
                pool.awake = false;
            }
        }
        if awake.is_empty() {
            return;
        }

        if self.mouthed != now.pose.passages.len() {
            self.find_mouths(&now.pose.passages);
        }
        let asleep = |deck: &usize| !self.pools[*deck].as_ref().is_some_and(|pool| pool.awake);
        let first_shown: Vec<usize> = awake.iter().copied().filter(asleep).collect();
        for &deck in &awake {
            self.place(deck, now, fresh);
        }
        let step = if fresh { 0.0 } else { step };
        self.owed = if fresh { 0.0 } else { self.owed + step };
        let steps = ((self.owed / STEP).floor() as usize).min(STEPS_MOST);
        self.owed = (self.owed - steps as f64 * STEP).min(STEP);
        if steps > 0 {
            let spent = steps as f64 * STEP;
            for &deck in &awake {
                self.let_in(deck, now, spent);
                self.wade(deck, now, spent as f32);
                self.beat(deck, now.landings, spent as f32);
            }
            self.open_links(now.pose);
            for _ in 0..steps {
                for &deck in &awake {
                    if let Some(pool) = self.pools[deck].as_mut() {
                        pool.step(&self.decks[deck], STEP as f32);
                    }
                }
                self.join(STEP as f32);
            }
            for &deck in &awake {
                self.fall_through(deck);
            }
        }
        for &deck in &awake {
            if let Some(pool) = self.pools[deck].as_mut() {
                if steps > 0 {
                    pool.froth(&self.decks[deck], (steps as f64 * STEP) as f32);
                }
                pool.soak(&self.decks[deck], step as f32);
                if fresh || first_shown.contains(&deck) {
                    pool.steep(&self.decks[deck]);
                }
            }
        }
    }

    /// The decks worth working out: near the eye, with water on them.
    fn near(&self, now: &Flooding) -> Vec<usize> {
        let mut found: Vec<(f64, usize)> = Vec::new();
        for (index, deck) in self.decks.iter().enumerate() {
            let box_ = &self.structure.cells[deck.cell];
            let off = (box_.low.x - now.eye.x).max(now.eye.x - box_.high.x);
            if deck.cell >= now.levels.len()
                || off > REACH
                || deck.floor > now.eye.y + ABOVE
                || deck.top < now.eye.y - DOWN
            {
                continue;
            }
            let level = now.level(deck.cell as i32);
            let (low, high) = span_of(deck, now.up);
            let left = || {
                let pool = self.pools[index].as_ref().filter(|pool| pool.awake);
                pool.is_some_and(|pool| pool.h.iter().any(|&h| h > SEEN))
            };
            if level < high && (level > low + flood_plan::DRY || left()) {
                found.push((apart(now.eye.y, deck.floor, off), index));
            }
        }
        in_nearest_rooms(found, |deck| self.decks[deck].cell)
    }

    /// Her tilt read into a deck's elevations, the sim's level into what each column should hold.
    fn place(&mut self, index: usize, now: &Flooding, fresh: bool) {
        let deck = &self.decks[index];
        let pool = self.pools[index].get_or_insert_with(|| Pool::new(deck.columns.len()));
        let was = if fresh || !pool.awake {
            (0, 0)
        } else {
            pool.window
        };
        let near = |x: f64| ((x / GRID).floor() - deck.low[0] as f64).max(0.0) as usize;
        let from = near(now.eye.x - REACH).min(deck.along - 1);
        let to = (near(now.eye.x + REACH) + 1).clamp(from + 1, deck.along);
        pool.window = (from, to);
        pool.awake = true;

        let (ux, uy, uz) = (now.up.x as f32, now.up.y as f32, now.up.z as f32);
        pool.uy = uy;
        let level = now.level(deck.cell as i32) as f32;
        let spreading = now.pose.spreading.get(deck.cell) == Some(&1);
        for j in 0..deck.wide {
            let z = deck.z(j) as f32;
            for i in from..to {
                let at = deck.at(i, j);
                let column = &deck.columns[at];
                let x = deck.x(i) as f32;
                let flat = ux * x + uz * z;
                pool.east[at] = flat + ux * DX * 0.5 + uy * deck.east[at];
                pool.south[at] = flat + uz * DX * 0.5 + uy * deck.south[at];
                if column.bed.is_nan() {
                    pool.bed[at] = f32::INFINITY;
                    pool.target[at] = 0.0;
                    pool.held[at] = f32::NAN;
                    pool.h[at] = 0.0;
                    continue;
                }
                let bed = flat + uy * column.bed;
                pool.bed[at] = bed;
                let mut target = ((level - bed) / uy).max(0.0);
                let feet = || Vec3::new(x as f64, column.bed as f64, z as f64);
                if spreading && target > 0.0 && !now.pose.reached(deck.cell as i32, feet()) {
                    target = 0.0;
                }
                pool.target[at] = target;
                let full = level >= flat + uy * (column.roof - 0.01);
                let cut = (i == from && from > 0) || (i + 1 == to && to < deck.along);
                pool.held[at] = if full || cut {
                    bed + uy * target
                } else {
                    f32::NAN
                };
                if !(was.0..was.1).contains(&i) {
                    pool.h[at] = target;
                    for of in [
                        &mut pool.u,
                        &mut pool.v,
                        &mut pool.foam,
                        &mut pool.stir,
                        &mut pool.damp,
                        &mut pool.fell,
                    ] {
                        of[at] = 0.0;
                    }
                    pool.mark[at] = f32::NEG_INFINITY;
                }
            }
        }
        // Water stands in a hole once what is under it has filled to it; else it falls in.
        for hole in &self.holes[index] {
            let i = hole.at % deck.along;
            if i < from || i >= to {
                continue;
            }
            let bed = pool.bed[hole.at];
            let under = now.level(hole.cell) as f32;
            if under > bed + 0.005 {
                pool.held[hole.at] = under.min(bed.max(level) + WELLS_MOST);
                pool.target[hole.at] = 0.0;
                continue;
            }
            let passage = hole.opening.and_then(|opening| self.passages[opening]);
            let flow = passage.and_then(|at| now.pose.flows.get(at)).copied();
            let shut = hole.opening.is_some() && flow.unwrap_or(0.0) < 1e-4;
            // Shut, or too deep over it to fall clear: water lies over it as over a floor.
            if !shut && pool.target[hole.at] < FALLS_CLEAR {
                pool.held[hole.at] = bed;
                pool.target[hole.at] = 0.0;
                pool.h[hole.at] = 0.0;
            }
        }
        for head in now.heads.iter().filter(|head| head.on(deck)) {
            dam(pool, deck, head, now.up, now.seconds);
        }
    }

    /// The sim's water let in where it says it comes in, the rest eased toward its level.
    fn let_in(&mut self, index: usize, now: &Flooding, spent: f64) {
        let deck = &self.decks[index];
        let Some(pool) = self.pools[index].as_mut() else {
            return;
        };
        let (from, to) = pool.window;
        let rows = |j: usize| deck.at(from, j)..deck.at(to - 1, j) + 1;
        let (mut short, mut over) = (0.0f64, 0.0f64);
        for at in (0..deck.wide).flat_map(rows) {
            if pool.free(at) {
                let apart = (pool.target[at] - pool.h[at]) as f64;
                short += apart.max(0.0);
                over -= apart.min(0.0);
            }
        }

        let owed = short - over;
        let mut left = owed;
        if owed > 0.0 {
            let flow = |mouth: &Mouth| {
                let flow = now.pose.flows.get(mouth.passage).copied().unwrap_or(0.0);
                let runs = flow > 1e-4 && now.level(mouth.other) > now.level(mouth.cell);
                if runs && mouth.deck == index {
                    flow
                } else {
                    0.0
                }
            };
            let flows: f64 = self.mouths.iter().map(flow).sum();
            let want = owed * (spent / FILL).min(1.0);
            for mouth in self.mouths.iter().filter(|mouth| flow(mouth) > 0.0) {
                let open: Vec<usize> = mouth
                    .columns
                    .iter()
                    .copied()
                    .filter(|&at| pool.within(deck, at) && pool.free(at))
                    .collect();
                let share = want * flow(mouth) / flows / open.len().max(1) as f64;
                let each = share.min(RISE_MOST * spent);
                left -= each * open.len() as f64;
                let foot = (now.up.y * mouth.foot) as f32;
                let level = now.level(mouth.other) as f32;
                pour_in(
                    pool,
                    &open,
                    mouth.way,
                    each as f32,
                    [level, foot],
                    spent as f32,
                );
            }
        }

        // Water standing over a stairwell runs on its steps, however full the deck below stands.
        for mouth in self.mouths.iter().filter(|m| m.stair && m.deck == index) {
            let flow = now.pose.flows.get(mouth.passage).copied().unwrap_or(0.0);
            let above = now.level(mouth.other);
            let head = mouth.columns.first().map_or(f64::MAX, |&at| {
                let (x, z) = (deck.x(at % deck.along), deck.z(at / deck.along));
                now.up.dot(Vec3::new(x, mouth.foot, z))
            });
            if above <= now.level(mouth.cell) || above <= head {
                continue;
            }
            let open: Vec<usize> = mouth
                .columns
                .iter()
                .copied()
                .filter(|&at| pool.within(deck, at) && pool.free(at))
                .collect();
            let share = flow * spent / (open.len().max(1) as f64 * GRID * GRID);
            let each = share.clamp(STEPS_WET * spent, STEPS_SOAK * spent);
            pour_in(pool, &open, [0.0; 2], each as f32, [0.0; 2], spent as f32);
        }

        for mouth in self.mouths.iter().filter(|mouth| mouth.deck == index) {
            let flow = now.pose.flows.get(mouth.passage).copied().unwrap_or(0.0);
            if flow > 1e-4 && now.level(mouth.other) < now.level(mouth.cell) {
                draw_off(pool, deck, mouth, spent as f32);
            }
        }

        // What a head sends down a deck is its own: evened out, it would run nowhere.
        if now.heads.iter().any(|head| head.on(deck)) {
            return;
        }
        let seep = (spent / SEEP).min(1.0);
        let share = |part: f64, of: f64| {
            if part > 0.0 && of > 0.0 {
                (part * seep / of).min(1.0)
            } else {
                0.0
            }
        };
        let ease = (spent / EASE).min(1.0);
        let fill = share(left, short).max(ease) as f32;
        let drain = share(-owed, over).max(ease) as f32;
        for at in (0..deck.wide).flat_map(rows) {
            if pool.free(at) {
                let apart = pool.target[at] - pool.h[at];
                pool.h[at] += apart * if apart > 0.0 { fill } else { drain };
            }
        }
    }

    /// Bodies push the water they wade through, and leave it broken behind them.
    fn wade(&mut self, index: usize, now: &Flooding, spent: f32) {
        let deck = &self.decks[index];
        let Some(pool) = self.pools[index].as_mut() else {
            return;
        };
        for wader in now.waders {
            let reach = wader.radius + 2.0 * GRID;
            let count = (2.0 * reach / GRID).ceil() as usize;
            let off = |n: usize| (n as f64 - count as f64 * 0.5) * GRID;
            for (a, b) in (0..=count).flat_map(|a| (0..=count).map(move |b| (a, b))) {
                let (x, z) = (wader.feet.x + off(a), wader.feet.z + off(b));
                let Some(at) = deck.column_of(x, z) else {
                    continue;
                };
                let h = pool.h[at];
                if h < SEEN || !pool.within(deck, at) || !pool.free(at) {
                    continue;
                }
                let foot = wader.feet.y - deck.columns[at].bed as f64;
                if foot > h as f64 || foot + wader.height < 0.0 {
                    continue;
                }
                let (dx, dz) = (
                    deck.x(at % deck.along) - wader.feet.x,
                    deck.z(at / deck.along) - wader.feet.z,
                );
                let far = (dx * dx + dz * dz) / (wader.radius * wader.radius);
                // The share of the column its legs stand in.
                let deep = ((h as f64 - foot.max(0.0)) / h as f64).clamp(0.0, 1.0);
                let near = ((-far).exp() * deep) as f32;
                // A deep column is not swept along whole: the rest of it slows what the body moves.
                let swept = (SWEPT / h).min(1.0);
                let hold = near * (1.0 - (-9.0 * spent).exp()) * swept;
                let (u, v) = (wader.vel.x as f32, wader.vel.z as f32);
                pool.u[at] += (u * swept - pool.u[at]) * hold;
                pool.v[at] += (v * swept - pool.v[at]) * hold;
                // Falling in throws it out all round.
                let plunge = (-wader.vel.y as f32 - 1.0).clamp(0.0, 6.0);
                if plunge > 0.0 {
                    let r = dx.hypot(dz).max(0.1) as f32;
                    pool.u[at] += dx as f32 / r * plunge * swept * hold * 0.6;
                    pool.v[at] += dz as f32 / r * plunge * swept * hold * 0.6;
                }
                let speed = u.hypot(v);
                let broken = near * (speed * 0.5 + plunge) * spent;
                // As white as it is broken, not as long; a body well under breaks nothing.
                let sunk = (h as f64 - foot - wader.height) as f32;
                let white = near
                    * (((speed - 1.2).max(0.0) + plunge) * 0.4).min(POURED_WHITE)
                    * (1.0 - sunk / SUNK).clamp(0.0, 1.0);
                pool.stir[at] = (pool.stir[at] + broken * 2.5).min(1.0);
                let soon = 1.0 - (-LANDS_AT * spent).exp();
                pool.foam[at] += (white - pool.foam[at]).max(0.0) * soon;
            }
        }
    }

    fn beat(&mut self, index: usize, landings: &[Landing], spent: f32) {
        let deck = &self.decks[index];
        let Some(pool) = self.pools[index].as_mut() else {
            return;
        };
        let on = |l: &&Landing| {
            let stair = by_a_stair(deck, l.at);
            l.cell == deck.cell as i32 && !stair && (deck.floor - 0.5..deck.top).contains(&l.at.y)
        };
        for landing in landings.iter().filter(on) {
            beat_white(pool, deck, landing, spent);
        }
    }

    fn open_links(&mut self, pose: &ShipPose) {
        for (link, _, open) in &mut self.links {
            let opening = &self.structure.openings[link.opening];
            let shut = pose.doors_shut.get(&opening.name).copied().unwrap_or(0.0);
            let given_way = pose.opened.get(&opening.name) == Some(&2);
            let pane = matches!(opening.kind, OpeningKind::Porthole | OpeningKind::Window);
            *open = given_way || (opening.starts == OpeningStart::Open && shut < 0.95 && !pane);
        }
    }

    /// Water passing between decks side by side, as between two columns of one.
    fn join(&mut self, dt: f32) {
        for (link, speed, open) in &mut self.links {
            let ((a, from), (b, to)) = (link.from, link.to);
            let was = std::mem::take(speed);
            let (da, db) = (&self.decks[a], &self.decks[b]);
            let Ok([Some(pa), Some(pb)]) = self.pools.get_disjoint_mut([a, b]) else {
                continue;
            };
            if !*open || !pa.within(da, from) || !pb.within(db, to) {
                continue;
            }
            let uy = pa.uy;
            let flat = pa.bed[from] - uy * da.columns[from].bed;
            let foot = pa.bed[from].max(pb.bed[to]).max(flat + uy * link.sill);
            let (here, there) = (pa.face(from), pb.face(to));
            let deep = ((here.max(there) - foot) / uy).min(link.head - link.sill);
            if deep <= FILM {
                continue;
            }
            // West and north of a column are its neighbour's faces.
            let before = |deck: &Deck, at: usize| {
                at.checked_sub(if link.axis == 0 { 1 } else { deck.along })
            };
            let ways = |pool: &Pool, face: Option<usize>| {
                let speeds = if link.axis == 0 { &pool.u } else { &pool.v };
                face.and_then(|face| speeds.get(face)).copied()
            };
            let came = if was > 0.0 {
                ways(pa, before(da, from))
            } else {
                ways(pb, Some(to))
            };
            let slope = (there.max(foot) - here.max(foot)) / DX;
            let mut u = through(was, came.unwrap_or(0.0), slope, deep, dt);
            let give = if u > 0.0 { pa.h[from] } else { pb.h[to] };
            let mut moved = u * deep * dt / DX;
            if moved.abs() > give * 0.8 {
                moved = moved.signum() * give * 0.8;
                u = moved * DX / (dt * deep);
            }
            *speed = u;
            if pa.free(from) {
                pa.h[from] = (pa.h[from] - moved).max(0.0);
            }
            if pb.free(to) {
                pb.h[to] = (pb.h[to] + moved).max(0.0);
            }
            // Its way carried on into the room it runs into.
            let (pool, deck, at) = if u > 0.0 {
                (pb, db, to)
            } else {
                (pa, da, from)
            };
            let hold = (moved.abs() * 6.0 / pool.h[at].max(0.02)).min(0.5);
            let face = if u > 0.0 { Some(at) } else { before(deck, at) };
            let speeds = if link.axis == 0 {
                &mut pool.u
            } else {
                &mut pool.v
            };
            if let Some(way) = face.and_then(|face| speeds.get_mut(face)) {
                *way += (u - *way) * hold;
            }
        }
    }

    /// What ran into a deck's holes since the last frame lands on the deck under.
    fn fall_through(&mut self, deck: usize) {
        for hole in &self.holes[deck] {
            let Some(pool) = self.pools[deck].as_mut() else {
                return;
            };
            let fell = std::mem::take(&mut pool.fell[hole.at]);
            let falls = pool.held[hole.at] <= pool.bed[hole.at];
            let Some((lower, at)) = hole.under.filter(|_| falls && fell > 0.0) else {
                continue;
            };
            let Some(pool) = self.pools[lower].as_mut() else {
                continue;
            };
            if pool.within(&self.decks[lower], at) && pool.free(at) {
                pool.h[at] += fell;
                pool.foam[at] = (pool.foam[at] + fell * 12.0).min(1.0);
                pool.stir[at] = (pool.stir[at] + fell * 20.0).min(1.0);
            }
        }
    }

    fn find_mouths(&mut self, passages: &[String]) {
        self.mouthed = passages.len();
        for (at, opening) in self.passages.iter_mut().zip(&self.structure.openings) {
            *at = passages.iter().position(|name| *name == opening.name);
        }
        let joined = self.currents.joined(passages);
        self.mouths = joined
            .iter()
            .flat_map(|j| [(j, j.first, j.second), (j, j.second, j.first)])
            .filter_map(|(joining, cell, other)| self.mouth(joining, cell, other))
            .collect();
    }

    fn mouth(&self, joining: &Joining, cell: i32, other: i32) -> Option<Mouth> {
        let opening = &joining.opening;
        let box_ = self.structure.cells.get(usize::try_from(cell).ok()?)?;
        let axis = usize::try_from(opening.facing()).ok()?;
        // A hole in its floor wells up as it stands, and is no mouth of its own.
        if axis == 1 && opening.centre.y < box_.low.y + 0.6 {
            return None;
        }
        let foot = opening.centre.y - opening.size.y * 0.5;
        let floor =
            |deck: &Deck| deck.cell as i32 == cell && deck.floor <= foot.max(box_.low.y) + 0.3;
        let index = self.decks.iter().rposition(floor)?;
        let deck = &self.decks[index];
        let mut inward = Vec3::ZERO;
        if axis != 1 {
            let middle = (box_.low + box_.high) * 0.5;
            let way = (middle[axis] - opening.centre[axis]).signum();
            inward = if axis == 0 {
                inward.with_x(way)
            } else {
                inward.with_z(way)
            };
        }
        let count = |size: f64| ((size / GRID).ceil() as usize).clamp(1, 24);
        let (nx, nz) = (count(opening.size.x), count(opening.size.z));
        let place = |n: usize, of: usize, size: f64| size * ((n as f64 + 0.5) / of as f64 - 0.5);
        let mut columns = Vec::new();
        for (a, b) in (0..nx).flat_map(|a| (0..nz).map(move |b| (a, b))) {
            let x = opening.centre.x + place(a, nx, opening.size.x);
            let z = opening.centre.z + place(b, nz, opening.size.z);
            // Her side leans: the first column in with a floor takes it.
            let tries = if axis == 1 { 1 } else { 10 };
            columns.extend((0..tries).find_map(|step| {
                let off = GRID * (step as f64 + 0.5);
                let at = deck.column_of(x + inward.x * off, z + inward.z * off)?;
                (!deck.columns[at].bed.is_nan()).then_some(at)
            }));
        }
        columns.sort_unstable();
        columns.dedup();
        let stair = axis == 1 && from_the_head(deck, &mut columns);
        (!columns.is_empty()).then_some(Mouth {
            passage: joining.passage as usize,
            cell,
            other,
            deck: index,
            columns,
            way: [inward.x as f32, inward.z as f32],
            foot,
            stair,
        })
    }
}

/// A doorway's next speed: `came`, the speed of what comes up to it, `slope`, its face's.
fn through(was: f32, came: f32, slope: f32, deep: f32, dt: f32) -> f32 {
    // Slower water taken along slows it: without this a doorway is a pump.
    let taken = was.abs() * (was - came) / DX;
    let pushed = was - dt * (G * slope + taken);
    let drag = dt * G * ROUGHNESS * ROUGHNESS * pushed.abs() / (deep * deep.cbrt());
    (pushed / (1.0 + drag)).clamp(-FASTEST, FASTEST)
}

/// Water down a stairwell comes in at the stair's head and runs down its steps.
fn from_the_head(deck: &Deck, columns: &mut Vec<usize>) -> bool {
    let step = |at: &usize| deck.stair(*at).then(|| deck.columns[*at].bed);
    let Some(head) = columns.iter().filter_map(step).reduce(f32::max) else {
        return false;
    };
    columns.retain(|at| step(at).is_some_and(|bed| bed > head - HEAD));
    true
}

/// What would land here runs down the stair beside it (`inner_pours::off_the_stairs`).
fn by_a_stair(deck: &Deck, at: Vec3) -> bool {
    let by = |step: i32| step as f64 * GRID;
    let mut round = (-3..=3).flat_map(|a| (-3..=3).map(move |b| (by(a), by(b))));
    round.any(|(x, z)| {
        let column = deck.column_of(at.x + x, at.z + z);
        column.is_some_and(|column| deck.stair(column))
    })
}

fn dam(pool: &mut Pool, deck: &Deck, head: &Head, up: Vec3, seconds: f64) {
    let (from, to) = pool.window;
    let face = up.dot(head.face) as f32;
    for at in (0..deck.wide).flat_map(|j| deck.at(from, j)..deck.at(to - 1, j) + 1) {
        let (x, z) = (deck.x(at % deck.along), deck.z(at / deck.along));
        let deep = face - pool.bed[at];
        // Not what stands out of it, a boiler's top or a table's: wetted, it ran down their faces.
        if deep.is_nan() || deep <= 0.0 || !head.holds(x, z) {
            continue;
        }
        let Some(behind) = head.behind(x, z) else {
            pool.held[at] = pool.bed[at] + deep;
            continue;
        };
        let broken = (1.0 - behind / WAVE_WHITE).clamp(0.0, 1.0) as f32;
        let lumps = (x * 2.9 + seconds * 3.0).sin() * (z * 3.7 - seconds * 5.1).sin()
            + 0.6 * (x * 6.1 - z * 4.3 + seconds * 8.0).sin();
        let rears = WAVE_FOOT
            + (WAVE_CREST - WAVE_FOOT) * smoothstep(0.0, WAVE_STEEP, behind as f32)
            - (WAVE_CREST - 1.0) * smoothstep(WAVE_STEEP, 3.0 * WAVE_STEEP, behind as f32);
        let lumpy = WAVE_LUMPS * lumps as f32 * (0.3 + 0.7 * broken);
        pool.held[at] = pool.bed[at] + (deep * rears + lumpy).max(0.0);
        pool.foam[at] = pool.foam[at].max(broken.sqrt() * ragged(at));
        pool.stir[at] = pool.stir[at].max(broken);
    }
}

/// How white a broken column is of what it may be, unlike the next one's.
fn ragged(at: usize) -> f32 {
    0.5 + 0.5 * ((at * 7919 % 97) as f32 / 97.0)
}

/// The water a fall lands in, broken and full of air round where it strikes.
fn beat_white(pool: &mut Pool, deck: &Deck, landing: &Landing, spent: f32) {
    let wide = (LANDS_WIDE * landing.flow.max(0.0).sqrt()).clamp(LANDS_LEAST, LANDS_MOST);
    let hard = ((landing.flow * landing.speed) / LANDS_HARD).min(1.0) as f32;
    let reach = (2.0 * wide / GRID).ceil() as i32;
    for (a, b) in (-reach..=reach).flat_map(|a| (-reach..=reach).map(move |b| (a, b))) {
        let (dx, dz) = (a as f64 * GRID, b as f64 * GRID);
        let Some(at) = deck.column_of(landing.at.x + dx, landing.at.z + dz) else {
            continue;
        };
        if !pool.within(deck, at) || !pool.free(at) || pool.h[at] < SEEN {
            continue;
        }
        let white = hard.sqrt() * (-(dx * dx + dz * dz) / (wide * wide)).exp() as f32;
        let soon = 1.0 - (-LANDS_AT * spent).exp();
        pool.foam[at] += (white - pool.foam[at]).max(0.0) * soon;
        pool.stir[at] += (white - pool.stir[at]).max(0.0) * soon;
    }
}

/// Water leaving churns before its opening, or foam ends at the bulkhead as if ruled.
fn draw_off(pool: &mut Pool, deck: &Deck, mouth: &Mouth, spent: f32) {
    let soon = 1.0 - (-LANDS_AT * spent).exp();
    for &at in &mouth.columns {
        let (i, j) = (at % deck.along, at / deck.along);
        for back in 0..DRAWN_FROM {
            let (x, z) = (
                deck.x(i) + mouth.way[0] as f64 * GRID * back as f64,
                deck.z(j) + mouth.way[1] as f64 * GRID * back as f64,
            );
            let Some(here) = deck.column_of(x, z) else {
                break;
            };
            if !pool.within(deck, here) || !pool.free(here) || pool.h[here] < SEEN {
                break;
            }
            let white = POURED_WHITE * ragged(here) * (1.0 - back as f32 / DRAWN_FROM as f32);
            pool.foam[here] += (white - pool.foam[here]).max(0.0) * soon;
        }
    }
}

/// From water standing at `level` outside, over an opening's `foot`: elevations.
fn pour_in(
    pool: &mut Pool,
    open: &[usize],
    way: [f32; 2],
    each: f32,
    [level, foot]: [f32; 2],
    spent: f32,
) {
    if each <= 0.0 {
        return;
    }
    let white = (each / (spent * 0.25)).min(1.0);
    for &at in open {
        pool.h[at] += each;
        // Water already standing there holds it back: only the drop onto its face drives it.
        let head = level - foot.max(pool.face(at));
        let speed = (2.0 * G * head.clamp(0.05, 1.5)).sqrt().min(4.0);
        let hold = (each / pool.h[at].max(0.01)).clamp(0.0, 0.6);
        if way[0] != 0.0 {
            pool.u[at] += (way[0] * speed - pool.u[at]) * hold;
        }
        if way[1] != 0.0 {
            pool.v[at] += (way[1] * speed - pool.v[at]) * hold;
        }
        pool.foam[at] = (pool.foam[at] + white * spent * 4.0).min(POURED_WHITE.max(pool.foam[at]));
        pool.stir[at] = (pool.stir[at] + white * spent * 6.0).min(1.0);
    }
}

/// Lowest and highest elevations of a deck: its floor's and its top's.
fn span_of(deck: &Deck, up: Vec3) -> (f64, f64) {
    let (x0, x1) = (deck.x(0) * up.x, deck.x(deck.along - 1) * up.x);
    let (z0, z1) = (deck.z(0) * up.z, deck.z(deck.wide - 1) * up.z);
    (
        up.y * deck.floor + x0.min(x1) + z0.min(z1),
        up.y * deck.top + x0.max(x1) + z0.max(z1),
    )
}

fn holes_of(structure: &ShipStructure, decks: &[Deck], index: usize) -> Vec<Hole> {
    let deck = &decks[index];
    let within = index > 0 && decks[index - 1].cell == deck.cell;
    let mut found = Vec::new();
    for (at, column) in deck.columns.iter().enumerate() {
        if !column.hole || column.bed.is_nan() {
            continue;
        }
        let (x, z) = (deck.x(at % deck.along), deck.z(at / deck.along));
        let lower = if within {
            Some(index - 1)
        } else {
            let y = deck.floor - 0.4;
            let cell = structure.cells.iter().position(|cell| {
                (cell.low.x..cell.high.x).contains(&x)
                    && (cell.low.y..cell.high.y).contains(&y)
                    && (cell.low.z..cell.high.z).contains(&z)
            });
            cell.and_then(|cell| decks.iter().rposition(|deck| deck.cell == cell))
        };
        let opening = (!within).then(|| {
            structure.openings.iter().position(|o| {
                o.facing() == 1
                    && (o.centre.y - deck.floor).abs() < 1.0
                    && (x - o.centre.x).abs() <= o.size.x * 0.5
                    && (z - o.centre.z).abs() <= o.size.z * 0.5
            })
        });
        found.push(Hole {
            opening: opening.flatten(),
            at,
            cell: lower.map_or(-1, |lower| decks[lower].cell as i32),
            under: lower.and_then(|lower| Some((lower, decks[lower].column_of(x, z)?))),
        });
    }
    found
}

/// How far a deck is from the eye's feet, `off` metres along her.
fn apart(eye: f64, floor: f64, off: f64) -> f64 {
    (eye - 1.6 - floor).abs() + off.max(0.0) * ALONG
}

/// Of decks and how far each is, those of the `ROOMS_MOST` nearest rooms, in their own order.
fn in_nearest_rooms(mut found: Vec<(f64, usize)>, room_of: impl Fn(usize) -> usize) -> Vec<usize> {
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rooms: Vec<usize> = Vec::with_capacity(ROOMS_MOST);
    for &(_, deck) in &found {
        let room = room_of(deck);
        if rooms.len() < ROOMS_MOST && !rooms.contains(&room) {
            rooms.push(room);
        }
    }
    let mut decks: Vec<usize> = found.into_iter().map(|(_, deck)| deck).collect();
    decks.retain(|&deck| rooms.contains(&room_of(deck)));
    decks.sort_unstable();
    decks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flood_plan::Column;

    #[test]
    fn a_corridor_is_worked_out_as_far_as_it_is_seen_before_the_floors_under_it() {
        let ahead = apart(-4.3, -5.9, REACH);
        assert!(ahead < apart(-4.3, -8.6, 0.0), "{ahead}");
    }

    #[test]
    fn a_rooms_floors_take_one_place_and_come_together() {
        // The Titanic's F deck at 23.4 m, her grand stair's room 56 on two floors (ADR 0404).
        let rooms = [57, 64, 56, 56, 50, 63, 49];
        let found = [0.0, 0.4, 1.3, 2.6, 1.3, 2.9, 3.9];
        let found = found.into_iter().zip(0..).collect();
        assert_eq!(in_nearest_rooms(found, |deck| rooms[deck]), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_doorway_runs_no_faster_than_the_drop_over_it_pays_for() {
        for way in [1.0, -1.0] {
            let (came, drop) = (0.8, 0.1);
            let mut speed = 0.0;
            for _ in 0..1200 {
                speed = through(speed, way * came, -way * drop / DX, 1.0, 1.0 / 120.0);
            }
            let paid = (came * came + 2.0 * G * drop).sqrt();
            assert!(speed * way > came, "{speed} from {came}");
            assert!(speed * way < paid * 1.05, "{speed} over {paid}");
        }
    }

    /// A level floor with nothing on it, and its water, awake and dry.
    fn bare(along: usize, wide: usize) -> (Deck, Pool) {
        let column = Column {
            bed: 0.0,
            roof: 3.0,
            hole: false,
            edges: [0.0; 4],
        };
        let deck = Deck {
            cell: 0,
            low: [0, 0],
            along,
            wide,
            floor: 0.0,
            top: 3.0,
            columns: vec![column; along * wide],
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            strung: Vec::new(),
            east: vec![f32::NEG_INFINITY; along * wide],
            south: vec![f32::NEG_INFINITY; along * wide],
            ribs: Vec::new(),
        };
        let mut pool = Pool::new(along * wide);
        pool.bed.fill(0.0);
        pool.east.fill(f32::NEG_INFINITY);
        pool.south.fill(f32::NEG_INFINITY);
        pool.window = (0, along);
        pool.awake = true;
        (deck, pool)
    }

    #[test]
    fn a_head_of_water_runs_down_a_deck_as_a_wave_on_a_floor_still_dry() {
        let (deck, mut pool) = bare(100, 6);
        let head = Head {
            within: [Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.5, 1.0, 9.0)],
            face: Vec3::new(0.0, 1.8, 0.0),
            comes: Vec3::ZERO,
        };
        assert!(head.on(&deck));
        let mut reached = Vec::new();
        for _ in 0..3 {
            for _ in 0..(1.0 / STEP) as usize {
                dam(&mut pool, &deck, &head, Vec3::UP, 0.0);
                pool.step(&deck, STEP as f32);
            }
            let wet = (0..deck.along).filter(|&i| pool.h[deck.at(i, 3)] > 0.15);
            reached.push(deck.x(wet.max().expect("water")));
        }
        // Between a long wave's pace over that depth and a broken dam's front, twice it.
        let wave = (G as f64 * 1.8).sqrt();
        let pace = (reached[2] - reached[0]) / 2.0;
        assert!(
            (wave..2.0 * wave).contains(&pace),
            "{pace} m/s, {reached:?}"
        );
        assert!((pool.h[deck.at(2, 3)] - 1.8).abs() < 1e-3, "it is not held");
        assert!(pool.h[deck.at(99, 3)] < SEEN, "wet before the wave");
    }

    #[test]
    fn a_wave_that_comes_on_rears_white_behind_its_front_and_runs_clear_after() {
        let (deck, mut pool) = bare(100, 6);
        for seconds in [0.0, 0.7, 1.9] {
            let head = Head {
                within: [Vec3::new(12.0, -1.0, -1.0), Vec3::new(30.0, 1.0, 9.0)],
                face: Vec3::new(20.0, 2.0, 0.0),
                comes: Vec3::new(-6.0, 0.0, 0.0),
            };
            let at = |x: f64| deck.column_of(x, 0.6).expect("a column");
            pool.held.fill(f32::NAN);
            pool.foam.fill(0.0);
            pool.bed[at(18.0)] = 4.0;
            dam(&mut pool, &deck, &head, Vec3::UP, seconds);
            assert!(pool.held[at(11.5)].is_nan(), "held before its front");
            assert!(pool.held[at(18.0)].is_nan(), "a boiler's top is wet");
            let [foot, crest, after] = [12.1, 13.1, 24.0].map(|x| pool.held[at(x)]);
            assert!((0.4..1.3).contains(&foot), "{foot}");
            assert!((1.9..2.6).contains(&crest), "{crest}");
            assert!((1.8..2.2).contains(&after), "{after}");
            assert!(pool.foam[at(12.3)] > 0.45 && pool.foam[at(24.0)] == 0.0);
        }
    }

    #[test]
    fn a_fall_whitens_the_water_it_lands_in_and_no_dry_floor() {
        let (deck, _) = bare(40, 40);
        let landing = Landing {
            cell: 0,
            at: Vec3::new(deck.x(20), 0.2, deck.z(20)),
            flow: 0.5,
            speed: 6.0,
        };
        let whitened = |depth: f32| {
            let (_, mut pool) = bare(40, 40);
            pool.h.fill(depth);
            for _ in 0..60 {
                beat_white(&mut pool, &deck, &landing, 1.0 / 60.0);
            }
            (pool.foam[deck.at(20, 20)], pool.foam[deck.at(32, 20)])
        };
        let (under, off) = whitened(0.3);
        assert!(under > 0.9, "{under}");
        assert!(off < 0.01, "3 m off: {off}");
        assert_eq!(whitened(0.0), (0.0, 0.0));
    }
}
