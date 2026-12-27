//! A room under pressure as it is seen and felt, by the match's time alone (ADR 0322).

use crate::axes::{point as glam_of, to_sim};
use crate::cue_planner::STRAIN_EVERY;
use crate::gash_planner;
use crate::maths::{lerp, smoothstep, unit, GRAVITY};
use crate::mesh_builder::MeshBuilder;
use crate::pour_body::{Body, SLIVER};
use crate::pour_spray::Blast;
use glam::{Mat4, Quat, Vec2, Vec3};
use sim::aabb::Aabb;
use sim::room_burst::RoomBurst;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::ticks::Ticks;
use sim::vec3::Vec3 as SimVec3;

/// Metres its middle stands out as it begins to strain, and as it gives way.
const BOWS: [f32; 2] = [0.03, 0.24];
/// The share of it a deck bows by: feet stand on it as it was.
const DECK_BOWS: f32 = 0.25;
/// The share of it the torn rim stays at, and seconds it springs back over.
const RIM: f32 = 0.7;
const SPRINGS: f32 = 0.12;
/// Seconds a wall takes to give, at each groan.
const GIVES: f32 = 0.16;
/// Metres and hertz it shudders by, near its end.
const SHUDDERS: f32 = 0.006;
const SHUDDER_HZ: f32 = 19.0;

/// Metres of sea on it that throw the most: a side's, and a deck's, which holds less.
const HARD_HEAD: f32 = 4.0;
const HARD_AIR: f32 = 1.5;
/// Its seams that spurt before it gives way.
const NEEDLES: usize = 7;

/// Metres from a burst within which its strain is felt, and those over which its blow fades.
const TREMBLES: f32 = 13.0;
const BLOW_FADES: f32 = 10.0;
/// The share of a blow felt all through her.
const BLOW_FAR: f32 = 0.1;

/// Metres about a straining side whose lamps falter, and seconds till they burn steady again.
const LAMPS_ABOUT: f32 = 14.0;
const LAMPS_OUT: f32 = 0.35;
const LAMPS_BACK: f32 = 2.4;

const SHARDS: usize = 28;
/// How far aside of straight out they fly, and metres of her space no deck of hers is under.
const SHARDS_WIDE: f32 = 0.75;
const LOST: f32 = -80.0;
const RIVETS: usize = 10;
/// Seconds what is thrown lies about for.
pub const LIES: f32 = 45.0;
/// Of the speed it meets her floor at, what a piece keeps up and along.
const BOUNCES: f32 = 0.28;
const SLIDES: f32 = 0.45;
/// How soon a sliding piece stops, a second.
const DRAGS: f32 = 3.5;

/// In her ship space.
#[derive(Clone, Debug, PartialEq)]
pub struct BurstLook {
    pub name: String,
    /// Where along her: the piece it goes with once she parts.
    pub x: f64,
    /// The middle of the face its room sees.
    pub at: Vec3,
    /// Unit, out of it.
    pub toward: Vec3,
    /// Half as far along her as it opens, and half as far across that.
    pub half: Vec2,
    /// Of the space it opens into.
    pub low: Vec3,
    pub high: Vec3,
    /// Metres of sea on it as it gives way.
    pub head: f32,
    /// Seconds of the match.
    pub warned: f64,
    pub bursts: f64,
    /// Not under the open sky.
    pub inside: bool,
    /// The height each shard comes down on; under the open sky only, else all on its room's floor.
    pub floors: Vec<f32>,
}

/// What a body feels of her rooms' bursts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Felt {
    /// 0 to 1: a wall straining by it.
    pub trembles: f32,
    /// 0 to 1, in the time asked of: a room burst.
    pub blow: f32,
    /// Unit, the way that blow comes, in her ship space.
    pub way: Vec3,
    /// 0 to 1: how much of what burst in was thrown over it.
    pub drenched: f32,
}

/// Each of her bursts, as `schedule.bursts()`.
pub fn looks(schedule: &SinkSchedule, layout: &ShipLayout) -> Vec<BurstLook> {
    let walls = gash_planner::thin_walls(layout);
    let bursts = schedule.bursts().iter();
    bursts
        .map(|burst| look(burst, &schedule.structure_of(burst.piece), layout, &walls))
        .collect()
}

/// Every place she may burst at, whatever the match: none has a time.
pub fn places(layout: &ShipLayout) -> Vec<BurstLook> {
    let Some(structure) = &layout.structure else {
        return Vec::new();
    };
    let walls = gash_planner::thin_walls(layout);
    let openings = structure.openings.iter();
    openings
        .filter(|opening| opening.kind == OpeningKind::Burst)
        .map(|opening| {
            let burst = RoomBurst {
                opening: opening.clone(),
                warned_at: 0,
                at: 0,
                head: 0.0,
                piece: 0,
            };
            look(&burst, structure, layout, &walls)
        })
        .collect()
}

fn look(
    burst: &RoomBurst,
    structure: &ShipStructure,
    layout: &ShipLayout,
    walls: &[&ShipBlocker],
) -> BurstLook {
    let opening = &burst.opening;
    let toward = burst.toward(structure);
    let mut at = opening.centre;
    if toward.z != 0.0 {
        at.z = gash_planner::face(structure, opening, walls, toward.z);
    }
    let into = structure.cell_named(&opening.opens_toward);
    let (low, high) = if into == CellMap::NONE {
        let floor = SimVec3::new(0.0, at.y, 0.0);
        let wide = SimVec3::new(1e3, 1e3, 1e3);
        (floor - wide.with_y(0.0), floor + wide)
    } else {
        let cell = &structure.cells[into as usize];
        let rooms = layout.rooms.iter();
        let floor = rooms
            .filter(|room| cell.rooms.contains(&room.name) && room.floor_height <= at.y)
            .map(|room| room.floor_height)
            .fold(cell.low.y, f64::max);
        (cell.low.with_y(floor), cell.high)
    };
    let seconds = |tick: i32| f64::from(tick) * Ticks::SECONDS_PER_TICK;
    let mut look = BurstLook {
        name: opening.name.clone(),
        x: opening.centre.x,
        at: glam_of(at),
        toward: glam_of(toward),
        half: Vec2::new(
            opening.size.x as f32 * 0.5,
            opening.size.y.max(opening.size.z) as f32 * 0.5,
        ),
        low: glam_of(low),
        high: glam_of(high),
        head: burst.head as f32,
        warned: seconds(burst.warned_at),
        bursts: seconds(burst.at),
        inside: toward.y <= 0.0 || opening.joins.iter().all(|join| join != "sky"),
        floors: Vec::new(),
    };
    if !look.inside {
        look.floors = look.floors_under(layout);
    }
    look
}

/// Seconds after it left that a piece comes down on a floor.
fn lands(from: Vec3, leaves: Vec3, floor: f32) -> f32 {
    let drop = (from.y - floor).max(0.0);
    (leaves.y + (leaves.y * leaves.y + 2.0 * GRAVITY * drop).sqrt()) / GRAVITY
}

impl BurstLook {
    /// Out of a deck, not of a side.
    pub fn up(&self) -> bool {
        self.toward.y > 0.5
    }

    /// 0 as it begins to strain, 1 as it gives way; none before and after.
    pub fn strain(&self, seconds: f64) -> Option<f32> {
        (seconds >= self.warned && seconds < self.bursts).then(|| {
            let long = (self.bursts - self.warned).max(1e-3);
            ((seconds - self.warned) / long) as f32
        })
    }

    /// Seconds since it gave way.
    pub fn since(&self, seconds: f64) -> Option<f32> {
        (seconds >= self.bursts).then_some((seconds - self.bursts) as f32)
    }

    /// Metres its middle stands out: it gives a little at each groan (`CueKind::Strain`).
    pub fn bow(&self, seconds: f64) -> Option<f32> {
        let strain = self.strain(seconds)?;
        let every = f64::from(STRAIN_EVERY) * Ticks::SECONDS_PER_TICK;
        let long = self.bursts - self.warned;
        let groans = ((seconds - self.warned) / every).floor();
        let since = (seconds - self.warned - groans * every) as f32;
        let bowed = |groan: f64| {
            let share = ((groan * every / long) as f32).clamp(0.0, 1.0);
            lerp(BOWS[0], BOWS[1], share.powf(1.5))
        };
        let gave = smoothstep(0.0, GIVES, since);
        let from = if groans < 1.0 { 0.0 } else { bowed(groans) };
        let shudder = (std::f32::consts::TAU * SHUDDER_HZ * (seconds.fract() as f32)).sin();
        Some(lerp(from, bowed(groans + 1.0), gave) + shudder * SHUDDERS * strain * strain)
    }

    /// Metres its wall stands out at a moment, and whether it has torn; None while it lies flat.
    pub fn stands(&self, seconds: f64) -> Option<(f32, bool)> {
        let share = if self.up() { DECK_BOWS } else { 1.0 };
        let straining = self.bow(seconds).map(|bow| (bow * share, false));
        straining.or_else(|| {
            let sprung = smoothstep(0.0, SPRINGS, self.since(seconds)?);
            Some((BOWS[1] * share * lerp(1.0, RIM, sprung), true))
        })
    }

    /// Its seams letting go as it strains: needles of water, one after another, each stronger.
    pub fn needles(&self, seconds: f64) -> Vec<Body> {
        let (Some(strain), Some(bow)) = (self.strain(seconds), self.bow(seconds)) else {
            return Vec::new();
        };
        if self.up() {
            return Vec::new();
        }
        let (along, over) = self.across();
        let draw = |of: usize| unit(61, self.seed() * 64 + of as i64) as f32;
        let needle = |index: usize| {
            let of = |k: usize| draw(index * 8 + k);
            let opens = (index as f32 + 0.3) / (NEEDLES as f32 + 0.5);
            let grown = smoothstep(0.0, 0.25, strain - opens);
            if grown <= 0.0 {
                return None;
            }
            let turn = std::f32::consts::TAU * (index as f32 * 0.618 + 0.1 * of(0));
            let by = Vec2::from_angle(turn) * lerp(0.35, 1.0, of(1));
            let out = lifted(by / REACH).0 * bow;
            let mouth = self.at
                + along * (by.x * self.half.x)
                + over * (by.y * self.half.y)
                + self.toward * out;
            let tall = mouth.y - self.low.y;
            let flutter = 1.0 + 0.09 * (seconds as f32 * lerp(9.0, 17.0, of(2)) + turn).sin();
            let speed = (2.0 * GRAVITY * self.head).sqrt() * lerp(0.4, 0.75, of(3));
            let falls = (2.0 * tall.max(0.0) / GRAVITY).sqrt();
            let wide = lerp(0.012, 0.03, of(4)) * lerp(0.4, 1.0, grown);
            let forward = self.toward + along * (0.7 * (of(5) - 0.5));
            (tall > SLIVER as f32).then(|| Body {
                opening: -1 - index as i32,
                mouth: to_sim(mouth),
                up: SimVec3::UP,
                forward: to_sim(forward.normalize()),
                width: f64::from(wide),
                deep: f64::from(wide),
                tall: f64::from(tall),
                thrown: f64::from(speed * grown * flutter * falls),
                lands: 1.0,
                room: Aabb::new(to_sim(self.low), to_sim(self.high - self.low)),
                clock: seconds as f32,
            })
        };
        (0..NEEDLES).filter_map(needle).collect()
    }

    /// Whether a point is in what it opens, a hand past its rim.
    pub fn holds(&self, at: Vec3) -> bool {
        let (along, over) = self.across();
        let off = at - self.at;
        let within = |way: Vec3, half: f32| off.dot(way).abs() <= half + 0.1;
        within(along, self.half.x) && within(over, self.half.y) && within(self.toward, 0.4)
    }

    /// What it throws as it gives way, in her ship space.
    pub fn blast(&self) -> Blast {
        let (along, over) = self.across();
        Blast {
            at: self.at + self.toward * 0.1,
            toward: self.toward,
            across: along * self.half.x,
            over: over * self.half.y,
            hard: self.head / if self.up() { HARD_AIR } else { HARD_HEAD },
            air: self.up(),
        }
    }

    /// Unit across it, along her and the other way.
    pub fn across(&self) -> (Vec3, Vec3) {
        let along = Vec3::X;
        (along, self.toward.cross(along).normalize_or(Vec3::Y))
    }

    /// Of what is thrown, what lies `since` seconds after it gave way.
    pub fn shards(&self, since: f32) -> impl Iterator<Item = Mat4> + '_ {
        let thrown = if since < LIES { SHARDS } else { 0 };
        (0..thrown).map(move |index| self.shard(index, since))
    }

    /// Rivets let go one after another as it strains, faster toward its end.
    pub fn rivets(&self, seconds: f64) -> impl Iterator<Item = Mat4> + '_ {
        let count = if self.up() { 0 } else { RIVETS };
        (0..count).filter_map(move |index| {
            let goes = self.rivet_goes(index);
            let since = (seconds - goes) as f32;
            (0.0..LIES).contains(&since).then(|| {
                let place = self.thrown(100 + index, since, [6.0, 13.0], 0.35, 0.012);
                place * Mat4::from_scale(Vec3::splat(0.022))
            })
        })
    }

    /// Seconds of the match at which a rivet goes.
    fn rivet_goes(&self, index: usize) -> f64 {
        let share = ((index as f64 + 0.6) / RIVETS as f64).sqrt();
        self.warned + (self.bursts - self.warned) * share
    }

    fn shard(&self, index: usize, since: f32) -> Mat4 {
        let draw = |of: i64| unit(41, index as i64 * 16 + of) as f32;
        let long = lerp(0.16, 0.95, draw(0).powf(1.8));
        let size = Vec3::new(long, 0.022, lerp(0.04, 0.15, draw(1)));
        let place = self.thrown(index, since, self.shard_speeds(), SHARDS_WIDE, 0.004);
        place * Mat4::from_scale(size)
    }

    /// A piece thrown off it: through the air, off her floor once, then slid to rest and flat.
    fn thrown(&self, index: usize, since: f32, speeds: [f32; 2], wide: f32, thick: f32) -> Mat4 {
        let draw = |of: i64| unit(43, self.seed() * 4096 + index as i64 * 16 + of) as f32;
        let (from, leaves) = self.leaves(index, speeds, wide);
        let floor = self.floors.get(index).unwrap_or(&self.low.y) + thick;
        let lands = lands(from, leaves, floor);
        let level = Vec3::new(leaves.x, 0.0, leaves.z);
        let spin = Vec3::new(draw(5) - 0.5, draw(6) - 0.5, draw(7) - 0.5).normalize_or(Vec3::X);
        let turns = |seconds: f32| Quat::from_axis_angle(spin, seconds * lerp(5.0, 19.0, draw(8)));
        let (at, turn) = if since < lands {
            let fell = leaves.y * since - 0.5 * GRAVITY * since * since;
            (from + level * since + Vec3::Y * fell, turns(since))
        } else {
            let struck = (GRAVITY * lands - leaves.y) * BOUNCES;
            let after = since - lands;
            let hop = 2.0 * struck / GRAVITY;
            let flies = after.min(hop);
            let slides = (1.0 - (-DRAGS * (after - hop).max(0.0)).exp()) / DRAGS;
            let up = struck * flies - 0.5 * GRAVITY * flies * flies;
            let along = level * SLIDES * (flies + slides * 0.7);
            let flat = Quat::from_rotation_y(draw(9) * std::f32::consts::TAU);
            let lain = smoothstep(0.0, 1.0, after / hop.max(0.05));
            (
                (from + level * lands + along).with_y(floor + up.max(0.0)),
                turns(lands + flies).slerp(flat, lain),
            )
        };
        let margin = Vec3::splat(0.1).min((self.high - self.low) * 0.5);
        let held = at.clamp(self.low + margin.with_y(0.0), self.high - margin);
        Mat4::from_rotation_translation(turn, held.with_y(at.y.min(self.high.y)))
    }

    /// Where a piece leaves it from, and its m/s.
    fn leaves(&self, index: usize, speeds: [f32; 2], wide: f32) -> (Vec3, Vec3) {
        let draw = |of: i64| unit(43, self.seed() * 4096 + index as i64 * 16 + of) as f32;
        let (along, over) = self.across();
        let from = self.at
            + along * (self.half.x * (draw(0) * 1.6 - 0.8))
            + over * (self.half.y * (draw(1) * 1.6 - 0.8))
            + self.toward * 0.05;
        let way = self.toward
            + along * (wide * (draw(2) * 2.0 - 1.0))
            + over * (wide * (draw(3) * 2.0 - 1.0))
            + Vec3::Y * 0.25;
        let pace = lerp(speeds[0], speeds[1], draw(4));
        (from, way.normalize_or(Vec3::Y) * pace)
    }

    fn shard_speeds(&self) -> [f32; 2] {
        let hard = lerp(0.55, 1.0, (self.head / 5.0).sqrt());
        [2.5 * hard, 10.0 * hard]
    }

    /// The deck each shard comes down on: past a house's edge it falls on to the next, or the sea.
    fn floors_under(&self, layout: &ShipLayout) -> Vec<f32> {
        let mut decks: Vec<&ShipPlatform> = layout.platforms.iter().collect();
        decks.retain(|deck| deck.height < f64::from(self.at.y) + 0.05);
        decks.sort_by(|a, b| b.height.total_cmp(&a.height));
        let floor = |index: usize| {
            let (from, leaves) = self.leaves(index, self.shard_speeds(), SHARDS_WIDE);
            let on = |deck: &ShipPlatform, at: Vec3| deck.contains(at.x.into(), at.z.into());
            let under = decks.iter().find(|deck| {
                let falls = lands(from, leaves, deck.height as f32);
                let struck = (GRAVITY * falls - leaves.y) * BOUNCES;
                let slides = SLIDES * (2.0 * struck / GRAVITY + 0.7 / DRAGS);
                on(deck, from + leaves * falls) && on(deck, from + leaves * (falls + slides))
            });
            under.map_or(LOST, |deck| deck.height as f32)
        };
        (0..SHARDS).map(floor).collect()
    }

    fn seed(&self) -> i64 {
        (self.at.x * 100.0) as i64 ^ (((self.at.z * 1000.0) as i64) << 3)
    }

    /// The share of its light a lamp at `at` still gives.
    pub fn lamp(&self, at: Vec3, seconds: f64) -> f32 {
        let near = 1.0 - smoothstep(0.35, 1.0, at.distance(self.at) / LAMPS_ABOUT);
        if near <= 0.0 {
            return 1.0;
        }
        // Each falters in its own time, not all as one.
        let own = (at.x * 7.3 + at.z * 3.1).rem_euclid(1.0);
        let beat = |rate: f64| {
            let turn = (seconds * rate) as i64;
            unit(47, turn * 31 + (own * 997.0) as i64) as f32
        };
        let left = if let Some(strain) = self.strain(seconds) {
            let falters = smoothstep(0.25, 1.0, strain);
            if beat(11.0) < 0.32 * falters {
                lerp(0.75, 0.15, falters)
            } else {
                1.0
            }
        } else if let Some(since) = self.since(seconds).filter(|&since| since < LAMPS_BACK) {
            let back = smoothstep(LAMPS_OUT, LAMPS_BACK, since);
            if since < LAMPS_OUT * (0.6 + 0.8 * own) || beat(17.0) > 0.25 + 0.9 * back {
                0.03
            } else {
                lerp(0.45, 1.0, back)
            }
        } else {
            1.0
        };
        lerp(1.0, left, near)
    }

    /// What an eye at `eye` feels of it, from one moment of the match to the next.
    pub fn felt(&self, eye: Vec3, from: f64, to: f64) -> Felt {
        let off = eye - self.at;
        let away = off.length();
        let mut felt = Felt::default();
        if let Some(strain) = self.strain(to) {
            let near = (1.0 - away / TREMBLES).max(0.0);
            felt.trembles = near * near * strain * strain;
        }
        if self.bursts > from && self.bursts <= to {
            let near = (-(away - 2.0).max(0.0) / BLOW_FADES).exp();
            felt.blow = lerp(BLOW_FAR, 1.0, near) * lerp(0.75, 1.0, self.head / 4.0);
            felt.way = off.normalize_or(self.toward);
            let before = off.dot(self.toward) / away.max(0.1);
            felt.drenched = (1.0 - away / 8.0).max(0.0) * smoothstep(0.0, 0.5, before);
        }
        felt
    }
}

/// A split plank a metre each way, for `BurstLook::shards` to size.
pub fn shard_mesh(kind: usize) -> MeshBuilder {
    const SPLITS: usize = 5;
    let draw = |of: usize| unit(59, (kind * 64 + of) as i64) as f32;
    // Whole along its grain, split across it: long teeth at both ends.
    let end = |side: f32, from: usize| {
        let tooth = move |k: usize| {
            let across = k as f32 / (SPLITS - 1) as f32 - 0.5;
            Vec3::new(side * lerp(0.28, 0.5, draw(from + k)), 0.0, side * across)
        };
        (0..SPLITS).map(tooth)
    };
    let rim: Vec<Vec3> = end(1.0, 0).chain(end(-1.0, 20)).collect();
    let mut mesh = MeshBuilder::new(1);
    let thick = Vec3::Y;
    for (k, &from) in rim.iter().enumerate() {
        let to = rim[(k + 1) % rim.len()];
        mesh.triangle(0, Vec3::ZERO, from, to, Vec3::NEG_Y);
        mesh.triangle(0, thick, from + thick, to + thick, Vec3::Y);
        let out = ((from + to) * 0.5).with_y(0.0).normalize_or(Vec3::X);
        mesh.quad(0, from, to, to + thick, from + thick, out);
    }
    mesh
}

/// All of them at once: the worst blow and the worst tremble.
pub fn felt(looks: &[BurstLook], eye: Vec3, from: f64, to: f64) -> Felt {
    looks.iter().fold(Felt::default(), |worst, look| {
        let felt = look.felt(eye, from, to);
        let hit = if felt.blow > worst.blow { felt } else { worst };
        Felt {
            trembles: worst.trembles.max(felt.trembles),
            ..hit
        }
    })
}

/// All of hers, at a moment of the match.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bursting<'a> {
    pub looks: &'a [BurstLook],
    pub seconds: f64,
}

impl Bursting<'_> {
    /// The share of its light a lamp still gives by them all.
    pub fn lamp(&self, at: Vec3) -> f32 {
        let left = self.looks.iter().map(|look| look.lamp(at, self.seconds));
        left.fold(1.0, f32::min)
    }
}

/// How far it bows, by what it opens: along her, and across.
pub(crate) const REACH: Vec2 = Vec2::new(1.55, 2.0);

/// 1 at its middle to none at 1 out, and how it changes there by `at`.
pub(crate) fn lifted(at: Vec2) -> (f32, Vec2) {
    let out = at.length_squared();
    if out >= 1.0 {
        return (0.0, Vec2::ZERO);
    }
    let left = 1.0 - out;
    (left * left, at * (-4.0 * left))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn side() -> BurstLook {
        BurstLook {
            name: "burst_hold_p".into(),
            x: 0.0,
            at: Vec3::new(0.0, 1.0, -5.0),
            toward: Vec3::Z,
            half: Vec2::new(0.9, 0.35),
            low: Vec3::new(-10.0, 0.0, -5.0),
            high: Vec3::new(10.0, 6.0, 5.0),
            head: 4.0,
            warned: 100.0,
            bursts: 110.0,
            inside: true,
            floors: Vec::new(),
        }
    }

    #[test]
    fn a_wall_bows_further_at_each_groan_and_stands_between_them() {
        let look = side();
        assert_eq!(look.bow(99.9), None);
        assert_eq!(look.bow(110.0), None, "gone");
        assert!(look.bow(100.0).unwrap() < 0.005, "flat as it begins");
        let every = f64::from(STRAIN_EVERY) * Ticks::SECONDS_PER_TICK;
        let after = |groan: f64| look.bow(100.0 + groan * every + 0.4).unwrap();
        for groan in 0..6 {
            let groan = f64::from(groan);
            assert!(after(groan + 1.0) > after(groan) + 0.005, "{groan}");
            let still = look.bow(100.0 + groan * every + 0.9).unwrap();
            assert!((still - after(groan)).abs() < 2.1 * SHUDDERS);
        }
        assert!(look.bow(109.99).unwrap() > 0.18, "far out at its end");
    }

    #[test]
    fn what_is_thrown_leaves_the_wall_stays_in_its_room_and_comes_to_rest_on_its_floor() {
        let look = side();
        let places = |since: f32| -> Vec<Vec3> {
            look.shards(since)
                .map(|shard| shard.w_axis.truncate())
                .collect()
        };
        assert_eq!(places(0.0).len(), SHARDS);
        for (from, on) in places(0.0).iter().zip(places(0.2)) {
            assert!(on.z > from.z + 0.2, "out of the side: {from} {on}");
        }
        for step in 0..200 {
            for at in places(step as f32 * 0.05) {
                assert!(
                    at.cmpge(look.low - 1e-3).all() && at.cmple(look.high).all(),
                    "{at}"
                );
            }
        }
        let (rest, later) = (places(9.0), places(12.0));
        for (rest, later) in rest.iter().zip(&later) {
            assert!(
                rest.distance(*later) < 0.02 && rest.y < 0.03,
                "{rest} {later}"
            );
        }
        assert_eq!(look.shards(LIES + 1.0).count(), 0);
    }

    #[test]
    fn no_piece_jumps_from_one_moment_to_the_next() {
        let look = side();
        let mut last: Vec<Vec3> = Vec::new();
        for step in 0..600 {
            let now: Vec<Vec3> = look
                .shards(step as f32 / 120.0)
                .map(|shard| shard.w_axis.truncate())
                .collect();
            for (was, is) in last.iter().zip(&now) {
                assert!(was.distance(*is) < 0.16, "{step}: {was} to {is}");
            }
            last = now;
        }
    }

    #[test]
    fn its_seams_spurt_one_after_another_into_its_room_and_none_once_it_is_open() {
        let look = side();
        assert_eq!(look.needles(100.0).len(), 0);
        let count = |seconds: f64| look.needles(seconds).len();
        assert!(count(103.0) >= 1 && count(103.0) < count(107.0));
        assert_eq!(count(109.99), NEEDLES);
        assert_eq!(count(110.0), 0);
        for needle in look.needles(109.0) {
            assert!(needle.foot().z > needle.mouth.z + 0.3, "out of the wall");
            assert!((needle.mouth.x).abs() < 1.0 && (needle.mouth.y - 1.0).abs() < 0.4);
        }
    }

    #[test]
    fn rivets_go_faster_toward_its_end_and_none_after() {
        let look = side();
        let goes: Vec<f64> = (0..RIVETS).map(|index| look.rivet_goes(index)).collect();
        assert!(goes[0] > look.warned && goes[RIVETS - 1] < look.bursts);
        assert!(goes[1] - goes[0] > 1.5 * (goes[RIVETS - 1] - goes[RIVETS - 2]));
        assert_eq!(look.rivets(100.1).count(), 0);
        assert_eq!(look.rivets(110.0).count(), RIVETS);
    }

    #[test]
    fn a_blow_is_felt_once_harder_the_nearer_and_a_little_all_through_her() {
        let look = [side()];
        let blow = |z: f32| felt(&look, Vec3::new(0.0, 1.5, z), 109.99, 110.0).blow;
        assert!(blow(-3.0) > 0.9 && blow(-3.0) > blow(5.0) && blow(5.0) > blow(40.0));
        assert!(blow(150.0) > 0.05 && blow(150.0) < 0.12);
        assert_eq!(felt(&look, Vec3::ZERO, 110.0, 110.1).blow, 0.0, "once");
        let trembles = |z: f32, at: f64| felt(&look, Vec3::new(0.0, 1.5, z), at, at).trembles;
        assert!(trembles(-3.0, 109.0) > trembles(-3.0, 103.0));
        assert_eq!(trembles(30.0, 109.0), 0.0);
        let wet = |z: f32| felt(&look, Vec3::new(0.0, 1.5, z), 109.99, 110.0).drenched;
        assert!(wet(-3.0) > 0.5 && wet(-7.0) == 0.0, "only before it");
    }

    #[test]
    fn lamps_near_it_falter_go_out_as_it_bursts_and_burn_again() {
        let looks = &[side()];
        let lamp = |at: Vec3, seconds: f64| Bursting { looks, seconds }.lamp(at);
        let near = Vec3::new(1.0, 3.0, -3.0);
        assert_eq!(lamp(near, 100.5), 1.0);
        let least = (0..100)
            .map(|k| lamp(near, 108.0 + f64::from(k) * 0.02))
            .fold(1.0, f32::min);
        assert!(least < 0.5, "{least}");
        assert!(lamp(near, 110.05) < 0.1, "out");
        assert_eq!(lamp(near, 113.0), 1.0);
        assert_eq!(lamp(near + Vec3::X * 40.0, 110.05), 1.0, "far off");
    }
}
