//! What her running water throws up, breaking at a crest or striking a wall (ADR 0331).

use crate::flood_field::FloodField;
use crate::flood_plan::{Deck, GRID};
use crate::flood_pool::{Pool, SEEN};
use crate::gash_fx::System;
use crate::maths::{lerp, smoothstep, Draws, GRAVITY};
use crate::particles::{Drawn, Grain, ParticleSystem};
use crate::sprites::{Sprite, SpriteLook};
use crate::wet_bodies;
use glam::{Mat4, Vec2, Vec3, Vec4};

/// Metres from the eye to where it is looked for.
const NEAR: f32 = 8.0;
const LEAST: f32 = 0.015;
/// How beaten the water is, how fast (m/s) and how deep (m) it runs, from none thrown to most.
const BEATEN: [f32; 2] = [0.35, 0.9];
const RUNS: [f32; 2] = [0.6, 1.8];
const DEEP: [f32; 2] = [0.02, 0.15];
/// Metres a crest stands over the water about it, and what still flies where none does.
const CRESTS: [f32; 2] = [0.004, 0.035];
const NO_CREST: f32 = 0.4;
/// The field's foam from where a crest throws no froth to where all it throws has some.
const WHITE: [f32; 2] = [0.3, 0.65];
/// Metres deep, likewise: thrown off a sheet over a floor, lumps lie on it as petals.
const FROTHS: [f32; 2] = [0.15, 0.3];
/// The same off a wall struck: off a film it is a snowball on a dry floor.
const BLOWS: [f32; 2] = [0.06, 0.2];
/// Metres a second into a wall, from a lap to a blow, and the columns it is read over.
const STRIKES: [f32; 2] = [0.45, 1.5];
const RUN_UP: usize = 3;
/// Of its speed along a wall, what beaten water slaps into it with.
const SLAPS: f32 = 0.7;
/// Its froth, to a blow's 1: a slap is of drops, and its lumps lie on the water as confetti.
const SLAPS_WHITE: f32 = 0.45;
/// Metres off the eye from where a wall throws only drops to all its froth: near, lumps are flakes.
const WHITE_OFF: [f32; 2] = [1.6, 4.0];
const MOST: usize = 320;
/// A flood's front over a dry floor tumbles: from what m/s, and before how deep a bank (m).
const FRONT_RUNS: [f32; 2] = [0.5, 1.2];
const FRONT_BANKS: [f32; 2] = [0.02, 0.06];
/// Of its bank, how deep it runs over: whole, and none; of its speed, from what that is its own.
const FRONT_OVER: [f32; 2] = [0.25, 0.65];
const FRONT_OWN: f32 = 0.3;
/// How much faster its edge goes than its water; its froth, clumps a second and rise (m/s).
const FRONT_OUTRUNS: f32 = 1.8;
const FRONT_FROTH: f32 = 0.3;
const FRONT_CLUMPS: f32 = 16.0;
const FRONT_RISES: f32 = 1.5;
const FRONT_LEAST: f32 = 0.25;
/// Metres its tongues run ahead of its bays.
const FRONT_TONGUES: f32 = 0.26;
/// Of its speed, what it slaps a wall it runs by with, and how hard: softer, it is gone first.
const FRONT_SLAPS: f32 = 1.2;
const FRONT_PILES: f32 = 1.0;

/// Of the room left, what a step may fill: asked for more, every splash thins and none goes bare.
const FILLS: f32 = 0.25;
const BEADS_MOST: usize = 12000;
/// Clumps a second, off one column at its hardest: a crest, and a wall struck.
const CLUMPS: [f32; 2] = [5.0, 20.0];
const CLUMPS_MOST: usize = 1200;
/// Seconds a clump goes on leaving the water, and metres of its ridge it leaves from.
const LASTS: [f32; 2] = [0.18, 0.45];
const RIDGE: [f32; 2] = [0.12, 0.5];
/// Beads in one, from the softest to the hardest.
const BEADS: [f32; 2] = [24.0, 125.0];
/// How fast a clump leaves the water (m/s), at most: at a crest, and up a wall.
const RISES: [f32; 2] = [2.6, 3.8];
/// Metres a bead is wide, many small and few large.
const BEAD: [f32; 2] = [0.0028, 0.012];
/// Metres a lump of froth is wide, and its share of a bead's rise off the hardest blow.
const LUMP: [f32; 2] = [0.006, 0.045];
/// Of its width, a lump's near the eye, so many more of them, and metres off to where it is whole.
const LUMP_FINE: f32 = 0.5;
const FINE_OFF: [f32; 2] = [2.0, 4.5];
/// To a bead, where all is white.
const LUMPS: usize = 18;
const LUMPS_MOST: usize = 60000;
const LUMP_RISES: f32 = 1.15;
/// Metres under the field's level it leaves from: the ripples drawn may lie that far below it.
const LUMP_FROM: f32 = 0.025;
/// Its cover, the largest's share of it, and the share of its life it is whole for.
const LUMP_WHITE: f32 = 0.7;
const LUMP_LARGE: f32 = 0.7;
const LUMP_GOES: f32 = 0.6;
/// Seconds of its way it is drawn out over, and m/s each goes aside: all one way, they are a comb.
const LUMP_STREAK: f32 = 0.016;
const LUMP_ASIDE: f32 = 1.6;
/// Of the smallest's speed, the largest's: as fast, clots fly clear of the rest, each a disc.
const LUMP_HEAVY: f32 = 0.25;
/// Metres from the eye over which it comes to its whole cover: nearer, each is a flake of its own.
const LUMP_NEAR: [f32; 2] = [1.2, 3.6];
/// Torn sheets and puffs of mist to a bead, where all is white, and metres each is wide.
const SHEETS: f32 = 0.3;
const SHEET: [f32; 2] = [0.07, 0.26];
const SHEETS_MOST: usize = 400;
/// Metres from the eye over which one comes to its whole cover: nearer, it is a comb of scratches.
const SHEET_NEAR: [f32; 2] = [1.8, 3.6];
const PUFFS: f32 = 0.09;
const PUFF: [f32; 2] = [0.14, 0.42];
const PUFFS_MOST: usize = 300;
/// Metres to where its grains are as fine as they come: past it fewer, wider ones cover as much.
const FINE_TO: f32 = 2.5;
const COARSEST: f32 = 2.5;
/// Seconds of its way a bead is drawn out over.
const STREAK: f32 = 0.006;
/// Linear, strength as alpha.
const DROP: Vec4 = Vec4::new(0.93, 0.96, 0.98, 1.0);
const HAZE: Vec4 = Vec4::new(0.9, 0.94, 0.96, 0.17);

/// A column throwing water, in whichever space `to` took it to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub at: Vec3,
    pub up: Vec3,
    /// Where the water goes, m/s; off the wall where it struck one.
    pub way: Vec3,
    /// Unit, level: the line it breaks along.
    pub ridge: Vec3,
    /// 0 to 1.
    pub hard: f32,
    /// The share of its drops that go with a lump of froth.
    pub froth: f32,
    pub struck: bool,
    /// Off the front of a flood running over a dry floor.
    pub leads: bool,
}

impl Burst {
    pub fn to(&self, world: Mat4) -> Burst {
        Burst {
            at: world.transform_point3(self.at),
            up: world.transform_vector3(self.up),
            way: world.transform_vector3(self.way),
            ridge: world.transform_vector3(self.ridge),
            ..*self
        }
    }
}

/// In her ship space, the hardest first.
pub fn bursts(field: &FloodField, eye: Vec3) -> Vec<Burst> {
    let up = Vec3::new(field.up.x as f32, field.up.y as f32, field.up.z as f32);
    let mut found: Vec<Burst> = field
        .awake()
        .flat_map(|(_, deck, pool)| on_deck(deck, pool, up, eye))
        .collect();
    found.sort_by(|a, b| b.hard.total_cmp(&a.hard));
    found.truncate(MOST);
    found
}

fn comes_on(speed: impl Fn(usize) -> Option<f32>) -> f32 {
    (0..RUN_UP).map_while(speed).fold(0.0, f32::max)
}

/// Metres a column's water stands over its neighbours'.
fn crest(deck: &Deck, pool: &Pool, i: usize, j: usize) -> f32 {
    let c = deck.at(i, j);
    let level = |c: usize| (pool.h[c] > LEAST).then(|| deck.columns[c].bed + pool.h[c]);
    let beside = [
        (i > 0).then(|| c - 1),
        (i + 1 < deck.along).then(|| c + 1),
        (j > 0).then(|| c - deck.along),
        (j + 1 < deck.wide).then(|| c + deck.along),
    ];
    let own = deck.columns[c].bed + pool.h[c];
    let levels = beside.into_iter().flatten().filter_map(level);
    let (sum, count) = levels.fold((0.0, 0), |(sum, count), at| (sum + at, count + 1));
    if count < 2 {
        0.0
    } else {
        own - sum / count as f32
    }
}

/// Metres a front's edge runs on there: in tongues, each going on as it runs, or it is a hem.
pub(crate) fn tongue(at: Vec2, flow: Vec2) -> f32 {
    let ragged = |along: f32, across: f32| {
        let wide = (8.1 * across + 1.5 * (0.9 * along).sin()).sin();
        let some = (4.3 * across - 1.1 * along + 2.0).sin();
        let small = (19.0 * across + 2.0 * (1.7 * along + 1.0).sin()).sin();
        smoothstep(-0.9, 1.1, 0.6 * wide + 0.4 * some + 0.3 * small)
    };
    let share = flow.x * flow.x / flow.length_squared().max(1e-6);
    FRONT_TONGUES * lerp(ragged(at.y, at.x + 5.0), ragged(at.x, at.y), share)
}

/// The speed a flow mostly runs at along her lattice (m/s), and its step from column to column.
pub(crate) fn way([u, v]: [f32; 2]) -> (f32, (isize, isize)) {
    if u.abs() > v.abs() {
        (u, (u.signum() as isize, 0))
    } else {
        (v, (0, v.signum() as isize))
    }
}

/// How hard a column tumbles as a flood's front: dry floor before it, a bank of water behind.
pub(crate) fn front(deck: &Deck, pool: &Pool, i: usize, j: usize) -> Option<f32> {
    let [u, v] = pool.flow(deck, i, j);
    if u.abs().max(v.abs()) < FRONT_RUNS[0] {
        return None;
    }
    let (along, step) = way([u, v]);
    let there = |k: isize| {
        let (i, j) = (
            i.checked_add_signed(k * step.0)?,
            j.checked_add_signed(k * step.1)?,
        );
        let c = (i < deck.along && j < deck.wide).then(|| deck.at(i, j))?;
        pool.bed[c].is_finite().then_some(c)
    };
    // A dry room beyond a wall is no floor before it.
    let level = pool.bed[deck.at(i, j)] + pool.h[deck.at(i, j)];
    let runs_to = |from: usize, to: usize| {
        let sills = if step.0 == 0 { &pool.south } else { &pool.east };
        sills[from.min(to)] < level
    };
    let next = there(1).filter(|&c| runs_to(deck.at(i, j), c))?;
    let after = there(2).filter(|&c| runs_to(next, c));
    let bank = pool.h[there(-1)?];
    // Two that meet would both end in a frame: a thin water not running with it is as good as dry.
    let lies = |c: usize| {
        let [u, v] = pool.flow(deck, c % deck.along, c / deck.along);
        let on = u * step.0 as f32 + v * step.1 as f32;
        if pool.h[c] < SEEN {
            0.0
        } else if on < FRONT_OWN * along.abs() {
            pool.h[c] / bank.max(SEEN)
        } else {
            f32::INFINITY
        }
    };
    let over = after.map_or(f32::INFINITY, lies).min(lies(next));
    let hard = smoothstep(FRONT_RUNS[0], FRONT_RUNS[1], along.abs())
        * smoothstep(FRONT_BANKS[0], FRONT_BANKS[1], bank)
        * (1.0 - smoothstep(FRONT_OVER[0], FRONT_OVER[1], over));
    (hard > 0.02).then_some(hard)
}

fn on_deck(deck: &Deck, pool: &Pool, up: Vec3, eye: Vec3) -> Vec<Burst> {
    let mut found = Vec::new();
    if !(deck.floor as f32 - 0.5..deck.top as f32 + 0.5).contains(&eye.y) {
        return found;
    }
    let grid = GRID as f32;
    let reach = |from: f32, low: i32, count: usize| {
        let first = |at: f32| ((at / grid).floor() as i64 - i64::from(low)).clamp(0, count as i64);
        first(from - NEAR) as usize..first(from + NEAR) as usize
    };
    let (nx, nz) = (deck.along, deck.wide);
    // A pillar, or her side, is a column no water stands in.
    let wall = |sill: f32, beyond: usize| sill == f32::INFINITY || pool.bed[beyond].is_infinite();
    for j in reach(eye.z, deck.low[1], nz) {
        for i in reach(eye.x, deck.low[0], nx) {
            let c = deck.at(i, j);
            if !pool.within(deck, c) || pool.h[c] < LEAST {
                continue;
            }
            let column = &deck.columns[c];
            let level = Vec3::new(deck.x(i) as f32, column.bed + pool.h[c], deck.z(j) as f32);
            let deep = smoothstep(DEEP[0], DEEP[1], pool.h[c]);
            let [u, v] = pool.flow(deck, i, j);
            let flow = Vec3::new(u, 0.0, v);
            let beaten = smoothstep(BEATEN[0], BEATEN[1], pool.stir[c]);
            // Over dark water lumps hang as scraps of paper.
            let white = smoothstep(WHITE[0], WHITE[1], pool.foam[c])
                * smoothstep(FROTHS[0], FROTHS[1], pool.h[c]);
            let hard = beaten * smoothstep(RUNS[0], RUNS[1], flow.length()) * deep;
            if hard > 0.02 {
                let crested = smoothstep(CRESTS[0], CRESTS[1], crest(deck, pool, i, j));
                found.push(Burst {
                    at: level,
                    up,
                    way: flow,
                    ridge: up.cross(flow).normalize_or(Vec3::X),
                    hard: hard * lerp(NO_CREST, 1.0, crested),
                    froth: white,
                    struck: false,
                    leads: false,
                });
            }
            let leads = front(deck, pool, i, j);
            if let Some(tumbles) = leads {
                let runs = tongue(Vec2::new(level.x, level.z), Vec2::new(u, v));
                found.push(Burst {
                    at: level + flow.normalize_or_zero() * runs,
                    up,
                    // Its edge outruns its water, and what it throws goes with the edge.
                    way: flow * FRONT_OUTRUNS,
                    ridge: up.cross(flow).normalize_or(Vec3::X),
                    hard: tumbles * beaten * lerp(FRONT_LEAST, 1.0, runs / FRONT_TONGUES),
                    froth: FRONT_FROTH
                        * smoothstep(WHITE[0], WHITE[1], pool.foam[c])
                        * smoothstep(WHITE_OFF[0], WHITE_OFF[1], level.distance(eye)).max(0.3),
                    struck: false,
                    leads: true,
                });
            }
            // The field slows it in the last column: how it comes on is read over its run up.
            let on = |k: usize| (k < i).then(|| pool.u[c - 1 - k]);
            let back = |k: usize| (i + k < nx).then(|| -pool.u[c + k]);
            let down = |k: usize| (k < j).then(|| pool.v[c - (1 + k) * nx]);
            let away = |k: usize| (j + k < nz).then(|| -pool.v[c + k * nx]);
            let half = grid * 0.5;
            let (west, east) = (level.x - column.edges[0], column.edges[1] - level.x);
            let (north, south) = (level.z - column.edges[2], column.edges[3] - level.z);
            let sides = [
                (i > 0 && i + 1 < nx && wall(pool.east[c], c + 1))
                    .then(|| (Vec3::X, east, comes_on(on))),
                (i > 0 && wall(pool.east[c - 1], c - 1))
                    .then(|| (Vec3::NEG_X, west, comes_on(back))),
                (j > 0 && j + 1 < nz && wall(pool.south[c], c + nx))
                    .then(|| (Vec3::Z, south, comes_on(down))),
                (j > 0 && wall(pool.south[c - nx], c - nx))
                    .then(|| (Vec3::NEG_Z, north, comes_on(away))),
            ];
            for (way, off, speed) in sides.into_iter().flatten() {
                let by = flow - way * flow.dot(way);
                // Shallow, a front still piles up on a wall: by its depth alone it is cut off there.
                let piles = leads.unwrap_or(0.0);
                let slaps = (SLAPS * beaten).max(FRONT_SLAPS * piles) * by.length();
                let struck = speed.max(slaps);
                let hard =
                    smoothstep(STRIKES[0], STRIKES[1], struck) * deep.max(FRONT_PILES * piles);
                if hard > 0.02 {
                    // Along her water's own level, which her list leans off her decks'.
                    let level_way = way - Vec3::Y * (up.dot(way) / up.y);
                    found.push(Burst {
                        at: level + level_way * (off.clamp(0.0, half) - 0.04),
                        up,
                        way: by * (slaps / struck).max(FRONT_OUTRUNS * piles) - way * struck * 0.35,
                        ridge: up.cross(way).normalize_or(Vec3::X),
                        hard,
                        froth: (lerp(SLAPS_WHITE * white, 1.0, (speed / struck).clamp(0.0, 1.0))
                            * smoothstep(BLOWS[0], BLOWS[1], pool.h[c]))
                        .max(SLAPS_WHITE * piles)
                            * smoothstep(WHITE_OFF[0], WHITE_OFF[1], level.distance(eye)),
                        struck: true,
                        leads: false,
                    });
                }
            }
        }
    }
    found
}

/// Water leaving along a ridge for a moment, its first the fastest.
#[derive(Clone, Copy)]
struct Clump {
    at: Vec3,
    up: Vec3,
    aside: Vec3,
    along: Vec3,
    way: Vec3,
    /// m/s, and half its ridge, m.
    rises: f32,
    half: f32,
    beads: f32,
    froth: f32,
    /// Its froth's share of its beads' rise.
    heaves: f32,
    age: f32,
    lasts: f32,
    seed: f32,
}

impl Clump {
    /// How much of its rise it has `across` its ridge, -1 to 1: fingers, low at both ends.
    fn finger(&self, across: f32) -> f32 {
        let wave = |count: f32, off: f32| (across * count + self.seed * off).sin();
        (1.0 - 0.7 * across * across) * (0.75 + 0.2 * wave(3.1, 1.0) + 0.25 * wave(7.3, 2.7))
    }

    /// How much wider than the finest its grains are, seen from `eye`.
    fn coarse(&self, eye: Vec3) -> f32 {
        (self.at.distance(eye) / FINE_TO).clamp(1.0, COARSEST)
    }

    /// Beads it asks to throw in `seconds`, most of them early.
    fn due(&self, eye: Vec3, seconds: f32) -> f32 {
        let pace = lerp(1.6, 0.4, self.age / self.lasts);
        self.beads / self.coarse(eye).powi(2) * seconds / self.lasts * pace
    }
}

pub struct FloodSpray {
    beads: ParticleSystem,
    /// The white of what breaks: without it the drops fly off water that never tore.
    lumps: ParticleSystem,
    /// What the lumps tear from, and what hangs after them.
    sheets: ParticleSystem,
    puffs: ParticleSystem,
    clumps: Vec<Clump>,
    random: Draws,
    /// Its grains' own: drawn with the clumps', a grain more moves every splash after it.
    strewn: Draws,
    eye: Vec3,
}

impl FloodSpray {
    pub fn new(seed: u64) -> FloodSpray {
        let mut beads = wet_bodies::settings(seed, System::StreamInside);
        beads.max_particles = BEADS_MOST;
        beads.drawn = Drawn::Stretch {
            velocity_scale: STREAK,
            length_scale: 1.0,
        };
        let mut lumps = wet_bodies::settings(seed ^ 0xF07, System::WaterInside);
        lumps.max_particles = LUMPS_MOST;
        // Not drawn out, they are round and all alike: snow.
        lumps.drawn = Drawn::Stretch {
            velocity_scale: LUMP_STREAK,
            length_scale: 1.0,
        };
        let mut sheets = wet_bodies::settings(seed ^ 0x5EE7, System::WaterInside);
        sheets.max_particles = SHEETS_MOST;
        let mut puffs = System::MistInside.settings(seed ^ 0x3157);
        puffs.max_particles = PUFFS_MOST;
        // No wind blows in her rooms.
        puffs.force_over_lifetime = None;
        FloodSpray {
            beads: ParticleSystem::new(beads),
            lumps: ParticleSystem::new(lumps),
            sheets: ParticleSystem::new(sheets),
            puffs: ParticleSystem::new(puffs),
            clumps: Vec::new(),
            random: Draws::new(seed ^ 0x9A11),
            strewn: Draws::new(seed ^ 0x57E3),
            eye: Vec3::ZERO,
        }
    }

    pub fn clear(&mut self) {
        self.beads.clear();
        self.lumps.clear();
        self.sheets.clear();
        self.puffs.clear();
        self.clumps.clear();
    }

    pub fn count(&self) -> usize {
        let grains = [&self.beads, &self.lumps, &self.sheets, &self.puffs];
        grains.into_iter().map(ParticleSystem::count).sum()
    }

    /// `bursts` in the world.
    pub fn step(&mut self, bursts: &[Burst], eye: Vec3, seconds: f32) {
        self.eye = eye;
        self.beads.advance(seconds);
        self.lumps.advance(seconds);
        self.sheets.advance(seconds);
        self.puffs.advance(seconds);
        for burst in bursts {
            let near = 1.0 - (burst.at.distance(eye) / (NEAR * 1.5)).powi(2);
            // Squared: most of a torrent only runs, and its worst places burst.
            let due = burst.hard * burst.hard * near.max(0.0) * seconds;
            let clumps = if burst.leads {
                FRONT_CLUMPS
            } else {
                CLUMPS[usize::from(burst.struck)]
            };
            if self.random.share() < due * clumps {
                self.break_out(burst);
            }
        }
        let mut clumps = std::mem::take(&mut self.clumps);
        let (mut beads, mut lumps) = (0.0, 0.0);
        for clump in &clumps {
            let due = clump.due(eye, seconds);
            beads += due;
            lumps += due * clump.froth * LUMPS as f32;
        }
        let holds = |grains: &ParticleSystem, asked: f32| {
            (FILLS * grains.room() as f32 / asked.max(1.0)).min(1.0)
        };
        let thins = holds(&self.beads, beads).min(holds(&self.lumps, lumps));
        for clump in &mut clumps {
            self.pour_out(clump, thins, seconds);
            clump.age += seconds;
            clump.at += clump.way * seconds;
        }
        clumps.retain(|clump| clump.age < clump.lasts);
        self.clumps = clumps;
    }

    fn break_out(&mut self, burst: &Burst) {
        let half = GRID as f32 * 0.5;
        let aside = burst.ridge;
        let along = aside.cross(burst.up);
        let mut share = || self.random.share();
        let hard = burst.hard * lerp(0.5, 1.0, share());
        let back = if burst.struck { 0.0 } else { half };
        let at = burst.at
            + aside * ((share() * 2.0 - 1.0) * half)
            + along * ((share() * 2.0 - 1.0) * back);
        let way = burst.way + aside * (share() - 0.5) * 0.6;
        let seed = share() * 40.0;
        if self.clumps.len() < CLUMPS_MOST {
            self.clumps.push(Clump {
                at,
                up: burst.up,
                aside,
                along,
                way,
                rises: if burst.leads {
                    FRONT_RISES
                } else {
                    RISES[usize::from(burst.struck)]
                } * hard.sqrt()
                    * lerp(0.6, 1.0, share()),
                half: 0.5 * lerp(RIDGE[0], RIDGE[1], share()),
                beads: lerp(BEADS[0], BEADS[1], hard),
                froth: burst.froth,
                heaves: LUMP_RISES * hard,
                age: 0.0,
                lasts: lerp(LASTS[0], LASTS[1], share()),
                seed,
            });
        }
    }

    fn pour_out(&mut self, clump: &Clump, thins: f32, seconds: f32) {
        let mut share = || self.strewn.share();
        let through = clump.age / clump.lasts;
        let far = clump.coarse(self.eye);
        let due = thins * clump.due(self.eye, seconds);
        let count = due.floor() as usize + usize::from(share() < due.fract());
        for _ in 0..count {
            let across = share() * 2.0 - 1.0;
            let up = clump.rises
                * clump.finger(across).max(0.1)
                * lerp(1.0, 0.45, through)
                * lerp(0.35, 1.1, share().sqrt());
            let strays = clump.aside * (share() - 0.5) + clump.along * (share() - 0.5);
            let fans = clump.aside * (across * 0.5);
            let velocity =
                clump.up * up + clump.way * lerp(0.8, 1.25, share()) + fans + strays * 0.7;
            let from = clump.at + clump.aside * (across * clump.half) + strays * 0.06;
            self.beads.emit_one(Grain {
                position: from + velocity * (share() * seconds),
                velocity,
                size: far * lerp(BEAD[0], BEAD[1], share().powi(3)),
                life: (2.0 * up / GRAVITY).max(0.08),
                rotation: Some(share() * 360.0),
                seed: None,
            });
            let thrown = Grain {
                position: from - clump.up * LUMP_FROM,
                velocity: clump.up * (up * clump.heaves * 0.9) + clump.way + fans * 0.5 + strays,
                size: lerp(SHEET[0], SHEET[1], share().powi(2)),
                life: (2.0 * up * clump.heaves / GRAVITY).clamp(0.12, 0.7),
                rotation: Some(share() * 360.0),
                seed: None,
            };
            let off = from.distance(self.eye);
            if share() < SHEETS * far * far * clump.froth && off > SHEET_NEAR[0] {
                self.sheets.emit_one(thrown);
            }
            // Only a hard blow makes mist: off a soft one it hangs there as smoke.
            if share() < PUFFS * far * far * clump.froth * clump.heaves.powi(2) {
                self.puffs.emit_one(Grain {
                    velocity: thrown.velocity * 0.45,
                    size: lerp(PUFF[0], PUFF[1], share()),
                    life: lerp(0.35, 0.8, share()),
                    ..thrown
                });
            }
            if off < LUMP_NEAR[0] {
                continue;
            }
            let fine = lerp(LUMP_FINE, 1.0, smoothstep(FINE_OFF[0], FINE_OFF[1], off));
            for _ in 0..(LUMPS as f32 / fine) as usize {
                if share() >= clump.froth {
                    continue;
                }
                // Most barely leave: all as fast, they fly off the water as one flat cloud.
                let large = share();
                let flies = lerp(1.0, LUMP_HEAVY, large.powi(2));
                let up = up * clump.heaves * lerp(0.08, 1.6, share().powf(1.3)) * flies;
                let size = far * fine * lerp(LUMP[0], LUMP[1], large.powi(3));
                let strays = clump.aside * (share() - 0.5) + clump.along * (share() - 0.5);
                let way = clump.way * lerp(0.6, 1.1, share());
                let velocity = clump.up * up + way + (fans * 0.5 + strays * LUMP_ASIDE) * flies;
                let from = from + strays * 0.09 - clump.up * LUMP_FROM;
                self.lumps.emit_one(Grain {
                    position: from + velocity * (share() * seconds),
                    velocity,
                    size,
                    life: (2.0 * up / GRAVITY).max(0.12),
                    rotation: Some(share() * 360.0),
                    seed: None,
                });
            }
        }
    }

    pub fn sprites(&self, out: &mut Vec<Sprite>) {
        for (grains, look, colour) in [
            (&self.puffs, SpriteLook::Mist, HAZE),
            (&self.sheets, SpriteLook::Splash, DROP),
        ] {
            let settings = grains.settings();
            out.extend(grains.particles().iter().filter_map(|g| {
                let off = g.position.distance(self.eye);
                let near = match look {
                    SpriteLook::Splash => smoothstep(SHEET_NEAR[0], SHEET_NEAR[1], off),
                    _ => 1.0,
                };
                let colour = colour.truncate().extend(colour.w * near);
                (near > 0.0).then(|| Sprite::of(g, settings, None, None, colour, look, true))
            }));
        }
        let settings = self.lumps.settings();
        out.extend(self.lumps.particles().iter().map(|g| {
            // Whole to its end, or large and alone, a lump is a snowflake.
            let left = 1.0 - smoothstep(LUMP_GOES, 1.0, g.age());
            let large = (g.size(settings) / LUMP[1]).min(1.0);
            let near = smoothstep(LUMP_NEAR[0], LUMP_NEAR[1], g.position.distance(self.eye));
            let cover = LUMP_WHITE * left * near * lerp(1.0, LUMP_LARGE, large);
            let colour = DROP.truncate().extend(cover);
            Sprite::of(g, settings, None, None, colour, SpriteLook::Froth, true)
        }));
        let settings = self.beads.settings();
        let beads = self.beads.particles().iter();
        out.extend(
            beads.map(|g| Sprite::of(g, settings, None, None, DROP, SpriteLook::Stream, true)),
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::flood_plan::Column;

    pub(crate) const SIDE: usize = 12;
    const EYE: Vec3 = Vec3::new(1.5, 1.6, 1.5);

    /// A walled room of water running at `flow` (m/s), as beaten as can be.
    pub(crate) fn room(flow: [f32; 2]) -> (Deck, Pool) {
        let grid = GRID as f32;
        let columns = (0..SIDE * SIDE).map(|at| {
            let (x, z) = ((at % SIDE) as f32 * grid, (at / SIDE) as f32 * grid);
            Column {
                bed: 0.0,
                roof: 3.0,
                hole: false,
                edges: [x, x + grid, z, z + grid],
            }
        });
        let deck = Deck {
            cell: 0,
            low: [0, 0],
            along: SIDE,
            wide: SIDE,
            floor: 0.0,
            top: 3.0,
            columns: columns.collect(),
            under_stairs: Vec::new(),
            stairs: Vec::new(),
            strung: Vec::new(),
            east: vec![f32::NEG_INFINITY; SIDE * SIDE],
            south: vec![f32::NEG_INFINITY; SIDE * SIDE],
            ribs: Vec::new(),
        };
        let mut pool = Pool::new(SIDE * SIDE);
        pool.bed.fill(0.0);
        pool.h.fill(0.3);
        pool.east.fill(f32::NEG_INFINITY);
        pool.south.fill(f32::NEG_INFINITY);
        pool.u.fill(flow[0]);
        pool.v.fill(flow[1]);
        pool.stir.fill(1.0);
        pool.window = (0, SIDE);
        pool.awake = true;
        for k in 0..SIDE {
            for (i, j) in [(0, k), (SIDE - 1, k), (k, 0), (k, SIDE - 1)] {
                let at = deck.at(i, j);
                pool.bed[at] = f32::INFINITY;
                pool.h[at] = 0.0;
            }
        }
        (deck, pool)
    }

    #[test]
    fn a_crest_throws_lumps_off_deep_white_water_and_none_off_dark_or_shallow() {
        let (deck, mut pool) = room([2.0, 0.0]);
        let froth = |pool: &Pool| {
            let found = on_deck(&deck, pool, Vec3::Y, EYE);
            let open = found.iter().filter(|b| !b.struck);
            open.map(|b| b.froth).fold(0.0, f32::max)
        };
        assert_eq!(froth(&pool), 0.0);
        pool.foam.fill(0.7);
        assert!(froth(&pool) > 0.99);
        pool.h.iter_mut().for_each(|h| *h *= 0.4);
        assert_eq!(froth(&pool), 0.0);
    }

    #[test]
    fn water_strikes_the_wall_it_runs_into_and_slaps_those_it_runs_by() {
        let (deck, mut pool) = room([2.0, 0.0]);
        let found = on_deck(&deck, &pool, Vec3::Y, EYE + Vec3::X * 5.0);
        let wall = (SIDE - 1) as f32 * GRID as f32;
        let (into, by): (Vec<&Burst>, Vec<&Burst>) = found
            .iter()
            .filter(|b| b.struck)
            .partition(|b| b.ridge.x.abs() < 0.5);
        assert_eq!(into.len(), SIDE - 2, "one a column along it");
        for burst in &into {
            assert!((burst.at.x - wall).abs() < 0.06, "{}", burst.at);
            assert!(burst.way.x < 0.0, "thrown back off it: {}", burst.way);
            assert_eq!(burst.froth, 1.0);
        }
        assert!(!by.is_empty());
        for burst in by {
            let off = burst.at.z - wall * 0.5;
            assert!(burst.way.x > 0.0, "on with the water: {}", burst.way);
            assert!(burst.way.z * off < 0.0, "and off it: {}", burst.way);
            assert!(burst.hard < into[0].hard && burst.froth < 1.0);
        }
        pool.stir.fill(0.0);
        let smooth = on_deck(&deck, &pool, Vec3::Y, EYE);
        let mut near = smooth.iter().filter(|b| b.struck);
        assert!(
            near.clone().all(|b| b.froth < 0.7),
            "drops alone by the eye"
        );
        assert_eq!(near.by_ref().count(), SIDE - 2);
        pool.h.iter_mut().for_each(|h| *h = h.min(0.05));
        let film = on_deck(&deck, &pool, Vec3::Y, EYE + Vec3::X * 5.0);
        assert!(film.iter().any(|b| b.struck));
        assert!(film.iter().all(|b| b.froth == 0.0), "drops alone off it");
    }

    #[test]
    fn still_water_throws_nothing_and_a_crest_the_most() {
        let (deck, still) = room([0.0, 0.0]);
        assert!(on_deck(&deck, &still, Vec3::Y, EYE).is_empty());
        let (deck, mut running) = room([2.0, 0.0]);
        let crest = deck.at(5, 5);
        running.h[crest] += 0.08;
        let found = on_deck(&deck, &running, Vec3::Y, EYE);
        let open = found.iter().filter(|b| !b.struck);
        let hardest = open.max_by(|a, b| a.hard.total_cmp(&b.hard)).expect("some");
        assert!((hardest.at.y - running.h[crest]).abs() < 1e-4);
    }

    #[test]
    fn a_fast_front_tumbles_over_a_dry_floor_and_not_against_a_wall_with_one_beyond() {
        let leads = |deck: &Deck, pool: &Pool| -> Vec<f32> {
            let found = on_deck(deck, pool, Vec3::Y, EYE).into_iter();
            found.filter(|b| b.leads).map(|b| b.at.x).collect()
        };
        let (deck, mut pool) = room([1.5, 0.0]);
        assert!(leads(&deck, &pool).is_empty(), "no floor is dry");
        for (i, j) in (6..SIDE).flat_map(|i| (0..SIDE).map(move |j| (i, j))) {
            pool.h[deck.at(i, j)] = 0.0;
        }
        let at = leads(&deck, &pool);
        assert!(!at.is_empty());
        let edge = 6.0 * GRID as f32;
        assert!(
            at.iter()
                .all(|x| (edge - 0.5..edge + FRONT_TONGUES).contains(x)),
            "at its edge, or its tongues': {at:?}"
        );
        for j in 0..SIDE {
            pool.east[deck.at(5, j)] = f32::INFINITY;
        }
        assert!(leads(&deck, &pool).is_empty(), "a wall stands there");
        let (deck, mut creeping) = room([0.3, 0.0]);
        for (i, j) in (6..SIDE).flat_map(|i| (0..SIDE).map(move |j| (i, j))) {
            creeping.h[deck.at(i, j)] = 0.0;
        }
        assert!(leads(&deck, &creeping).is_empty(), "it only creeps");
    }

    #[test]
    fn a_front_runs_on_over_thin_water_that_comes_to_meet_it_and_not_into_deep() {
        let tumbles = |deep: f32, u: f32| {
            let (deck, mut pool) = room([1.5, 0.0]);
            let bank = pool.h[deck.at(4, SIDE / 2)];
            for (i, j) in (6..SIDE).flat_map(|i| (0..SIDE).map(move |j| (i, j))) {
                pool.h[deck.at(i, j)] = deep * bank;
                pool.u[deck.at(i, j)] = u;
            }
            front(&deck, &pool, 5, SIDE / 2).unwrap_or(0.0)
        };
        let dry = tumbles(0.0, 0.0);
        assert!(dry > 0.5, "{dry}");
        assert_eq!(tumbles(0.2, -0.9), dry, "it meets a film");
        assert!(
            (0.05..dry).contains(&tumbles(0.45, -0.9)),
            "less as it deepens"
        );
        assert_eq!(tumbles(0.8, -0.9), 0.0, "as deep as it is");
        assert_eq!(tumbles(0.2, 1.5), 0.0, "its own water before it");
    }

    #[test]
    fn a_front_slaps_the_wall_it_runs_by_however_shallow() {
        let slaps = |dry: bool| {
            let (deck, mut pool) = room([1.5, 0.0]);
            pool.h.fill(0.05);
            pool.stir.fill(0.0);
            let beyond = |at: usize| dry && at % SIDE > 5;
            (0..SIDE * SIDE)
                .filter(|&at| beyond(at))
                .for_each(|at| pool.h[at] = 0.0);
            let found = on_deck(&deck, &pool, Vec3::Y, EYE).into_iter();
            let by = found.filter(|b| b.struck && b.ridge.z.abs() < 0.1 && b.at.x < 1.6);
            by.map(|b| b.hard).fold(0.0, f32::max)
        };
        let (front, running) = (slaps(true), slaps(false));
        assert!(front > 0.5 && front > 4.0 * running, "{front}, {running}");
    }

    #[test]
    fn a_wall_struck_throws_drops_up_that_all_fall_back() {
        let burst = Burst {
            at: Vec3::ZERO,
            up: Vec3::Y,
            way: Vec3::NEG_X,
            ridge: Vec3::Z,
            hard: 1.0,
            froth: 1.0,
            struck: true,
            leads: false,
        };
        let eye = Vec3::new(3.0, 1.6, 0.0);
        let mut spray = FloodSpray::new(1);
        let mut most = 0;
        for _ in 0..120 {
            spray.step(&[burst], eye, 1.0 / 60.0);
            most = most.max(spray.count());
        }
        assert!(most > 100, "{most}");
        for _ in 0..150 {
            spray.step(&[], eye, 1.0 / 60.0);
        }
        assert_eq!(spray.count(), 0);
    }

    fn a_corridor_struck() -> Vec<Burst> {
        let walls = (0..120).map(|k| Burst {
            at: Vec3::new(k as f32 * 0.05, 0.0, if k % 2 == 0 { 1.0 } else { -1.0 }),
            up: Vec3::Y,
            way: Vec3::X,
            ridge: Vec3::X,
            hard: 0.8,
            froth: 0.7,
            struck: true,
            leads: false,
        });
        walls.collect()
    }

    #[test]
    fn a_corridor_struck_all_along_leaves_no_wall_bare() {
        let mut spray = FloodSpray::new(1);
        for step in 0..240 {
            spray.step(&a_corridor_struck(), Vec3::new(0.0, 1.0, 0.0), 1.0 / 60.0);
            assert!(spray.clumps.len() < CLUMPS_MOST, "step {step}");
            assert!(spray.lumps.room() > 0 && spray.beads.room() > 0, "{step}");
        }
    }

    #[test]
    fn no_torn_sheet_is_drawn_by_the_eye() {
        let sheets = |off: f32| {
            let mut spray = FloodSpray::new(1);
            let eye = Vec3::new(0.0, 0.5, 1.0 + off);
            for _ in 0..60 {
                spray.step(&a_corridor_struck()[..1], eye, 1.0 / 60.0);
            }
            let mut drawn = Vec::new();
            spray.sprites(&mut drawn);
            drawn.retain(|sprite| sprite.look == SpriteLook::Splash);
            drawn.len()
        };
        assert_eq!(sheets(0.8), 0);
        assert!(sheets(5.0) > 0);
    }

    #[test]
    fn far_spray_is_fewer_grains_and_wider() {
        let thrown = |off: f32| {
            let mut spray = FloodSpray::new(1);
            let eye = Vec3::new(0.0, 0.0, off);
            for _ in 0..240 {
                spray.step(&a_corridor_struck()[..1], eye, 1.0 / 60.0);
            }
            let settings = spray.lumps.settings();
            let lumps = spray.lumps.particles();
            let wide = lumps.iter().map(|g| g.size(settings)).sum::<f32>();
            (lumps.len(), wide / lumps.len() as f32)
        };
        let (near, far) = (thrown(3.4), thrown(6.5));
        assert!(near.0 > 2 * far.0, "{near:?} {far:?}");
        assert!(far.1 > 1.8 * near.1, "{near:?} {far:?}");
    }
}
