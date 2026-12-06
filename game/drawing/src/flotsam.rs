//! Wreckage on the sea (Unity's `Flotsam`; the Godot game's Flotsam): planks, crates, deck
//! chairs and lifebelts, each thrown from her onto the sea, plunging in, bobbing back up and
//! floating low in it on the waves as they are drawn, drifting with the water and the wind and
//! slowly away from her. Small and low — a few centimetres of each stand out of the water —
//! so none reads as a raft; the rules have none, and nothing here is a surface (D6): drawn
//! only. At most `CAP` pieces: once every one is out, the one out longest is thrown again.
//! World space, the engine's axes (x her bow's way at rest, y up, z starboard).
//!
//! **Afloat.** Each piece is a small rigid body on the drawn sea (`Swell`). It feels the face at
//! the four corners of its footprint (`Hull::half`, turned with it): their mean is its float
//! line, their slopes along and across it the tilt it is pushed to. Heave and tilt are springs
//! toward these, damped against the face's own motion (the water's, not still water's), each
//! piece with its own: a light lifebelt rides every ripple, a heavy crate wallows behind the
//! short waves and bobs less on them. Out of the water it only falls. The water carries it with
//! the waves' orbital motion where it floats, the wind drives it slowly along, it drifts away
//! from her, and the slope turns a long piece beam-on to the waves.
//!
//! **Entry.** A piece coming down on the sea keeps some of its speed: it plunges under its float
//! line and pops back, overshooting a little, and leaves an `Entry` — where, and how hard by
//! its fall — for the client to splash (`take_entries`).
//!
//! **Clocks.** A piece flies by the match's clock (`advance`, zero while paused) and floats by
//! the sea's, the time the ocean is drawn at (`ride`), so it stays on the waves drawn even
//! while the match stands still. Both move every piece in fixed steps of `STEP`, the same
//! whatever the frame rate; afloat, a piece is drawn between its last two steps. A piece landing
//! starts afloat at the sea's time the match had reached: the sea's time last ridden plus the
//! match's since. Nothing reads a wall clock or a global random stream: given the same throws,
//! match seconds and sea times, it moves the same.
//!
//! **Client glue.** At load, upload the four meshes `meshes()` gives (indexed by
//! `fx_cue::Piece as usize`): the first three in her planks' paint, the lifebelt in a
//! lifebuoy's two (`ship_drawing::LIFEBUOY`), shadowless, on the open-air layer; give it the
//! drawn sea (`set_swell`). For each `FxCue` of kind `Flotsam` played, call `throw`; each
//! frame call `advance` with the match seconds gone by, then `see_from` with the eye and
//! `ride` with the time the ocean is drawn at; splash each of `take_entries`; draw each
//! `pieces()` entry that is out at its `at` turned by `turn`. `clear` on a replay seek.

use crate::fx_cue::Piece;
use crate::mesh_builder::MeshBuilder;
use crate::swell::{Swell, MAX_WAVES};
use glam::{Quat, Vec2, Vec3};

pub const CAP: usize = 18;
pub const GRAVITY: f32 = 9.8;
/// Seconds a piece is in the air, at least and at most.
pub const FLIGHT_LEAST: f32 = 0.45;
pub const FLIGHT_MOST: f32 = 1.6;
/// Seconds of one step of a piece's motion, flying or afloat.
pub const STEP: f32 = 1.0 / 120.0;
/// The most steps afloat one `ride` takes: a longer gap of the sea's clock (a hitch) is jumped.
pub const MOST_STEPS: i64 = 60;
/// How fast it tumbles in the air, and turns on the water as it lands at most, radians a
/// second.
pub const TUMBLE: f32 = 6.0;
pub const TURN: f32 = 0.25;
/// Coming down on the sea a piece keeps this share of its speed down, at most PLUNGE_MOST m/s,
/// and this share of its speed across.
pub const ENTRY_DOWN: f32 = 0.45;
pub const PLUNGE_MOST: f32 = 3.5;
pub const ENTRY_ACROSS: f32 = 0.35;
/// It comes down tilted as it tumbled, this far at most, in radians.
pub const TILT_MOST: f32 = 0.7;
/// Metres a second it drifts away from her through the water, and the wind drives one of full
/// windage along.
pub const AWAY: f32 = 0.1;
pub const WIND_DRIFT: f32 = 0.12;
/// How hard the slope turns a long piece beam-on to the waves, and how fast its turning dies
/// away, a second.
pub const YAW_PULL: f32 = 60.0;
pub const YAW_DRAG: f32 = 1.2;
/// Coming down this fast, in m/s, its splash is at full; at least this share of full.
pub const SPLASH_FALL: f32 = 7.0;
pub const SPLASH_LEAST: f32 = 0.2;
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

/// How a piece floats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    /// Half its footprint along its length (x) and across it (z), in metres: where it feels
    /// the sea.
    pub half: Vec2,
    /// How fast it heaves back to its float line, in radians a second (√(g / draft) for a box,
    /// less the more water it drags with it), and how damped (1 critically).
    pub heave: f32,
    pub heave_damping: f32,
    /// How fast it rights itself to the face's slope, and how damped.
    pub tilt: f32,
    pub tilt_damping: f32,
    /// Seconds the water takes to bring it to the water's own speed.
    pub drag: f32,
    /// The share of WIND_DRIFT the wind drives it at: what of it stands out to catch it.
    pub windage: f32,
    /// How much longer than wide it is (0 round or square): how hard the slope turns it.
    pub long: f32,
    /// How big its splash is, a crate's 1.
    pub splash: f32,
}

/// How each piece floats: a plank and a chair light and quick, long, turned by the slope; a
/// crate deep and slow, wallowing; a lifebelt lightest, riding every ripple.
pub fn hull(piece: Piece) -> Hull {
    match piece {
        Piece::Plank => Hull {
            half: Vec2::new(PLANK.x * 0.5, PLANK.z * 0.5),
            heave: 9.0,
            heave_damping: 0.45,
            tilt: 10.0,
            tilt_damping: 0.5,
            drag: 0.8,
            windage: 0.6,
            long: 0.75,
            splash: 0.6,
        },
        Piece::Crate => Hull {
            half: Vec2::splat(CRATE_SIDE * 0.5),
            heave: 3.8,
            heave_damping: 0.5,
            tilt: 2.6,
            tilt_damping: 0.3,
            drag: 2.0,
            windage: 0.3,
            long: 0.0,
            splash: 1.0,
        },
        Piece::Chair => Hull {
            half: Vec2::new(0.7, 0.28),
            heave: 7.0,
            heave_damping: 0.45,
            tilt: 7.0,
            tilt_damping: 0.45,
            drag: 1.0,
            windage: 0.8,
            long: 0.45,
            splash: 0.75,
        },
        Piece::Lifebelt => Hull {
            // Corners on the ring: (r·0.7, r·0.7) lies on it.
            half: Vec2::splat(BELT_RADIUS * 0.7),
            heave: 12.0,
            heave_damping: 0.55,
            tilt: 13.0,
            tilt_damping: 0.55,
            drag: 0.5,
            windage: 1.0,
            long: 0.0,
            splash: 0.5,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Idle,
    Flying,
    Afloat,
}

/// A piece come down on the sea: where (world, on the face), how hard (0…1, by its fall), and
/// how big a splash its size makes (`Hull::splash`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub at: Vec3,
    pub strength: f32,
    pub size: f32,
}

/// One piece of wreckage: what it is, where it is drawn and how it is turned.
#[derive(Clone, Copy, Debug)]
pub struct Flot {
    pub state: State,
    pub piece: Piece,
    pub at: Vec3,
    pub turn: Quat,
    /// Where it is and how fast it goes; flying, its turn and tumble axis.
    body: Vec3,
    velocity: Vec3,
    spin: Quat,
    tumble: Vec3,
    /// Afloat: its heading and turning, its tilt along and across (pitch, roll) and their rates.
    yaw: f32,
    yaw_rate: f32,
    tilt: Vec2,
    tilt_rate: Vec2,
    away: Vec2,
    /// Seconds out.
    age: f32,
    /// The face it felt last step: its float line and its slopes along and across.
    felt: Option<(f32, Vec2)>,
    /// Afloat: the sea's step it has been moved to, and where it stood and how it was turned
    /// the step before and now.
    stepped: i64,
    was: (Vec3, Quat),
    now: (Vec3, Quat),
}

impl Default for Flot {
    fn default() -> Self {
        Flot {
            state: State::Idle,
            piece: Piece::Plank,
            at: Vec3::ZERO,
            turn: Quat::IDENTITY,
            body: Vec3::ZERO,
            velocity: Vec3::ZERO,
            spin: Quat::IDENTITY,
            tumble: Vec3::Z,
            yaw: 0.0,
            yaw_rate: 0.0,
            tilt: Vec2::ZERO,
            tilt_rate: Vec2::ZERO,
            away: Vec2::X,
            age: 0.0,
            felt: None,
            stepped: 0,
            was: (Vec3::ZERO, Quat::IDENTITY),
            now: (Vec3::ZERO, Quat::IDENTITY),
        }
    }
}

impl Flot {
    /// Its tilt along and across it (pitch, roll), in radians.
    pub fn tilt(&self) -> Vec2 {
        self.tilt
    }

    /// How fast it is moving, m/s.
    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }
}

pub struct Flotsam {
    pieces: [Flot; CAP],
    random: u64,
    swell: Swell,
    /// The eye (world x, z), whose distance says which waves are drawn round a piece.
    eye: Option<Vec2>,
    /// The match's seconds flown and the flying steps taken of them; the flying steps taken as
    /// the sea was last ridden.
    flown: f64,
    flying_steps: i64,
    flying_at_ride: i64,
    /// The sea's step last ridden to, and its time; none before the first ride.
    ridden: Option<i64>,
    sea_time: f32,
    entries: Vec<Entry>,
}

impl Default for Flotsam {
    fn default() -> Self {
        Flotsam::new()
    }
}

impl Flotsam {
    /// Its pieces, on a sea with no waves at its mean plane till `set_swell`.
    pub fn new() -> Flotsam {
        Flotsam {
            pieces: [Flot::default(); CAP],
            random: 1912,
            swell: Swell::flat(0.0),
            eye: None,
            flown: 0.0,
            flying_steps: 0,
            flying_at_ride: 0,
            ridden: None,
            sea_time: 0.0,
            entries: Vec::new(),
        }
    }

    /// The sea as drawn: its pieces ride its waves.
    pub fn set_swell(&mut self, swell: Swell) {
        self.swell = swell;
    }

    pub fn swell(&self) -> &Swell {
        &self.swell
    }

    /// Where the eye is this frame (world): far from it a piece rides only the long waves, as
    /// the ocean draws only those there.
    pub fn see_from(&mut self, eye: Vec3) {
        self.eye = Some(Vec2::new(eye.x, eye.z));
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

    /// The pieces come down on the sea since last asked, to splash.
    pub fn take_entries(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.entries)
    }

    /// Throws a piece from a point of the world to come down on the sea at another and drift on
    /// along a way (world x, z).
    pub fn throw(&mut self, piece: Piece, from: Vec3, to: Vec3, away: Vec2) {
        let index = self.free();
        let sea = self.face_at(Vec2::new(to.x, to.z), self.sea_time);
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
            body: from,
            velocity: (target - from) / flight + Vec3::Y * (GRAVITY * flight * 0.5),
            spin,
            tumble,
            yaw_rate: turning,
            away: if away.length_squared() > 0.0 {
                away.normalize()
            } else {
                Vec2::X
            },
            ..Flot::default()
        };
    }

    /// Every piece gone: a replay sought.
    pub fn clear(&mut self) {
        for piece in &mut self.pieces {
            piece.state = State::Idle;
        }
        self.entries.clear();
    }

    /// Flies every piece in the air on by so many seconds of the match, in steps of STEP.
    pub fn advance(&mut self, seconds: f32) {
        if seconds <= 0.0 {
            return;
        }

        self.flown += seconds as f64;
        let target = (self.flown / STEP as f64 + 1e-3).floor() as i64;
        while self.flying_steps < target {
            self.flying_steps += 1;
            let mut flying = false;
            for index in 0..CAP {
                if self.pieces[index].state == State::Flying {
                    self.fly(index);
                    flying = true;
                }
            }

            if !flying {
                self.flying_steps = target;
            }
        }
    }

    /// Floats every piece on the sea on to a time of the sea's clock (the ocean's), in steps
    /// of STEP, and draws each between its last two. A clock gone back starts afresh; one gone
    /// on by more than MOST_STEPS is jumped to MOST_STEPS before.
    pub fn ride(&mut self, sea_time: f32) {
        let steps = sea_time as f64 / STEP as f64;
        let target = (steps + 1e-3).floor() as i64;
        let between = (steps - target as f64).clamp(0.0, 1.0) as f32;
        let ridden = match self.ridden {
            Some(ridden) if ridden <= target => ridden,
            _ => target,
        };
        let from = ridden.max(target - MOST_STEPS);
        self.ridden = Some(target);
        self.sea_time = sea_time;
        self.flying_at_ride = self.flying_steps;
        for index in 0..CAP {
            if self.pieces[index].state != State::Afloat {
                continue;
            }

            let mut flot = self.pieces[index];
            if flot.stepped < from || flot.stepped > target + MOST_STEPS {
                flot.stepped = from;
                flot.was = flot.now;
            }

            let shares = self.shares_at(flot.body);
            while flot.stepped < target {
                flot.stepped += 1;
                flot.was = flot.now;
                let time = flot.stepped as f32 * STEP;
                self.float(&mut flot, time, &shares);
                flot.now = (flot.body, flot.turn);
            }

            if flot.stepped == target {
                flot.at = flot.was.0.lerp(flot.now.0, between);
                flot.turn = flot.was.1.slerp(flot.now.1, between);
            } else {
                flot.at = flot.now.0;
                flot.turn = flot.now.1;
            }

            self.pieces[index] = flot;
        }
    }

    /// One step of a piece in the air: into the sea once it reaches the face.
    fn fly(&mut self, index: usize) {
        let mut flot = self.pieces[index];
        flot.age += STEP;
        let at = flot.body + flot.velocity * STEP + Vec3::NEG_Y * (GRAVITY * STEP * STEP * 0.5);
        flot.velocity.y -= GRAVITY * STEP;
        // The sea's time the match has reached: its own last ridden, and the match's since.
        let stepped = self.ridden.unwrap_or(0)
            + (self.flying_steps - self.flying_at_ride).clamp(0, MOST_STEPS);
        let sea = self.face_at(Vec2::new(at.x, at.z), stepped as f32 * STEP);
        flot.spin = Quat::from_axis_angle(flot.tumble, TUMBLE * STEP) * flot.spin;
        if at.y > sea || flot.velocity.y > 0.0 {
            flot.body = at;
            flot.at = at;
            flot.turn = flot.spin;
            self.pieces[index] = flot;
            return;
        }

        // In: plunging on under its float line with what it keeps of its speed.
        let hull = hull(flot.piece);
        let down = -flot.velocity.y;
        let landed = Vec3::new(at.x, sea, at.z);
        self.entries.push(Entry {
            at: landed,
            strength: (down / SPLASH_FALL).clamp(SPLASH_LEAST, 1.0),
            size: hull.splash,
        });
        let (yaw, tilt) = level_of(flot.spin);
        flot.state = State::Afloat;
        flot.age = 0.0;
        flot.body = landed;
        flot.velocity = Vec3::new(
            flot.velocity.x * ENTRY_ACROSS,
            -(down * ENTRY_DOWN).min(PLUNGE_MOST),
            flot.velocity.z * ENTRY_ACROSS,
        );
        flot.yaw = yaw;
        flot.tilt = tilt;
        flot.tilt_rate = Vec2::ZERO;
        flot.felt = None;
        flot.stepped = stepped;
        flot.turn = turned(yaw, tilt);
        flot.at = landed;
        flot.now = (landed, flot.turn);
        flot.was = flot.now;
        self.pieces[index] = flot;
    }

    /// One step of a piece afloat, to a time of the sea's clock.
    fn float(&self, flot: &mut Flot, time: f32, shares: &[f32; MAX_WAVES]) {
        let hull = hull(flot.piece);
        let (line, slope, flow) = self.feel(flot.body, flot.yaw, &hull, time, shares);
        let (line_rate, slope_rate) = match flot.felt {
            Some((was_line, was_slope)) => ((line - was_line) / STEP, (slope - was_slope) / STEP),
            None => (0.0, Vec2::ZERO),
        };
        flot.felt = Some((line, slope));

        // Heave: a spring to its float line, damped against the face's own rise and fall; out
        // of the water it only falls.
        let spring = -hull.heave * hull.heave * (flot.body.y - line);
        let up = if spring <= -GRAVITY {
            -GRAVITY
        } else {
            spring - 2.0 * hull.heave_damping * hull.heave * (flot.velocity.y - line_rate)
        };
        flot.velocity.y += up * STEP;
        flot.body.y += flot.velocity.y * STEP;

        // Tilt: along it rising with the face's slope along, across it with the slope across.
        let aim = Vec2::new(slope.x.atan(), -slope.y.atan());
        let aim_rate = Vec2::new(
            slope_rate.x / (1.0 + slope.x * slope.x),
            -slope_rate.y / (1.0 + slope.y * slope.y),
        );
        let righting = (aim - flot.tilt) * (hull.tilt * hull.tilt)
            - (flot.tilt_rate - aim_rate) * (2.0 * hull.tilt_damping * hull.tilt);
        flot.tilt_rate += righting * STEP;
        flot.tilt += flot.tilt_rate * STEP;

        // Heading: a long piece pulled beam-on to the waves, the slope along it to nothing.
        let pull = YAW_PULL * hull.long * slope.x * slope.y - YAW_DRAG * flot.yaw_rate;
        flot.yaw_rate += pull * STEP;
        flot.yaw += flot.yaw_rate * STEP;

        // Across: brought to the water's speed — the waves' orbits, the wind's drift and its
        // own away from her.
        let water = flow + self.swell.wind * (WIND_DRIFT * hull.windage) + flot.away * AWAY;
        let keep = (-STEP / hull.drag).exp();
        let across = water + (Vec2::new(flot.velocity.x, flot.velocity.z) - water) * keep;
        flot.velocity.x = across.x;
        flot.velocity.z = across.y;
        flot.body.x += across.x * STEP;
        flot.body.z += across.y * STEP;
        flot.age += STEP;
        flot.turn = turned(flot.yaw, flot.tilt);
    }

    /// The face under a piece's four corners at a time: their mean height (its float line),
    /// the slopes along it and across it, and the water's mean speed across (world x, z).
    fn feel(
        &self,
        at: Vec3,
        yaw: f32,
        hull: &Hull,
        time: f32,
        shares: &[f32; MAX_WAVES],
    ) -> (f32, Vec2, Vec2) {
        let (sin, cos) = yaw.sin_cos();
        let along = Vec2::new(cos, -sin) * hull.half.x;
        let across = Vec2::new(sin, cos) * hull.half.y;
        let middle = Vec2::new(at.x, at.z);
        let mut heights = [0.0; 4];
        let mut flow = Vec2::ZERO;
        let corners = [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
        for (height, (a, c)) in heights.iter_mut().zip(corners) {
            let face = self
                .swell
                .face(middle + along * a + across * c, time, shares);
            *height = face.height;
            flow += face.flow * 0.25;
        }

        let line = heights.iter().sum::<f32>() * 0.25;
        let slope = Vec2::new(
            (heights[0] + heights[1] - heights[2] - heights[3]) / (4.0 * hull.half.x),
            (heights[0] + heights[2] - heights[1] - heights[3]) / (4.0 * hull.half.y),
        );
        (line, slope, flow)
    }

    /// The face's height over a point at a time, as drawn round it from the eye.
    fn face_at(&self, at: Vec2, time: f32) -> f32 {
        let shares = self.shares_at(Vec3::new(at.x, 0.0, at.y));
        self.swell.face(at, time, &shares).height
    }

    fn shares_at(&self, at: Vec3) -> [f32; MAX_WAVES] {
        let distance = self.eye.map(|eye| eye.distance(Vec2::new(at.x, at.z)));
        self.swell.shares(distance)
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

/// A piece afloat turned: to its heading about the up, then tilted along it (pitch, about its
/// across) and across it (roll, about its length).
fn turned(yaw: f32, tilt: Vec2) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_z(tilt.x) * Quat::from_rotation_x(tilt.y)
}

/// A tumbling piece's turn as it comes down: its heading, and its tilt along and across as far
/// as TILT_MOST.
fn level_of(spin: Quat) -> (f32, Vec2) {
    let along = spin * Vec3::X;
    let across = spin * Vec3::Z;
    let yaw = if along.x.abs() + along.z.abs() > 1e-4 {
        (-along.z).atan2(along.x)
    } else {
        across.x.atan2(across.z)
    };
    let pitch = along.y.clamp(-1.0, 1.0).asin();
    let roll = -across.y.clamp(-1.0, 1.0).asin();
    (
        yaw,
        Vec2::new(pitch, roll).clamp(Vec2::splat(-TILT_MOST), Vec2::splat(TILT_MOST)),
    )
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
