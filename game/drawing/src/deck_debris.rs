//! Bits of wreckage on her decks (Unity's `DeckDebris`, the Godot game's DeckDebris):
//! splinters of plank a deck giving way throws up to rain down on the open decks round it —
//! and on the deck before the eye, so a player looking away still sees them land and skitter
//! on across the planks —, bouncing and coming to rest; loose gear a lurch or the plunge sends
//! sliding down a deck from ahead of the eye till friction stops it or it fetches up against
//! what stands in its way; and the deck's own wreckage falling to the floor beneath it
//! (Chunks). Each lies a
//! moment, then shrinks away. Small and low, gone in a few seconds, and nothing here is a
//! surface (D6): drawn only. In ship space — it hangs under what follows her pose as drawn —,
//! its decks her layout's, her cells saying what is under the open sky. At most CAP pieces;
//! once every one is out, the one out longest goes again. It goes by the match's clock
//! (`advance`), as the sinking's grains do.
//!
//! Unity's was a MonoBehaviour with a Transform per piece. Here each piece is data — where it
//! is in her ship space, its turn and how big it is drawn (`pieces`, `chunks`) — and where she
//! stands in the world, which says whether a point of her is under the sea, is told it
//! (`place`). Its random numbers are its own seeded stream, not .NET's `System.Random`.
//!
//! A piece on the planks moves as a block on a slope: down the deck as she is drawn heeled
//! (`place`), gravity along its way less kinetic friction (`GRIP_LEAST`…`GRIP_MOST`, each piece
//! its own), held where static friction holds (`STICK` times the kinetic), turning as it goes.
//! Unity's slid it down a given run in a given time whatever her heel. A lurch's jolt starts
//! loose gear off (`KICK_LEAST`…`KICK_MOST`): on a deck nearly level friction stops it within a
//! metre or so, on a steep one it runs on till it fetches up against what stands in its way,
//! knocks back a little (`KNOCK`) and lies there. A piece landing lies down flat from its
//! tumble over `LIE_DOWN`, not at once.
//!
//! **Client glue.** At load, `DeckDebris::new(layout)` per piece of her that can be drawn
//! apart, and upload `piece_mesh()` and `chunk_mesh()` once, painted in her planks' paint, no
//! shadow, on the open-air layer. Each frame, `place` it with the transform its piece of her is
//! drawn by (ship space to world), `fallen(pose.collapsed)`, then `advance(seconds)` by the
//! match's clock, and draw each of `pieces()` (the piece mesh) and `chunks()` (the chunk mesh)
//! under her piece's node at its place, turn and scale. A cue of `SinkingFx` hands it work:
//! `Planks` → `rain_from`, `Slide` → `slide`, `Chunks` → `fall`. A seek clears it (`clear`).

use crate::axes;
use crate::eye::EYE_HEIGHT;
use crate::maths::Draws;
use crate::maths::GRAVITY;
use crate::mesh_builder::MeshBuilder;
use glam::{EulerRot, Quat};
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sim_math::SimMath;
use sim::sinking::cell_map::CellMap;
use sim::transform3d::Transform3D;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashSet;
use std::sync::Arc;

pub const CAP: usize = 24;

/// Pieces a collapse rains round it, and how many of them come down before the eye, this far
/// ahead of it at least and at most, in metres, spread so far round its way, in radians.
pub(crate) const RAIN: usize = 12;
pub const RAIN_ON_EYE: usize = 8;
pub(crate) const BEFORE_EYE_LEAST: f64 = 2.0;
pub const BEFORE_EYE_MOST: f64 = 6.0;
pub(crate) const EYE_SPREAD: f64 = 0.7;

/// Pieces a slide sends down the deck, how far ahead of the eye they start at least and at
/// most, how much clear deck before what stands in its way it needs at least and is looked
/// for at most, in steps of how far; how long the slide's beat is, and how long a piece slides
/// at most before it lies still whatever its speed.
pub(crate) const SLIDES: usize = 6;
pub(crate) const SLIDE_AHEAD_LEAST: f64 = 1.5;
pub(crate) const SLIDE_AHEAD_MOST: f64 = 7.0;
pub const SLIDE_REACH: f64 = 2.2;
pub const SLIDE_LEAST: f64 = 0.5;
pub(crate) const SLIDE_STEP: f64 = 0.25;
pub const SLIDE_SECONDS: f64 = 1.3;
pub const SLIDE_MOST_SECONDS: f64 = 4.0;

/// Sliding on wet planks: a piece's kinetic friction, at least and at most; its static friction
/// as a share of that; the jolt a lurch starts loose gear off with, at least and at most, in
/// m/s; the share of its speed it knocks back with off what stands in its way; how slow, in
/// m/s, counts as still; and how far it turns about the up a metre slid, radians at most.
pub(crate) const GRIP_LEAST: f64 = 0.3;
pub(crate) const GRIP_MOST: f64 = 0.45;
pub(crate) const STICK: f64 = 1.25;
pub(crate) const KICK_LEAST: f64 = 0.8;
pub const KICK_MOST: f64 = 1.8;
pub(crate) const KNOCK: f64 = 0.2;
pub(crate) const STILL: f64 = 0.02;
pub(crate) const SPIN: f64 = 0.9;
/// Seconds a piece come down takes to lie flat from its tumble.
pub(crate) const LIE_DOWN: f64 = 0.12;

/// A piece come down before the eye skitters on the way it flew, this far at most, from this
/// fast, in metres and m/s, until friction stops it.
pub(crate) const SKITTER: f64 = 1.8;
pub(crate) const SKITTER_SPEED: f64 = 3.0;

/// How high over its start a thrown piece climbs, at least and at most, in metres.
pub(crate) const APEX_LEAST: f64 = 1.2;
pub(crate) const APEX_MOST: f64 = 3.0;

/// A landing piece keeps this share of its fall speed as it bounces, this many times, in place
/// where it was aimed: the Godot game's kept a twentieth of its speed across the deck too,
/// which could bounce it off the edge of the deck it was aimed at, or skitter it on from there
/// over no deck at all.
pub const BOUNCE: f64 = 0.3;
pub(crate) const BOUNCES: i32 = 2;

/// A piece comes down only where the deck it lands on reaches this far round it.
pub const FOOTING: f64 = 0.4;

/// Seconds a piece lies still, then takes to shrink away.
pub const REST: f64 = 1.8;
pub const SHRINK: f64 = 0.5;

/// A splinter of plank (ship axes: along her, up, across), and how fast it tumbles in the air,
/// radians a second.
pub const PIECE: Vec3 = Vec3::new(0.3, 0.05, 0.11);
pub(crate) const TUMBLE: f64 = 9.0;

/// Tries at finding a clear place for a piece before giving it up.
pub(crate) const TRIES: usize = 6;

/// A deck's own wreckage falling to the floor beneath it (the Godot game's CHUNKS, there a
/// particle burst): CHUNK_COUNT planks of CHUNK thrown up off the deck at CHUNK_SPEED least to
/// most, gone as they reach the floor, at most CHUNK_SECONDS in the air.
pub(crate) const CHUNK_COUNT: usize = 20;
pub(crate) const CHUNK: Vec3 = Vec3::new(1.2, 0.1, 0.22);
pub(crate) const CHUNK_SPEED_LEAST: f64 = 0.4;
pub(crate) const CHUNK_SPEED_MOST: f64 = 2.0;
pub const CHUNK_SECONDS: f64 = 1.6;

/// A hair's height, as the layout's decks are compared, in metres.
pub const SLIVER: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum State {
    #[default]
    Idle,
    Flying,
    Sliding,
    Resting,
}

/// One piece as drawn: where in her ship space (the drawing's axes), its turn, how big (0…1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub at: glam::Vec3,
    pub turn: Quat,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Bit {
    state: State,
    /// Ship-local: where it is, how fast it goes, the deck it comes down on; its turn in the
    /// drawn ship's space and its tumble axis; seconds in its state; bounces left.
    at: Vec3,
    velocity: Vec3,
    floor: f64,
    target: Vec3,
    turn: Quat,
    axis: glam::Vec3,
    age: f64,
    bounces: i32,
    /// Sliding: the way it goes (ship plane, unit), how far it may go that way before what
    /// stands there, how far it has gone, its speed along the way (back up it below zero), its
    /// kinetic friction, and how far it turns about the up a metre.
    way: Vec3,
    room: f64,
    gone: f64,
    speed: f64,
    grip: f64,
    spin: f64,
    /// Its turn as it came down and its heading lying flat; seconds since it came down.
    tilted: Quat,
    flat: Quat,
    lying: f64,
    /// Lying against what stands in its way down the deck: it slips no further.
    pinned: bool,
    /// Ship plane: the run a piece skitters once down, the way and how far; zero for none.
    skid: Vec3,
    /// How big it is drawn, and whether it is.
    scale: f32,
    shown: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Chunk {
    at: Vec3,
    velocity: Vec3,
    floor: f64,
    left: f64,
    turn: Quat,
    axis: glam::Vec3,
    spin: f32,
}

pub struct DeckDebris {
    layout: Arc<ShipLayout>,
    cells: Option<CellMap>,
    /// The decks that have given way: nothing lands or slides on one.
    gone: HashSet<String>,
    /// Where she stands: her ship space to the world's, as the node it hangs under is drawn.
    world: Transform3D,
    bits: [Bit; CAP],
    chunks: [Chunk; CHUNK_COUNT],
    next_chunk: usize,
    out: usize,
    random: Draws,
}

impl DeckDebris {
    /// Its pieces, landing and sliding on a layout's decks; every piece gone.
    pub fn new(layout: Arc<ShipLayout>) -> DeckDebris {
        let mut debris = DeckDebris {
            cells: None,
            layout: Arc::clone(&layout),
            gone: HashSet::new(),
            world: Transform3D::IDENTITY,
            bits: [Bit::default(); CAP],
            chunks: [Chunk::default(); CHUNK_COUNT],
            next_chunk: 0,
            out: 0,
            random: Draws::from_state(1912),
        };
        debris.setup(layout);
        debris
    }

    /// Lands and slides pieces on a layout's decks; every piece gone.
    pub fn setup(&mut self, layout: Arc<ShipLayout>) {
        self.cells = layout
            .structure
            .as_ref()
            .map(|s| CellMap::new(Arc::clone(s)));
        self.layout = layout;
        self.clear();
    }

    /// Where she stands in the world as drawn: her ship space to the world's (Unity's
    /// parent's transform). A point under the sea there is no place to land.
    pub fn place(&mut self, ship_to_world: Transform3D) {
        self.world = ship_to_world;
    }

    /// The decks that have given way, as a pose has them: none is landed or slid on.
    pub fn fallen<'a>(&mut self, collapsed: impl IntoIterator<Item = &'a String>) {
        self.gone.clear();
        self.gone.extend(collapsed.into_iter().cloned());
    }

    /// Every piece gone: a replay sought.
    pub fn clear(&mut self) {
        for bit in &mut self.bits {
            bit.state = State::Idle;
            bit.age = 0.0;
            bit.shown = false;
        }

        for chunk in &mut self.chunks {
            chunk.left = 0.0;
        }

        self.out = 0;
    }

    /// How many pieces are out.
    pub fn count(&self) -> usize {
        self.out
    }

    /// How many of a deck's own planks are falling.
    pub fn falling(&self) -> usize {
        self.chunks.iter().filter(|chunk| chunk.left > 0.0).count()
    }

    /// Where every piece lying still on the planks is, ship-local.
    pub fn lying(&self) -> Vec<Vec3> {
        self.bits
            .iter()
            .filter(|bit| bit.state == State::Resting)
            .map(|bit| bit.at)
            .collect()
    }

    /// How big each piece out is drawn, 0…1, ship-local where it is: for its tests.
    pub fn shown(&self) -> Vec<(Vec3, f32)> {
        self.bits
            .iter()
            .filter(|bit| bit.state != State::Idle)
            .map(|bit| (bit.at, bit.scale))
            .collect()
    }

    /// Every splinter drawn: its place in her ship space, its turn and its scale.
    pub fn pieces(&self) -> Vec<Drawn> {
        self.bits
            .iter()
            .filter(|bit| bit.shown)
            .map(|bit| Drawn {
                at: axes::point(bit.at),
                turn: bit.turn,
                scale: bit.scale,
            })
            .collect()
    }

    /// Every one of a deck's own planks falling, drawn whole.
    pub fn chunks(&self) -> Vec<Drawn> {
        self.chunks
            .iter()
            .filter(|chunk| chunk.left > 0.0)
            .map(|chunk| Drawn {
                at: axes::point(chunk.at),
                turn: chunk.turn,
                scale: 1.0,
            })
            .collect()
    }

    /// A splinter's mesh: a box of PIECE about its pivot, one paint.
    pub fn piece_mesh() -> MeshBuilder {
        box_mesh(PIECE)
    }

    /// A deck's falling plank's mesh: a box of CHUNK about its pivot, one paint.
    pub fn chunk_mesh() -> MeshBuilder {
        box_mesh(CHUNK)
    }

    /// Bits of a deck giving way at a ship point thrown up to rain on the open decks within a
    /// reach round it, and some on the deck before an eye at a ship point, so high over its
    /// feet (`EYE_HEIGHT` as Unity's default), looking along a way (ship plane, unit; x along
    /// her, y across); no eye for none. Ship-local throughout.
    pub(crate) fn rain_from(
        &mut self,
        from: Vec3,
        reach: f64,
        eye: Option<Vec3>,
        looking: Vec2,
        eye_height: f64,
    ) {
        for index in 0..RAIN {
            for _ in 0..TRIES {
                let before_eye = index < RAIN_ON_EYE && eye.is_some();
                let target = if let (true, Some(seen)) = (before_eye, eye) {
                    let ahead = looking.rotated(self.range(-EYE_SPREAD, EYE_SPREAD));
                    let spot = Vec2::new(seen.x, seen.z)
                        + (ahead * self.range(BEFORE_EYE_LEAST, BEFORE_EYE_MOST));
                    self.open_deck(spot, seen.y - eye_height + 0.3)
                } else {
                    let turn = Vec2::from_angle(self.next() * std::f64::consts::PI * 2.0)
                        * self.range(1.0, reach);
                    self.open_deck(Vec2::new(from.x, from.z) + turn, from.y)
                };

                if target.y.is_nan() {
                    continue;
                }

                let mut skid = Vec3::ZERO;
                if before_eye {
                    let spot = Vec2::new(target.x, target.z);
                    let way = (spot - Vec2::new(from.x, from.z)).normalized();
                    let room = Rect2::new(spot, Vec2::new(0.0, 0.0)).grow(SKITTER);
                    let run = self.reach(spot, way, room, target.y, SKITTER);
                    skid = Vec3::new(way.x, 0.0, way.y) * run.max(0.0);
                }

                self.throw(from, target, skid);
                break;
            }
        }
    }

    /// `rain_from` with the eye at Unity's default height over its feet.
    pub fn rain(&mut self, from: Vec3, reach: f64, eye: Option<Vec3>, looking: Vec2) {
        self.rain_from(from, reach, eye, looking, EYE_HEIGHT as f64);
    }

    /// Loose gear sliding down a way (ship plane, unit) of the deck at a height over an area,
    /// from ahead of an eye at a ship point looking along a way, until it fetches up against
    /// whatever stands in its way, SLIDE_REACH at most: the longest clear run it found, where it
    /// starts in the ship plane (x, y) and how long it is (z), 0 long for none.
    pub fn slide(
        &mut self,
        area: Rect2,
        height: f64,
        downhill: Vec2,
        eye: Vec3,
        looking: Vec2,
    ) -> Vec3 {
        let mut longest = Vec3::ZERO;
        if downhill.x == 0.0 && downhill.y == 0.0 {
            return longest;
        }

        for _ in 0..SLIDES {
            let run = self.runway(area, height, downhill, eye, looking);
            if run.z < SLIDE_LEAST {
                continue;
            }

            if run.z > longest.z {
                longest = run;
            }

            let index = self.free();
            let yaw = self.next() * 360.0;
            let kick = self.range(KICK_LEAST, KICK_MOST);
            let bit = &mut self.bits[index];
            bit.at = Vec3::new(run.x, height + (PIECE.y * 0.5), run.y);
            bit.floor = height;
            bit.turn = angle_axis(yaw, glam::Vec3::Y);
            bit.flat = bit.turn;
            bit.tilted = bit.turn;
            bit.lying = LIE_DOWN;
            bit.axis = glam::Vec3::Y;

            // Jolted off down the deck by the lurch.
            self.set_sliding(index, Vec3::new(downhill.x, 0.0, downhill.y), run.z, kick);
            self.draw(index, 1.0);
        }

        longest
    }

    /// A deck's own planks falling from it, its middle at a ship point and its half-extent
    /// along her and across, so far down to the floor beneath: thrown up off it and gone as
    /// they come down there, where the deck itself lies wrecked.
    pub fn fall(&mut self, top: Vec3, half: Vec3, drop: f64) {
        let gravity = GRAVITY as f64;
        let seconds = SimMath::clamp(
            (2.0 * drop.max(0.2) / gravity).sqrt() + 0.15,
            0.35,
            CHUNK_SECONDS,
        );
        for _ in 0..CHUNK_COUNT / 2 {
            let index = self.next_chunk;
            self.next_chunk = (self.next_chunk + 1) % CHUNK_COUNT;
            let way = Vec3::new(self.range(-0.6, 0.6), 1.0, self.range(-0.6, 0.6)).normalized();
            let at = top
                + Vec3::new(
                    self.range(-half.x, half.x),
                    0.0,
                    self.range(-half.z, half.z),
                );
            let speed = self.range(CHUNK_SPEED_LEAST, CHUNK_SPEED_MOST);
            let yaw = self.next() * 360.0;
            let axis = glam::Vec3::new(
                self.range(-1.0, 1.0) as f32,
                self.range(-0.3, 0.3) as f32,
                1.0,
            )
            .normalize();
            let spin = self.range(90.0, 360.0) as f32;
            self.chunks[index] = Chunk {
                at,
                velocity: way * speed,
                floor: top.y - drop,
                left: seconds,
                turn: angle_axis(yaw, glam::Vec3::Y),
                axis,
                spin,
            };
        }
    }

    /// Moves every piece on by so many seconds of the match.
    pub fn advance(&mut self, seconds: f32) {
        let delta = seconds as f64;
        if self.out > 0 {
            for index in 0..CAP {
                match self.bits[index].state {
                    State::Flying => self.fly(index, delta),
                    State::Sliding => self.sliding(index, delta),
                    State::Resting => self.resting(index, delta),
                    State::Idle => {}
                }
            }
        }

        for index in 0..CHUNK_COUNT {
            if self.chunks[index].left > 0.0 {
                self.plunging(index, delta);
            }
        }
    }

    /// A clear run down the deck, SLIDE_REACH long at most, starting ahead of the eye — before
    /// it first, then further round it; under SLIDE_LEAST long where none was found.
    fn runway(
        &mut self,
        area: Rect2,
        height: f64,
        downhill: Vec2,
        eye: Vec3,
        looking: Vec2,
    ) -> Vec3 {
        for attempt in 0..TRIES {
            let spread = EYE_SPREAD * (attempt + 1) as f64;
            let ahead = looking.rotated(self.range(-spread, spread));
            let start =
                Vec2::new(eye.x, eye.z) + (ahead * self.range(SLIDE_AHEAD_LEAST, SLIDE_AHEAD_MOST));
            let reach = self.reach(start, downhill, area, height, SLIDE_REACH);
            if reach >= SLIDE_LEAST {
                return Vec3::new(start.x, start.y, reach);
            }
        }

        Vec3::ZERO
    }

    /// How far from a ship-plane start along a way a piece may go over the deck at a height
    /// within an area, in SLIDE_STEPs and so far at most, before something stands in its way:
    /// negative if it may not lie at the start.
    fn reach(&self, start: Vec2, way: Vec2, area: Rect2, height: f64, most: f64) -> f64 {
        let mut reach = 0.0;
        while reach < most && self.clear_at(start + (way * reach), area, height) {
            reach += SLIDE_STEP;
        }

        reach - SLIDE_STEP
    }

    /// Sets a piece sliding along a way (ship plane, unit) so fast, with so much room before
    /// what stands in its way.
    fn set_sliding(&mut self, index: usize, way: Vec3, room: f64, speed: f64) {
        let grip = self.range(GRIP_LEAST, GRIP_MOST);
        let spin = self.range(-SPIN, SPIN);
        let bit = &mut self.bits[index];
        bit.state = State::Sliding;
        bit.way = way;
        bit.room = room;
        bit.gone = 0.0;
        bit.speed = speed;
        bit.velocity = way * speed;
        bit.grip = grip;
        bit.spin = spin;
        bit.age = 0.0;
    }

    /// A piece lying where her deck is drawn too steep for it to stay: off down the slope, as far
    /// as there is clear deck; held for good once what stands in its way holds it.
    fn slip(&mut self, index: usize) {
        let gravity = GRAVITY as f64;
        let basis = self.world.basis;
        // The world's up in her ship space: its level part points up the deck.
        let up = Vec3::new(basis.x().y, basis.y().y, basis.z().y);
        let level = Vec2::new(up.x, up.z);
        let sine = level.length().min(1.0);
        let cosine = (1.0 - sine * sine).sqrt();
        let bit = self.bits[index];
        if sine <= 0.0 || gravity * sine <= gravity * cosine * bit.grip * STICK {
            return;
        }

        let way = level * (-1.0 / level.length());
        let spot = Vec2::new(bit.at.x, bit.at.z);
        let room = Rect2::new(spot, Vec2::new(0.0, 0.0)).grow(SLIDE_REACH * 2.0);
        let reach = self.reach(spot, way, room, bit.floor, SLIDE_REACH * 2.0);
        if reach < SLIDE_STEP {
            self.bits[index].pinned = true;
            return;
        }

        let grip = bit.grip;
        self.set_sliding(index, Vec3::new(way.x, 0.0, way.y), reach, 0.0);
        self.bits[index].grip = grip;
    }

    /// How steeply her deck falls along a way of her ship plane as she is drawn: the sine of
    /// its slope down that way (below zero up it), and the cosine.
    fn slope(&self, way: Vec3) -> (f64, f64) {
        let world = self.world.basis * way;
        let length = world.length();
        if length <= 0.0 {
            return (0.0, 1.0);
        }

        let sine = (-world.y / length).clamp(-1.0, 1.0);
        (sine, (1.0 - sine * sine).sqrt())
    }

    /// Whether a piece may lie at a ship-plane spot on the deck at a height over an area: on
    /// it, under the open sky, nothing standing there, no step down, and the sea not over it.
    fn clear_at(&self, spot: Vec2, area: Rect2, height: f64) -> bool {
        let room = Rect2::new(spot, Vec2::new(0.0, 0.0)).grow(PIECE.x * 0.5);
        if !area.encloses(room) || !self.clear_of(room, height, height + 0.5) {
            return false;
        }

        // No deck there at all is a step down too.
        let step = (self.deck_under(spot, height + 0.05) - height).abs();
        if step.is_nan() || step > 0.02 {
            return false;
        }

        let on = Vec3::new(spot.x, height, spot.y);
        !self.under_sea(on) && self.outdoors(on + Vec3::new(0.0, 0.3, 0.0))
    }

    /// Throws a piece from a ship point to come down at another, then skitter on a run (ship
    /// plane; zero for none).
    fn throw(&mut self, from: Vec3, target: Vec3, skid: Vec3) {
        let gravity = GRAVITY as f64;
        let index = self.free();
        let apex = from.y.max(target.y) + self.range(APEX_LEAST, APEX_MOST);
        let up = (2.0 * gravity * (apex - from.y)).sqrt();
        let flight = (up + (2.0 * gravity * (apex - target.y)).sqrt()) / gravity;
        let across = Vec3::new(target.x - from.x, 0.0, target.z - from.z) / flight;
        let yaw = self.next() * 360.0;
        let axis = glam::Vec3::new(
            self.range(-1.0, 1.0) as f32,
            self.range(-0.3, 0.3) as f32,
            1.0,
        )
        .normalize();
        let bit = &mut self.bits[index];
        bit.state = State::Flying;
        bit.at = from;
        bit.velocity = across + Vec3::new(0.0, up, 0.0);
        bit.floor = target.y;
        bit.target = target;
        bit.bounces = BOUNCES;
        bit.skid = skid;
        bit.turn = angle_axis(yaw, glam::Vec3::Y);
        bit.axis = axis;
        bit.age = 0.0;
        self.draw(index, 1.0);
    }

    fn fly(&mut self, index: usize, delta: f64) {
        let gravity = GRAVITY as f64;
        let bit = &mut self.bits[index];
        bit.age += delta;
        let mut velocity = bit.velocity;
        velocity = Vec3::new(velocity.x, velocity.y - (gravity * delta), velocity.z);
        let mut at = bit.at + (velocity * delta);
        let lying = bit.floor + (PIECE.y * 0.5);
        bit.turn = angle_axis(TUMBLE * delta * (180.0 / std::f64::consts::PI), bit.axis) * bit.turn;
        if at.y <= lying && velocity.y < 0.0 {
            at = Vec3::new(bit.target.x, lying, bit.target.z);
            if bit.bounces > 0 {
                bit.bounces -= 1;
                velocity = Vec3::new(0.0, -velocity.y * BOUNCE, 0.0);
            } else {
                self.land(index, at);
                return;
            }
        }

        bit.velocity = velocity;
        bit.at = at;
        self.draw(index, 1.0);
    }

    /// A piece down flat on the planks, skittering on if it came down before the eye.
    fn land(&mut self, index: usize, at: Vec3) {
        let grip = self.range(GRIP_LEAST, GRIP_MOST);
        let bit = &mut self.bits[index];
        bit.at = at;
        bit.state = State::Resting;
        bit.age = 0.0;
        bit.grip = grip;
        bit.pinned = false;
        let (yaw, _, _) = bit.turn.to_euler(EulerRot::YXZ);
        bit.tilted = bit.turn;
        bit.flat = Quat::from_axis_angle(glam::Vec3::Y, yaw);
        bit.lying = 0.0;
        let skid = bit.skid;
        let room = skid.length();
        if room >= SLIDE_LEAST {
            self.set_sliding(index, skid / room, room, SKITTER_SPEED);
        }

        self.draw(index, 1.0);
    }

    /// A piece sliding on: gravity down her deck's slope along its way, friction against its
    /// going, held where static friction holds it still; knocked back off what stands at the
    /// end of its room. In steps of a sixtieth of a second at most, whatever the frame rate.
    fn sliding(&mut self, index: usize, delta: f64) {
        let gravity = GRAVITY as f64;
        let (sine, cosine) = self.slope(self.bits[index].way);
        let steps = (delta * 60.0).ceil().max(1.0) as i32;
        let step = delta / steps as f64;
        let bit = &mut self.bits[index];
        for _ in 0..steps {
            bit.age += step;
            bit.lying += step;
            let down = gravity * sine;
            let friction = gravity * cosine * bit.grip;
            if bit.speed.abs() < STILL && down.abs() <= friction * STICK {
                bit.speed = 0.0;
            } else {
                let was = bit.speed;
                let against = if was != 0.0 {
                    was.signum()
                } else {
                    down.signum()
                };
                bit.speed += (down - against * friction) * step;
                // Friction stops it; it never turns it about.
                if was != 0.0 && bit.speed.signum() != was.signum() {
                    bit.speed = 0.0;
                }
            }

            let before = bit.gone;
            bit.gone = (bit.gone + bit.speed * step).max(0.0);
            if bit.gone >= bit.room && bit.speed > 0.0 {
                bit.gone = bit.room;
                bit.speed = -bit.speed * KNOCK;
            }

            let slid = (bit.gone - before).abs();
            bit.flat = Quat::from_axis_angle(glam::Vec3::Y, (bit.spin * slid) as f32) * bit.flat;
            bit.at = bit.at + bit.way * (bit.gone - before);
        }

        bit.velocity = bit.way * bit.speed;
        bit.turn = lain(bit);
        if bit.speed == 0.0 || bit.age >= SLIDE_MOST_SECONDS {
            bit.state = State::Resting;
            bit.age = 0.0;
            bit.speed = 0.0;
        }

        self.draw(index, 1.0);
    }

    fn resting(&mut self, index: usize, delta: f64) {
        if !self.bits[index].pinned && self.bits[index].age < REST {
            self.slip(index);
            if self.bits[index].state == State::Sliding {
                self.sliding(index, delta);
                return;
            }
        }

        let bit = &mut self.bits[index];
        bit.age += delta;
        bit.lying += delta;
        bit.turn = lain(bit);
        let left = 1.0 - ((bit.age - REST) / SHRINK);
        if left <= 0.0 {
            bit.state = State::Idle;
            bit.shown = false;
            self.out -= 1;
            return;
        }

        self.draw(index, left.min(1.0) as f32);
    }

    /// A deck's plank falling on, gone once it reaches the floor beneath or its time is up.
    fn plunging(&mut self, index: usize, delta: f64) {
        let gravity = GRAVITY as f64;
        let chunk = &mut self.chunks[index];
        chunk.left -= delta;
        let velocity = Vec3::new(
            chunk.velocity.x,
            chunk.velocity.y - (gravity * delta),
            chunk.velocity.z,
        );
        chunk.velocity = velocity;
        chunk.at = chunk.at + (velocity * delta);
        if chunk.left <= 0.0 || (chunk.at.y <= chunk.floor && velocity.y < 0.0) {
            chunk.left = 0.0;
            return;
        }

        chunk.turn = angle_axis(chunk.spin as f64 * delta, chunk.axis) * chunk.turn;
    }

    fn draw(&mut self, index: usize, scale: f32) {
        let bit = &mut self.bits[index];
        bit.scale = scale;
        bit.shown = true;
    }

    /// The open deck under a ship-plane spot at a height or lower, as a ship point on its
    /// planks; NaN height when there is none, it is roofed, it ends within FOOTING, or the sea
    /// is over it.
    fn open_deck(&self, spot: Vec2, below: f64) -> Vec3 {
        let deck = self.deck_under(spot, below);
        let none = Vec3::new(spot.x, f64::NAN, spot.y);
        if deck.is_nan() {
            return none;
        }

        let on = Vec3::new(spot.x, deck, spot.y);
        if !self.outdoors(on + Vec3::new(0.0, 0.3, 0.0)) {
            return none;
        }

        let footing = Rect2::new(
            spot - Vec2::new(FOOTING, FOOTING),
            Vec2::new(FOOTING * 2.0, FOOTING * 2.0),
        );
        if !self.clear_of(footing, deck, deck + 0.3) || self.under_sea(on) {
            return none;
        }

        on
    }

    /// Whether a ship point is under the sea as she is drawn: where `place` stands her.
    fn under_sea(&self, on: Vec3) -> bool {
        ((self.world * on).y as f32) < 0.05
    }

    /// Whether a ship point stands out under the open sky: in none of her cells.
    fn outdoors(&self, point: Vec3) -> bool {
        self.cells
            .as_ref()
            .is_none_or(|cells| cells.cell_at(point) < 0)
    }

    /// The highest deck still standing at or below a height under a ship-plane point
    /// (ShipSpace.deck_under); NaN when none.
    fn deck_under(&self, point: Vec2, height: f64) -> f64 {
        let reach = height + SLIVER;
        let mut found = f64::NAN;
        for platform in &self.layout.platforms {
            if platform.height <= reach
                && (found.is_nan() || platform.height > found)
                && platform.contains(point.x, point.y)
                && !self.gone.contains(&platform.name)
            {
                found = platform.height;
            }
        }

        found
    }

    /// Whether nothing stands in an area of the ship plane between two heights, no ramp
    /// crosses it, and the deck at the lower runs under all of it (ShipSpace.clear, C#'s private
    /// `Clear`).
    fn clear_of(&self, area: Rect2, bottom: f64, top: f64) -> bool {
        for blocker in &self.layout.blockers {
            if blocker.top <= bottom + SLIVER || blocker.bottom >= top - SLIVER {
                continue;
            }

            if blocker.shape == BlockerShape::Box {
                if area.grow(-SLIVER).intersects(blocker.area, false) {
                    return false;
                }
            } else {
                let nearest = Vec2::new(
                    SimMath::clamp(blocker.centre.x, area.position.x, area.end().x),
                    SimMath::clamp(blocker.centre.y, area.position.y, area.end().y),
                );
                if (nearest - blocker.centre).length() < blocker.radius {
                    return false;
                }
            }
        }

        if self
            .layout
            .ramps
            .iter()
            .any(|ramp| area.intersects(ramp.area, false))
        {
            return false;
        }

        let corners = [
            area.position,
            area.end(),
            area.get_center(),
            Vec2::new(area.position.x, area.end().y),
            Vec2::new(area.end().x, area.position.y),
        ];
        corners
            .iter()
            .all(|&corner| (self.deck_under(corner, bottom) - bottom).abs() < 1e-5)
    }

    /// A piece not out, or else the one out longest.
    fn free(&mut self) -> usize {
        let mut oldest = 0;
        for index in 0..CAP {
            if self.bits[index].state == State::Idle {
                self.out += 1;
                return index;
            }

            if self.bits[index].age > self.bits[oldest].age {
                oldest = index;
            }
        }

        oldest
    }

    /// The next of its own stream, 0…1 (xorshift64*, as `Flotsam`'s).
    fn next(&mut self) -> f64 {
        self.random.share_f64()
    }

    fn range(&mut self, least: f64, most: f64) -> f64 {
        least + ((most - least) * self.next())
    }
}

/// A piece's turn come down: from its tumble to flat on its heading over LIE_DOWN.
fn lain(bit: &Bit) -> Quat {
    let share = (bit.lying / LIE_DOWN).clamp(0.0, 1.0) as f32;
    bit.tilted
        .slerp(bit.flat, share * share * (3.0 - 2.0 * share))
}

/// Unity's `Quaternion.AngleAxis`: a turn of so many degrees about an axis.
fn angle_axis(degrees: f64, axis: glam::Vec3) -> Quat {
    Quat::from_axis_angle(
        axis.normalize_or(glam::Vec3::Y),
        degrees.to_radians() as f32,
    )
}

/// A box of a size given in ship axes, centred on its pivot.
fn box_mesh(size: Vec3) -> MeshBuilder {
    let mut built = MeshBuilder::new(1);
    let half = axes::point(size) * 0.5;
    built.cuboid(0, -half, half);
    built
}
