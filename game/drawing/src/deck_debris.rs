//! Splinters, sliding gear and falling planks on her decks. Drawn only, in ship space.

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

/// Pieces out at most, the oldest reused.
pub const CAP: usize = 24;

/// A collapse's rain, some before the eye: metres ahead, radians round its way.
pub(crate) const RAIN: usize = 12;
pub const RAIN_ON_EYE: usize = 8;
pub(crate) const BEFORE_EYE_LEAST: f64 = 2.0;
pub const BEFORE_EYE_MOST: f64 = 6.0;
pub(crate) const EYE_SPREAD: f64 = 0.7;

/// A slide's pieces start ahead of the eye and need SLIDE_LEAST of clear deck, metres.
pub(crate) const SLIDES: usize = 6;
pub(crate) const SLIDE_AHEAD_LEAST: f64 = 1.5;
pub(crate) const SLIDE_AHEAD_MOST: f64 = 7.0;
pub const SLIDE_REACH: f64 = 2.2;
pub const SLIDE_LEAST: f64 = 0.5;
pub(crate) const SLIDE_STEP: f64 = 0.25;
pub const SLIDE_SECONDS: f64 = 1.3;
pub const SLIDE_MOST_SECONDS: f64 = 4.0;

/// Wet planks: kinetic grip, static STICK times it; kicks and STILL in m/s, SPIN rad/m.
pub(crate) const GRIP_LEAST: f64 = 0.3;
pub(crate) const GRIP_MOST: f64 = 0.45;
pub(crate) const STICK: f64 = 1.25;
pub(crate) const KICK_LEAST: f64 = 0.8;
pub const KICK_MOST: f64 = 1.8;
pub(crate) const KNOCK: f64 = 0.2;
pub(crate) const STILL: f64 = 0.02;
pub(crate) const SPIN: f64 = 0.9;
/// Seconds from tumble to flat.
pub(crate) const LIE_DOWN: f64 = 0.12;

/// A piece down before the eye skitters on the way it flew: metres, m/s.
pub(crate) const SKITTER: f64 = 1.8;
pub(crate) const SKITTER_SPEED: f64 = 3.0;

/// Metres a thrown piece climbs over its start.
pub(crate) const APEX_LEAST: f64 = 1.2;
pub(crate) const APEX_MOST: f64 = 3.0;

/// Bounces in place: speed kept across the deck could bounce it off the deck it was aimed at.
pub const BOUNCE: f64 = 0.3;
pub(crate) const BOUNCES: i32 = 2;

/// A piece comes down only where its deck reaches this far round it.
pub const FOOTING: f64 = 0.4;

/// Seconds lying still, then shrinking away.
pub const REST: f64 = 1.8;
pub const SHRINK: f64 = 0.5;

/// Ship axes: along her, up, across; TUMBLE in radians a second.
pub const PIECE: Vec3 = Vec3::new(0.3, 0.05, 0.11);
pub(crate) const TUMBLE: f64 = 9.0;

pub(crate) const TRIES: usize = 6;

/// A deck's wreckage falling beneath it (the Godot game's CHUNKS, there a particle burst).
pub(crate) const CHUNK_COUNT: usize = 20;
pub(crate) const CHUNK: Vec3 = Vec3::new(1.2, 0.1, 0.22);
pub(crate) const CHUNK_SPEED_LEAST: f64 = 0.4;
pub(crate) const CHUNK_SPEED_MOST: f64 = 2.0;
pub const CHUNK_SECONDS: f64 = 1.6;

/// Metres within which decks' heights compare equal.
pub const SLIVER: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum State {
    #[default]
    Idle,
    Flying,
    Sliding,
    Resting,
}

/// In her ship space (the drawing's axes), scale 0…1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    pub at: glam::Vec3,
    pub turn: Quat,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Bit {
    state: State,
    /// Ship-local; `turn` is in the drawn ship's space.
    at: Vec3,
    velocity: Vec3,
    floor: f64,
    target: Vec3,
    turn: Quat,
    axis: glam::Vec3,
    age: f64,
    bounces: i32,
    /// Ship plane, unit; `room` is how far before what stands there, `speed` below zero back up.
    way: Vec3,
    room: f64,
    gone: f64,
    speed: f64,
    grip: f64,
    spin: f64,
    tilted: Quat,
    flat: Quat,
    lying: f64,
    /// Lying against what stands in its way down the deck: it slips no further.
    pinned: bool,
    /// Ship plane: the run skittered once down; zero for none.
    skid: Vec3,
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
    /// Decks given way: nothing lands or slides on one.
    gone: HashSet<String>,
    /// Her ship space to the world's, as the node it hangs under is drawn.
    world: Transform3D,
    bits: [Bit; CAP],
    chunks: [Chunk; CHUNK_COUNT],
    next_chunk: usize,
    out: usize,
    random: Draws,
}

impl DeckDebris {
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

    pub fn setup(&mut self, layout: Arc<ShipLayout>) {
        self.cells = layout
            .structure
            .as_ref()
            .map(|s| CellMap::new(Arc::clone(s)));
        self.layout = layout;
        self.clear();
    }

    /// Unity's parent's transform; a point under the sea there is no place to land.
    pub fn place(&mut self, ship_to_world: Transform3D) {
        self.world = ship_to_world;
    }

    pub fn fallen<'a>(&mut self, collapsed: impl IntoIterator<Item = &'a String>) {
        self.gone.clear();
        self.gone.extend(collapsed.into_iter().cloned());
    }

    /// A replay sought.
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

    pub fn count(&self) -> usize {
        self.out
    }

    pub fn falling(&self) -> usize {
        self.chunks.iter().filter(|chunk| chunk.left > 0.0).count()
    }

    /// Ship-local.
    pub fn lying(&self) -> Vec<Vec3> {
        self.bits
            .iter()
            .filter(|bit| bit.state == State::Resting)
            .map(|bit| bit.at)
            .collect()
    }

    /// For its tests.
    pub fn shown(&self) -> Vec<(Vec3, f32)> {
        self.bits
            .iter()
            .filter(|bit| bit.state != State::Idle)
            .map(|bit| (bit.at, bit.scale))
            .collect()
    }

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

    pub fn piece_mesh() -> MeshBuilder {
        box_mesh(PIECE)
    }

    pub fn chunk_mesh() -> MeshBuilder {
        box_mesh(CHUNK)
    }

    /// Ship-local; `looking` in the ship plane, unit (x along her, y across).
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

    /// The longest clear run: start in the ship plane (x, y), length (z); 0 long for none.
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

            self.set_sliding(index, Vec3::new(downhill.x, 0.0, downhill.y), run.z, kick);
            self.draw(index, 1.0);
        }

        longest
    }

    /// Gone as they reach the floor `drop` beneath, where the deck itself lies wrecked.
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

    /// Looked for before the eye first, then further round it; under SLIDE_LEAST for none.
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

    /// In SLIDE_STEPs; negative if it may not lie at the start.
    fn reach(&self, start: Vec2, way: Vec2, area: Rect2, height: f64, most: f64) -> f64 {
        let mut reach = 0.0;
        while reach < most && self.clear_at(start + (way * reach), area, height) {
            reach += SLIDE_STEP;
        }

        reach - SLIDE_STEP
    }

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

    /// Off down a deck too steep to stay on; held for good once what stands in its way holds it.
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

    /// Sine (below zero uphill) and cosine of her deck's slope along a way, as she is drawn.
    fn slope(&self, way: Vec3) -> (f64, f64) {
        let world = self.world.basis * way;
        let length = world.length();
        if length <= 0.0 {
            return (0.0, 1.0);
        }

        let sine = (-world.y / length).clamp(-1.0, 1.0);
        (sine, (1.0 - sine * sine).sqrt())
    }

    /// On the area, under open sky, nothing there, no step down, the sea not over it.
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

    /// In steps of a sixtieth of a second at most, whatever the frame rate.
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

    /// NaN height when none, roofed, ending within FOOTING, or under the sea.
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

    fn under_sea(&self, on: Vec3) -> bool {
        ((self.world * on).y as f32) < 0.05
    }

    fn outdoors(&self, point: Vec3) -> bool {
        self.cells
            .as_ref()
            .is_none_or(|cells| cells.cell_at(point) < 0)
    }

    /// ShipSpace.deck_under, decks given way left out; NaN when none.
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

    /// Nothing there, no ramp, the deck under all of it (ShipSpace.clear, C#'s private `Clear`).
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

    /// 0…1, xorshift64* as `Flotsam`'s.
    fn next(&mut self) -> f64 {
        self.random.share_f64()
    }

    fn range(&mut self, least: f64, most: f64) -> f64 {
        least + ((most - least) * self.next())
    }
}

/// From its tumble to flat on its heading over LIE_DOWN, smoothstepped.
fn lain(bit: &Bit) -> Quat {
    let share = (bit.lying / LIE_DOWN).clamp(0.0, 1.0) as f32;
    bit.tilted
        .slerp(bit.flat, share * share * (3.0 - 2.0 * share))
}

/// Unity's `Quaternion.AngleAxis`, in degrees.
fn angle_axis(degrees: f64, axis: glam::Vec3) -> Quat {
    Quat::from_axis_angle(
        axis.normalize_or(glam::Vec3::Y),
        degrees.to_radians() as f32,
    )
}

/// Size in ship axes, centred on its pivot.
fn box_mesh(size: Vec3) -> MeshBuilder {
    let mut built = MeshBuilder::new(1);
    let half = axes::point(size) * 0.5;
    built.cuboid(0, -half, half);
    built
}
