//! Wreckage on the sea (Unity's `Flotsam`; the Godot game's Flotsam): planks, crates, deck
//! chairs and lifebelts, each thrown from her onto the sea, then floating low in it, rocking,
//! and drifting slowly away from her. Small and low — a few centimetres of each stand out of
//! the water — so none reads as a raft; the rules have none, and nothing here is a surface
//! (D6): drawn only. At most `CAP` pieces: once every one is out, the one out longest is thrown
//! again. It goes by the match's clock (`advance`), as the sinking's grains do. A piece rides
//! the drawn sea's face where it is asked for (`sea_at`), and the sea's mean plane where not.
//! World space, the engine's axes (x her bow's way at rest, y up, z starboard).
//!
//! **Client glue.** At load, upload the four meshes `meshes()` gives (indexed by
//! `fx_cue::Piece as usize`): the first three in her planks' paint, the lifebelt in a
//! lifebuoy's two (`ship_drawing::LIFEBUOY`), shadowless, on the open-air layer. For each
//! `FxCue` of kind `Planks` thrown (`SeaPlanner::throw`), call `throw`; each frame call
//! `advance` with the match seconds gone by (zero while paused), then `settle` with the drawn
//! sea's height so pieces afloat ride its face even while the match stands still; draw each
//! `pieces()` entry that is out at its `at` turned by `turn`. `clear` on a replay seek.

use crate::fx_cue::Piece;
use crate::mesh_builder::MeshBuilder;
use glam::{Quat, Vec2, Vec3};

pub const CAP: usize = 18;
pub const GRAVITY: f32 = 9.8;
/// Seconds a piece is in the air, at least and at most.
pub const FLIGHT_LEAST: f32 = 0.45;
pub const FLIGHT_MOST: f32 = 1.6;
/// Metres a second a piece drifts away from her as it lands, and at the slowest; the share of
/// the difference it loses each second.
pub const DRIFT: f32 = 0.45;
pub const DRIFT_LEAST: f32 = 0.08;
pub const DRIFT_EASE: f32 = 0.12;
/// How far a piece rocks on the swell, in degrees, and how often, in hertz; how fast it turns
/// in the air and on the water, in radians a second.
pub const ROCK_DEG: f32 = 6.0;
pub const ROCK_HZ: f32 = 0.3;
pub const TUMBLE: f32 = 6.0;
pub const TURN: f32 = 0.25;
/// A plank (along her bow's way, up, across), a crate, a deck chair and a lifebelt: their sizes,
/// and how far each stands out of the water.
pub const PLANK: Vec3 = Vec3::new(1.1, 0.07, 0.16);
pub const CRATE_SIDE: f32 = 0.62;
pub const CRATE_ABOVE: f32 = 0.14;
pub const BATTEN: f32 = 0.06;
pub const BELT_RADIUS: f32 = 0.3;
pub const BELT_THICK: f32 = 0.075;
/// How many segments round a lifebelt, and round its tube.
pub const BELT_AROUND: usize = 20;
pub const BELT_TUBE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Idle,
    Flying,
    Afloat,
}

/// One piece of wreckage: what it is, where it stands and how it is turned.
#[derive(Clone, Copy, Debug)]
pub struct Flot {
    pub state: State,
    pub piece: Piece,
    pub at: Vec3,
    pub turn: Quat,
    velocity: Vec3,
    tumble: Vec3,
    yaw: f32,
    turning: f32,
    away: Vec2,
    age: f32,
    spin: Quat,
}

impl Default for Flot {
    fn default() -> Self {
        Flot {
            state: State::Idle,
            piece: Piece::Plank,
            at: Vec3::ZERO,
            turn: Quat::IDENTITY,
            velocity: Vec3::ZERO,
            tumble: Vec3::Z,
            yaw: 0.0,
            turning: 0.0,
            away: Vec2::X,
            age: 0.0,
            spin: Quat::IDENTITY,
        }
    }
}

pub struct Flotsam {
    pieces: [Flot; CAP],
    random: u64,
    sea_at: Option<Box<dyn Fn(Vec3) -> f32 + Send + Sync>>,
}

impl Flotsam {
    /// Its pieces, riding the sea's face as `sea_at` has it, or its mean plane.
    pub fn new(sea_at: Option<Box<dyn Fn(Vec3) -> f32 + Send + Sync>>) -> Flotsam {
        Flotsam {
            pieces: [Flot::default(); CAP],
            random: 1912,
            sea_at,
        }
    }

    pub fn pieces(&self) -> &[Flot; CAP] {
        &self.pieces
    }

    /// How many pieces are out, flying or afloat.
    pub fn count(&self) -> usize {
        self.pieces
            .iter()
            .filter(|p| p.state != State::Idle)
            .count()
    }

    /// Throws a piece from a point of the world to come down on the sea at another and drift on
    /// along a way (world x, z).
    pub fn throw(&mut self, piece: Piece, from: Vec3, to: Vec3, away: Vec2) {
        let index = self.free();
        let sea = self.sea(to);
        let drop = (from.y - sea).max(0.1);
        let flight = ((2.0 * drop / GRAVITY).sqrt() * 1.15).clamp(FLIGHT_LEAST, FLIGHT_MOST);
        let target = Vec3::new(to.x, sea, to.z);
        let tumble = Vec3::new(self.next(-1.0, 1.0), self.next(-1.0, 1.0), 1.0).normalize();
        let yaw = self.next(0.0, std::f32::consts::TAU);
        let turning = self.next(-TURN, TURN);
        let spin = Quat::from_rotation_y(yaw);
        self.pieces[index] = Flot {
            state: State::Flying,
            piece,
            at: from,
            turn: spin,
            velocity: (target - from) / flight + Vec3::Y * (GRAVITY * flight * 0.5),
            tumble,
            yaw,
            turning,
            away: if away.length_squared() > 0.0 {
                away.normalize()
            } else {
                Vec2::X
            },
            age: 0.0,
            spin,
        };
    }

    /// Every piece gone: a replay sought.
    pub fn clear(&mut self) {
        for piece in &mut self.pieces {
            piece.state = State::Idle;
        }
    }

    /// Moves every piece on by so many seconds of the match.
    pub fn advance(&mut self, seconds: f32) {
        for index in 0..CAP {
            match self.pieces[index].state {
                State::Flying => self.fly(index, seconds),
                State::Afloat => self.float(index, seconds),
                State::Idle => {}
            }
        }
    }

    /// Every piece afloat kept on the drawn sea's face as it moves, every frame: the sea runs
    /// on while the match stands still.
    pub fn settle(&mut self) {
        if self.sea_at.is_none() {
            return;
        }

        for index in 0..CAP {
            if self.pieces[index].state == State::Afloat {
                let at = self.pieces[index].at;
                self.pieces[index].at.y = self.sea(at);
            }
        }
    }

    fn fly(&mut self, index: usize, seconds: f32) {
        let mut flot = self.pieces[index];
        flot.age += seconds;
        let at =
            flot.at + flot.velocity * seconds + Vec3::NEG_Y * (GRAVITY * seconds * seconds * 0.5);
        flot.velocity.y -= GRAVITY * seconds;
        let sea = self.sea(at);
        if at.y > sea || flot.velocity.y > 0.0 {
            flot.spin = Quat::from_axis_angle(flot.tumble, TUMBLE * seconds) * flot.spin;
            flot.at = at;
            flot.turn = flot.spin;
        } else {
            flot.state = State::Afloat;
            flot.age = 0.0;
            flot.velocity = Vec3::new(flot.away.x, 0.0, flot.away.y) * DRIFT;
            flot.at = Vec3::new(at.x, sea, at.z);
        }

        self.pieces[index] = flot;
    }

    fn float(&mut self, index: usize, seconds: f32) {
        let mut flot = self.pieces[index];
        flot.age += seconds;
        let least = Vec3::new(flot.away.x, 0.0, flot.away.y) * DRIFT_LEAST;
        let drift = least + (flot.velocity - least) * (1.0 - DRIFT_EASE * seconds);
        flot.velocity = drift;
        flot.yaw += flot.turning * seconds;
        let phase = flot.age * ROCK_HZ * std::f32::consts::TAU + index as f32 * 1.7;
        let rock = ROCK_DEG.to_radians();
        let tilt = Quat::from_axis_angle(Vec3::Z, phase.sin() * rock)
            * Quat::from_axis_angle(Vec3::X, (phase * 0.8).cos() * rock);
        let mut on = flot.at + drift * seconds;
        on.y = self.sea(on);
        flot.at = on;
        flot.turn = Quat::from_rotation_y(flot.yaw) * tilt;
        self.pieces[index] = flot;
    }

    /// A piece not out, or else the one afloat longest.
    fn free(&self) -> usize {
        let mut oldest = 0;
        for (index, flot) in self.pieces.iter().enumerate() {
            if flot.state == State::Idle {
                return index;
            }

            let old = &self.pieces[oldest];
            if flot.state == State::Afloat && (old.state != State::Afloat || flot.age > old.age) {
                oldest = index;
            }
        }

        oldest
    }

    fn sea(&self, at: Vec3) -> f32 {
        self.sea_at.as_ref().map_or(0.0, |sea| sea(at))
    }

    /// A share between two, from a small fixed-seed generator (presentation only).
    fn next(&mut self, least: f32, most: f32) -> f32 {
        // xorshift64*
        self.random ^= self.random >> 12;
        self.random ^= self.random << 25;
        self.random ^= self.random >> 27;
        let drawn = self.random.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
        least + (most - least) * (drawn as f32 / (1u64 << 24) as f32)
    }
}

/// The four pieces' meshes, as `Piece` numbers them, each one paint (the lifebelt two: its
/// white and its red bands).
pub fn meshes() -> [MeshBuilder; 4] {
    [plank_mesh(), crate_mesh(), chair_mesh(), belt_mesh()]
}

/// A loose plank, riding a few centimetres out of the water.
pub fn plank_mesh() -> MeshBuilder {
    let mut built = MeshBuilder::new(1);
    let half = PLANK * 0.5;
    built.cuboid(
        0,
        Vec3::new(-half.x, -0.04, -half.z),
        Vec3::new(half.x, PLANK.y - 0.04, half.z),
    );
    built
}

/// A crate riding low, its lid and a batten round it showing.
pub fn crate_mesh() -> MeshBuilder {
    let mut built = MeshBuilder::new(1);
    let half = CRATE_SIDE * 0.5;
    built.cuboid(
        0,
        Vec3::new(-half, CRATE_ABOVE - CRATE_SIDE, -half),
        Vec3::new(half, CRATE_ABOVE, half),
    );
    let batten = half + 0.015;
    built.cuboid(
        0,
        Vec3::new(-batten, CRATE_ABOVE - 0.2, -batten),
        Vec3::new(batten, CRATE_ABOVE - 0.2 + BATTEN, batten),
    );
    built
}

/// A deck chair adrift on its back: its seat and back slats in one, its two legs across under
/// it. Long along x.
pub fn chair_mesh() -> MeshBuilder {
    let mut built = MeshBuilder::new(1);
    built.cuboid(0, Vec3::new(-0.7, -0.03, -0.28), Vec3::new(0.7, 0.03, 0.28));
    built.cuboid(0, Vec3::new(-0.5, 0.03, -0.3), Vec3::new(-0.44, 0.07, 0.3));
    built.cuboid(0, Vec3::new(0.3, 0.03, -0.3), Vec3::new(0.36, 0.07, 0.3));
    built
}

/// A lifebelt lying flat round the up: a tube `BELT_THICK` round, `BELT_RADIUS` from its middle,
/// in four bands of its two paints.
pub fn belt_mesh() -> MeshBuilder {
    let mut built = MeshBuilder::new(2);
    let point = |around: usize, tube: usize| {
        let a = around as f32 / BELT_AROUND as f32 * std::f32::consts::TAU;
        let t = tube as f32 / BELT_TUBE as f32 * std::f32::consts::TAU;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let normal = out * t.cos() + Vec3::Y * t.sin();
        (out * BELT_RADIUS + normal * BELT_THICK, normal)
    };
    for around in 0..BELT_AROUND {
        let paint = (around * 4 / BELT_AROUND) % 2;
        for tube in 0..BELT_TUBE {
            let (a, na) = point(around, tube);
            let (b, _) = point(around + 1, tube);
            let (c, _) = point(around + 1, tube + 1);
            let (d, _) = point(around, tube + 1);
            built.quad(paint, a, b, c, d, na);
        }
    }

    built
}
