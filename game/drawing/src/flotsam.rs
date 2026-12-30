//! Wreckage thrown from her, riding the drawn sea in fixed `STEP`s: alike at any frame rate.

use crate::fx_cue::Piece;
use crate::maths::{Draws, GRAVITY};
use crate::mesh_builder::MeshBuilder;
use crate::swell::{Swell, MAX_WAVES};
use glam::{Quat, Vec2, Vec3};

pub const CAP: usize = 18;
/// Seconds.
pub(crate) const FLIGHT_LEAST: f32 = 0.45;
pub(crate) const FLIGHT_MOST: f32 = 1.6;
pub const STEP: f32 = 1.0 / 120.0;
/// A longer gap of the sea's clock (a hitch) is jumped.
pub(crate) const MOST_STEPS: i64 = 60;
/// Radians a second; TURN is the most it turns on the water as it lands.
pub(crate) const TUMBLE: f32 = 6.0;
pub const TURN: f32 = 0.25;
/// Shares of its speed down (at most PLUNGE_MOST m/s) and across kept as it comes down.
pub(crate) const ENTRY_DOWN: f32 = 0.45;
pub(crate) const PLUNGE_MOST: f32 = 3.5;
pub(crate) const ENTRY_ACROSS: f32 = 0.35;
/// Radians.
pub(crate) const TILT_MOST: f32 = 0.7;
/// m/s: its drift away from her, and the wind's drive at full windage.
pub(crate) const AWAY: f32 = 0.1;
pub(crate) const WIND_DRIFT: f32 = 0.12;
/// The slope's pull beam-on to the waves, and the turning's decay a second.
pub(crate) const YAW_PULL: f32 = 60.0;
pub(crate) const YAW_DRAG: f32 = 1.2;
/// m/s for a full splash; SPLASH_LEAST is the least share of full.
pub(crate) const SPLASH_FALL: f32 = 7.0;
pub const SPLASH_LEAST: f32 = 0.2;
/// m/s, about, at which what comes up out of the sea breaks its face.
const RISES: f32 = 1.6;
/// m/s a piece slides out of her at most: over her side as she rolls, not at once off a deck.
const ASIDE_SPEED: f32 = 4.0;
/// The least and the most metres a piece is set aside, out of her, and the ways tried.
const ASIDE_LEAST: f32 = 0.02;
const ASIDE_MOST: f32 = 24.0;
const ASIDE_WAYS: usize = 16;
/// Along her bow's way, up, across.
pub const PLANK: Vec3 = Vec3::new(1.1, 0.07, 0.16);
const CRATE_SIDE: f32 = 0.62;
pub(crate) const CRATE_ABOVE: f32 = 0.14;
pub(crate) const BATTEN: f32 = 0.06;
/// The least and most corner of the kit's chair adrift: its seat awash, its back out of the water.
pub const CHAIR: [Vec3; 2] = [Vec3::new(-0.7, -0.45, -0.28), Vec3::new(0.7, 0.4, 0.28)];
pub(crate) const BELT_RADIUS: f32 = 0.3;
pub(crate) const BELT_THICK: f32 = 0.075;
pub(crate) const BELT_AROUND: usize = 20;
pub(crate) const BELT_TUBE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    /// Half its footprint along (x) and across (z), in metres: where it feels the sea.
    pub half: Vec2,
    /// Radians a second (√(g / draft) for a box, less with water it drags); damping 1 critical.
    pub heave: f32,
    pub heave_damping: f32,
    pub tilt: f32,
    pub tilt_damping: f32,
    /// Seconds to bring it to the water's own speed.
    pub drag: f32,
    /// Share of WIND_DRIFT: what of it stands out to catch the wind.
    pub windage: f32,
    pub long: f32,
    pub splash: f32,
}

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

/// `at` on the face; `strength` 0…1 by its fall; `size` from `Hull::splash`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub at: Vec3,
    pub strength: f32,
    pub size: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Flot {
    pub state: State,
    pub piece: Piece,
    pub at: Vec3,
    pub turn: Quat,
    body: Vec3,
    velocity: Vec3,
    spin: Quat,
    tumble: Vec3,
    yaw: f32,
    yaw_rate: f32,
    tilt: Vec2,
    tilt_rate: Vec2,
    away: Vec2,
    age: f32,
    felt: Option<(f32, Vec2)>,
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
    /// Pitch and roll, in radians.
    pub fn tilt(&self) -> Vec2 {
        self.tilt
    }

    /// m/s.
    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }
}

pub struct Flotsam {
    pieces: [Flot; CAP],
    random: Draws,
    swell: Swell,
    /// World x, z: its distance says which waves are drawn round a piece.
    eye: Option<Vec2>,
    flown: f64,
    flying_steps: i64,
    flying_at_ride: i64,
    ridden: Option<i64>,
    sea_time: f32,
    /// Seconds of the sea's clock its last ride took.
    rode: f32,
    entries: Vec<Entry>,
}

impl Default for Flotsam {
    fn default() -> Self {
        Flotsam::new()
    }
}

impl Flotsam {
    pub fn new() -> Flotsam {
        Flotsam {
            pieces: [Flot::default(); CAP],
            random: Draws::from_state(1912),
            swell: Swell::flat(0.0),
            eye: None,
            flown: 0.0,
            flying_steps: 0,
            flying_at_ride: 0,
            ridden: None,
            sea_time: 0.0,
            rode: 0.0,
            entries: Vec::new(),
        }
    }

    pub fn set_swell(&mut self, swell: Swell) {
        self.swell = swell;
    }

    pub fn swell(&self) -> &Swell {
        &self.swell
    }

    /// Far from the eye a piece rides only the long waves, as the ocean draws only those there.
    pub fn see_from(&mut self, eye: Vec3) {
        self.eye = Some(Vec2::new(eye.x, eye.z));
    }

    pub fn pieces(&self) -> &[Flot; CAP] {
        &self.pieces
    }

    pub fn count(&self) -> usize {
        self.pieces
            .iter()
            .filter(|p| p.state != State::Idle)
            .count()
    }

    pub fn take_entries(&mut self) -> Vec<Entry> {
        std::mem::take(&mut self.entries)
    }

    /// `away` is the way it drifts on (world x, z).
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
            away: away.normalize_or(Vec2::X),
            ..Flot::default()
        };
    }

    /// Up out of the sea at a place of its face, from as deep as brings it up at `RISES`.
    pub fn rise(&mut self, piece: Piece, to: Vec3, away: Vec2) {
        let index = self.free();
        let sea = self.face_at(Vec2::new(to.x, to.z), self.sea_time);
        let yaw = self.next(0.0, std::f32::consts::TAU);
        let turn = turned(yaw, Vec2::ZERO);
        let at = Vec3::new(to.x, sea - RISES / hull(piece).heave, to.z);
        self.pieces[index] = Flot {
            state: State::Afloat,
            piece,
            at,
            turn,
            body: at,
            yaw,
            yaw_rate: self.next(-TURN, TURN),
            away: away.normalize_or(Vec2::X),
            stepped: self.match_step(),
            was: (at, turn),
            now: (at, turn),
            ..Flot::default()
        };
    }

    /// The sea's time the match has reached: its own last ridden, and the match's since.
    fn match_step(&self) -> i64 {
        self.ridden.unwrap_or(0) + (self.flying_steps - self.flying_at_ride).clamp(0, MOST_STEPS)
    }

    /// Pieces afloat slide out from where she has come over them; `holds`: hers, with a margin.
    pub fn keep_out(&mut self, holds: impl Fn(Vec3, f32) -> bool) {
        let most = ASIDE_SPEED * self.rode;
        for flot in &mut self.pieces {
            if flot.state != State::Afloat {
                continue;
            }
            let reach = hull(flot.piece).half.length();
            let by = out_of(flot.at, |at| holds(at, reach)).clamp_length_max(most);
            for at in [
                &mut flot.at,
                &mut flot.body,
                &mut flot.was.0,
                &mut flot.now.0,
            ] {
                *at += by;
            }
        }
    }

    pub fn clear(&mut self) {
        for piece in &mut self.pieces {
            piece.state = State::Idle;
        }
        self.entries.clear();
    }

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

    /// A sea clock gone back starts afresh; one gone on more than MOST_STEPS is jumped.
    pub fn ride(&mut self, sea_time: f32) {
        let steps = sea_time as f64 / STEP as f64;
        let target = (steps + 1e-3).floor() as i64;
        let between = (steps - target as f64).clamp(0.0, 1.0) as f32;
        let ridden = match self.ridden {
            Some(ridden) if ridden <= target => ridden,
            _ => target,
        };
        let from = ridden.max(target - MOST_STEPS);
        self.rode = (target - from) as f32 * STEP;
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

    fn fly(&mut self, index: usize) {
        let mut flot = self.pieces[index];
        flot.age += STEP;
        let at = flot.body + flot.velocity * STEP + Vec3::NEG_Y * (GRAVITY * STEP * STEP * 0.5);
        flot.velocity.y -= GRAVITY * STEP;
        let stepped = self.match_step();
        let sea = self.face_at(Vec2::new(at.x, at.z), stepped as f32 * STEP);
        flot.spin = Quat::from_axis_angle(flot.tumble, TUMBLE * STEP) * flot.spin;
        if at.y > sea || flot.velocity.y > 0.0 {
            flot.body = at;
            flot.at = at;
            flot.turn = flot.spin;
            self.pieces[index] = flot;
            return;
        }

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

    fn float(&self, flot: &mut Flot, time: f32, shares: &[f32; MAX_WAVES]) {
        let hull = hull(flot.piece);
        let (line, slope, flow) = self.feel(flot.body, flot.yaw, &hull, time, shares);
        let (line_rate, slope_rate) = match flot.felt {
            Some((was_line, was_slope)) => ((line - was_line) / STEP, (slope - was_slope) / STEP),
            None => (0.0, Vec2::ZERO),
        };
        flot.felt = Some((line, slope));

        // A spring to its float line, damped against the face's rise; out of water it only falls.
        let spring = -hull.heave * hull.heave * (flot.body.y - line);
        let up = if spring <= -GRAVITY {
            -GRAVITY
        } else {
            spring - 2.0 * hull.heave_damping * hull.heave * (flot.velocity.y - line_rate)
        };
        flot.velocity.y += up * STEP;
        flot.body.y += flot.velocity.y * STEP;

        let aim = Vec2::new(slope.x.atan(), -slope.y.atan());
        let aim_rate = Vec2::new(
            slope_rate.x / (1.0 + slope.x * slope.x),
            -slope_rate.y / (1.0 + slope.y * slope.y),
        );
        let righting = (aim - flot.tilt) * (hull.tilt * hull.tilt)
            - (flot.tilt_rate - aim_rate) * (2.0 * hull.tilt_damping * hull.tilt);
        flot.tilt_rate += righting * STEP;
        flot.tilt += flot.tilt_rate * STEP;

        // A long piece pulled beam-on to the waves, the slope along it to nothing.
        let pull = YAW_PULL * hull.long * slope.x * slope.y - YAW_DRAG * flot.yaw_rate;
        flot.yaw_rate += pull * STEP;
        flot.yaw += flot.yaw_rate * STEP;

        let wind = self.swell.wind * (WIND_DRIFT * hull.windage);
        let water = flow + self.swell.going + wind + flot.away * AWAY;
        let keep = (-STEP / hull.drag).exp();
        let across = water + (Vec2::new(flot.velocity.x, flot.velocity.z) - water) * keep;
        flot.velocity.x = across.x;
        flot.velocity.z = across.y;
        flot.body.x += across.x * STEP;
        flot.body.z += across.y * STEP;
        flot.age += STEP;
        flot.turn = turned(flot.yaw, flot.tilt);
    }

    /// Its four corners' mean height (float line), slopes along and across, mean flow (x, z).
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

    /// As drawn round it from the eye.
    fn face_at(&self, at: Vec2, time: f32) -> f32 {
        let shares = self.shares_at(Vec3::new(at.x, 0.0, at.y));
        self.swell.face(at, time, &shares).height
    }

    fn shares_at(&self, at: Vec3) -> [f32; MAX_WAVES] {
        let distance = self.eye.map(|eye| eye.distance(Vec2::new(at.x, at.z)));
        self.swell.shares(distance)
    }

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

    /// Fixed-seed: presentation only.
    fn next(&mut self, least: f32, most: f32) -> f32 {
        least + (most - least) * self.random.share()
    }
}

/// The shortest way level out of what `holds`, about; none where it does not hold or has no end.
fn out_of(at: Vec3, holds: impl Fn(Vec3) -> bool) -> Vec3 {
    if !holds(at) {
        return Vec3::ZERO;
    }
    let mut within = 0.0;
    let mut reach = ASIDE_LEAST;
    while reach <= ASIDE_MOST {
        let ways = (0..ASIDE_WAYS).map(|way| {
            let turn = way as f32 * std::f32::consts::TAU / ASIDE_WAYS as f32;
            Vec3::new(turn.cos(), 0.0, turn.sin())
        });
        let nearest = ways
            .filter(|&way| !holds(at + way * reach))
            .map(|way| {
                let (mut held, mut free) = (within, reach);
                while free - held > ASIDE_LEAST * 0.25 {
                    let middle = (held + free) * 0.5;
                    if holds(at + way * middle) {
                        held = middle;
                    } else {
                        free = middle;
                    }
                }
                way * free
            })
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        if let Some(out) = nearest {
            return out;
        }
        within = reach;
        reach *= 1.6;
    }
    Vec3::ZERO
}

/// Heading about the up, then pitch about its across, then roll about its length.
fn turned(yaw: f32, tilt: Vec2) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_z(tilt.x) * Quat::from_rotation_x(tilt.y)
}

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

/// As `Piece` numbers them, one paint each; the lifebelt two, white and red.
pub fn meshes() -> [MeshBuilder; 4] {
    [plank_mesh(), crate_mesh(), chair_mesh(), belt_mesh()]
}

pub(crate) fn plank_mesh() -> MeshBuilder {
    let mut built = MeshBuilder::new(1);
    let half = PLANK * 0.5;
    built.cuboid(
        0,
        Vec3::new(-half.x, -0.04, -half.z),
        Vec3::new(half.x, PLANK.y - 0.04, half.z),
    );
    built
}

pub(crate) fn crate_mesh() -> MeshBuilder {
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

/// Adrift on its back, long along x.
pub(crate) fn chair_mesh() -> MeshBuilder {
    let mut built = MeshBuilder::new(1);
    built.cuboid(0, Vec3::new(-0.7, -0.03, -0.28), Vec3::new(0.7, 0.03, 0.28));
    built.cuboid(0, Vec3::new(-0.5, 0.03, -0.3), Vec3::new(-0.44, 0.07, 0.3));
    built.cuboid(0, Vec3::new(0.3, 0.03, -0.3), Vec3::new(0.36, 0.07, 0.3));
    built
}

pub(crate) fn belt_mesh() -> MeshBuilder {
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
