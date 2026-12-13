//! Her cells' water sloshing, first mode: φ'' + 2ζω φ' + ω² φ = θ'' + 2ζω θ' (φ its tilt, θ hers).

use crate::maths::GRAVITY_F64 as GRAVITY;
use sim::aabb::Aabb;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;

/// ζ, the first mode's damping ratio.
pub const DAMPING: f64 = 0.08;
/// The furthest the sheet lifts or drops at a box's end, in metres.
pub const MOST: f64 = 0.3;
/// Seconds a frame may follow the last before its water starts from level again.
pub const GAP: f64 = 0.5;
/// The most of a swing's radian one step turns.
pub(crate) const STEP_MOST: f64 = 0.3;
/// The least depth a period is reckoned at, in metres.
pub(crate) const SHALLOWEST: f64 = 0.05;
/// Radians a second: a hull turning slower leaves water within `REST` of level lying level.
pub(crate) const CALM: f64 = 2e-3;
pub const REST: f64 = 5e-4;
/// How far under the ceiling a tilted sheet stays, in metres.
pub const SHOWS: f64 = 0.02;
pub const CLEAR_OF_FLOOR: f64 = 0.005;
pub(crate) const STEPS_MOST: i32 = 16;
/// The steepest swing drawn, in radians.
pub(crate) const STEEPEST: f64 = 1.0;
/// How long her way laid level must stay of a unit to slosh along.
pub(crate) const FLAT_LEAST: f64 = 0.3;

pub struct CellSlosh {
    boxes: Vec<Aabb>,
    /// Per cell: along her and how fast, across her and how fast, in radians against her.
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

    pub fn on(&self) -> bool {
        self.on
    }

    /// The rises are sines of trim and heel; NaN seconds: nothing sloshes.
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

    /// Metres the sheet rises along the world's up per metre of her from the cell's middle.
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
                self.swings[at..at + 4].copy_from_slice(&[-self.trim, 0.0, -self.heel, 0.0]);
            }

            return Vec3::ZERO;
        }

        let slope = self.along * along.clamp(-STEEPEST, STEEPEST).tan()
            + self.across * across.clamp(-STEEPEST, STEEPEST).tan();
        slope * self.room(aabb, level, slope)
    }

    /// How much of a slope a cell's water at a level may take, 0..1.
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

    /// A way of hers laid level, a unit long; zero where she stands near on end or on her side.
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

/// The first mode's angular frequency, radians a second: ω² = (π g / L) · tanh(π h / L).
pub fn omega_of(length: f64, depth: f64) -> f64 {
    if length <= 0.0 || depth <= 0.0 {
        return 0.0;
    }

    let wave = std::f64::consts::PI / length;
    (GRAVITY * wave * (wave * depth).tanh()).sqrt()
}

/// A swing `step` seconds on, her angle going `was` to `angle`: semi-implicit Euler.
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
