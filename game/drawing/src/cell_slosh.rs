//! Her cells' water swinging as she turns (Unity's `CellSlosh`; the Godot game's CellSlosh,
//! InnerWater): per cell, the first sloshing mode of the water in its box along her (her trim)
//! and across her (her heel), driven by her angles as drawn — φ'' + 2ζω φ' + ω² φ = θ'' + 2ζω θ',
//! φ the surface's tilt from the world's level and θ hers — so a slow turn leaves it level, and
//! a sudden one carries it with her and it swings back past level and settles. Its surface is
//! tilted by it about the water's middle, never more than `MOST` at a box's end, and never so
//! far it lays a dry floor bare or reaches the ceiling. Presentation only (D5): ship space, the
//! sim's axes.
//!
//! **Client glue.** None: `InnerWater::show` runs it.

use crate::maths::GRAVITY_F64 as GRAVITY;
use sim::aabb::Aabb;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;

/// How damped the first mode is; the furthest it lifts or drops at a box's end, in metres; the
/// longest a frame may follow the last before its water starts from level again; the most of a
/// swing's radian one step turns; the least depth its period is reckoned at.
pub const DAMPING: f64 = 0.08;
pub const MOST: f64 = 0.3;
pub const GAP: f64 = 0.5;
pub(crate) const STEP_MOST: f64 = 0.3;
pub(crate) const SHALLOWEST: f64 = 0.05;
/// A hull turning slower than this, in radians a second, leaves water within `REST` radians of
/// level lying level.
pub(crate) const CALM: f64 = 2e-3;
pub const REST: f64 = 5e-4;
/// How far under the ceiling a tilted sheet stays, and over a floor it stood over.
pub const SHOWS: f64 = 0.02;
pub const CLEAR_OF_FLOOR: f64 = 0.005;
/// The most steps one frame's swing is worked out in, and the steepest swing drawn, in radians.
pub(crate) const STEPS_MOST: i32 = 16;
pub(crate) const STEEPEST: f64 = 1.0;
/// How long her way laid level must stay of a unit to slosh along.
pub(crate) const FLAT_LEAST: f64 = 0.3;

pub struct CellSlosh {
    boxes: Vec<Aabb>,
    /// Per cell, its water's swing against her — along her and how fast, across her and how
    /// fast, in radians.
    swings: Vec<f64>,
    seconds: f64,
    step: f64,
    trim: f64,
    heel: f64,
    trim_was: f64,
    heel_was: f64,
    trim_turning: f64,
    heel_turning: f64,
    up: Vec3,
    along: Vec3,
    across: Vec3,
    on: bool,
}

impl CellSlosh {
    pub fn new(cells: &CellMap) -> CellSlosh {
        let count = cells.count().max(0);
        CellSlosh {
            boxes: (0..count).map(|cell| cells.box_of(cell)).collect(),
            swings: vec![0.0; count as usize * 4],
            seconds: f64::NAN,
            step: 0.0,
            trim: 0.0,
            heel: 0.0,
            trim_was: 0.0,
            heel_was: 0.0,
            trim_turning: 0.0,
            heel_turning: 0.0,
            up: Vec3::UP,
            along: Vec3::ZERO,
            across: Vec3::ZERO,
            on: false,
        }
    }

    /// Whether this frame sloshes at all.
    pub fn on(&self) -> bool {
        self.on
    }

    /// Starts a frame of her drawn with the world's up in her space (unit) and her ways — her
    /// bow's and her starboard side's — risen so much along the world's up (the sines of her
    /// trim and heel), at so many seconds into the match; NaN for none, and nothing sloshes. A
    /// frame before the last, or more than `GAP` after it, starts every cell's water from level.
    pub fn begin(&mut self, up: Vec3, bow_rise: f64, starboard_rise: f64, seconds: f64) {
        self.on = !seconds.is_nan();
        if !self.on {
            self.seconds = f64::NAN;
            return;
        }

        let trim = bow_rise.clamp(-1.0, 1.0).asin();
        let heel = starboard_rise.clamp(-1.0, 1.0).asin();
        let step = seconds - self.seconds;
        let going = (0.0..=GAP).contains(&step);
        self.step = if going { step } else { 0.0 };
        if going && step > 0.0 {
            self.trim_turning = (trim - self.trim) / step;
            self.heel_turning = (heel - self.heel) / step;
        } else if !going {
            self.trim_turning = 0.0;
            self.heel_turning = 0.0;
            for swing in self.swings.chunks_mut(4) {
                swing.copy_from_slice(&[-trim, 0.0, -heel, 0.0]);
            }

            self.trim_was = trim;
            self.heel_was = heel;
        }

        if going {
            self.trim_was = self.trim;
            self.heel_was = self.heel;
        }

        self.trim = trim;
        self.heel = heel;
        self.seconds = seconds;
        self.up = up;
        self.along = self.flat(Vec3::new(1.0, 0.0, 0.0));
        self.across = self.flat(Vec3::new(0.0, 0.0, 1.0));
    }

    /// A cell's water's slope this frame, its level standing so high along the world's up over
    /// her origin: how much higher the sheet stands, along the world's up, for each metre of her
    /// from the cell's middle — zero where it lies level. Worked out once a frame a cell.
    pub fn slope(&mut self, cell: usize, level: f64) -> Vec3 {
        if !self.on || cell * 4 >= self.swings.len() {
            return Vec3::ZERO;
        }

        let aabb = self.boxes[cell];
        let floor = Vec3::new(
            aabb.position.x + aabb.size.x * 0.5,
            aabb.position.y,
            aabb.position.z + aabb.size.z * 0.5,
        );
        let depth = (level - self.up.dot(floor)).max(SHALLOWEST);
        let at = 4 * cell;
        if self.step > 0.0 {
            (self.swings[at], self.swings[at + 1]) = swung(
                self.swings[at],
                self.swings[at + 1],
                self.trim_was,
                self.trim,
                self.step,
                omega_of(aabb.size.x, depth),
            );
            (self.swings[at + 2], self.swings[at + 3]) = swung(
                self.swings[at + 2],
                self.swings[at + 3],
                self.heel_was,
                self.heel,
                self.step,
                omega_of(aabb.size.z, depth),
            );
        }

        let along = self.swings[at] + self.trim;
        let across = self.swings[at + 2] + self.heel;
        let calm = self.trim_turning.abs() < CALM && self.heel_turning.abs() < CALM;
        if along.abs() < REST && across.abs() < REST {
            if calm {
                // Asleep: level, unswung.
                self.swings[at..at + 4].copy_from_slice(&[-self.trim, 0.0, -self.heel, 0.0]);
            }

            return Vec3::ZERO;
        }

        let slope = self.along * along.clamp(-STEEPEST, STEEPEST).tan()
            + self.across * across.clamp(-STEEPEST, STEEPEST).tan();
        slope * self.room(aabb, level, slope)
    }

    /// How much of a slope a cell's water at a level may take, 0…1.
    fn room(&self, aabb: Aabb, level: f64, slope: Vec3) -> f64 {
        let mut room: f64 = 1.0;
        let end = aabb.end();
        let middle = Vec3::new(
            aabb.position.x + aabb.size.x * 0.5,
            0.0,
            aabb.position.z + aabb.size.z * 0.5,
        );
        for corner in 0..4 {
            let x = if corner & 1 == 0 {
                aabb.position.x
            } else {
                end.x
            };
            let z = if corner & 2 == 0 {
                aabb.position.z
            } else {
                end.z
            };
            let lift = slope.dot(Vec3::new(x - middle.x, 0.0, z - middle.z));
            if lift == 0.0 {
                continue;
            }

            let most = if lift > 0.0 {
                MOST.min(self.up.dot(Vec3::new(x, end.y, z)) - SHOWS - level)
            } else {
                MOST.min(
                    level
                        - self.up.dot(Vec3::new(x, aabb.position.y + CellMap::DRY, z))
                        - CLEAR_OF_FLOOR,
                )
            };
            room = room.min(most.max(0.0) / lift.abs());
        }

        room
    }

    /// A way of hers laid level with the world, a unit long; none where she stands too near on
    /// end, or on her side.
    fn flat(&self, direction: Vec3) -> Vec3 {
        let flat = direction - self.up * direction.dot(self.up);
        let length = flat.length();
        if length >= FLAT_LEAST {
            flat * (1.0 / length)
        } else {
            Vec3::ZERO
        }
    }
}

/// The first sloshing mode's angular frequency, in radians a second, of water so deep in a box
/// so long: ω² = (π g / L) · tanh(π h / L).
pub fn omega_of(length: f64, depth: f64) -> f64 {
    if length <= 0.0 || depth <= 0.0 {
        return 0.0;
    }

    let wave = std::f64::consts::PI / length;
    (GRAVITY * wave * (wave * depth).tanh()).sqrt()
}

/// A swing — its angle against her and how fast it turns — so many seconds on, her angle going
/// from one to another meanwhile, at an angular frequency: semi-implicitly, in steps of at most
/// `STEP_MOST` of a swing's radian.
pub fn swung(
    mut against: f64,
    mut turning: f64,
    was: f64,
    angle: f64,
    step: f64,
    omega: f64,
) -> (f64, f64) {
    if step <= 0.0 || omega <= 0.0 {
        return (against, turning);
    }

    let steps = ((step * omega / STEP_MOST).ceil() as i32).clamp(1, STEPS_MOST);
    let each = step / steps as f64;
    let damping = 2.0 * DAMPING * omega;
    let spring = omega * omega;
    for at in 0..steps {
        let hull = was + (angle - was) * (at + 1) as f64 / steps as f64;
        turning += each * (-spring * (against + hull) - damping * turning);
        against += each * turning;
    }

    (against, turning)
}
