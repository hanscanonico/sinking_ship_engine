use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::sea_physics::SeaPhysics;

/// Offsets in Press(): push (heave, pitch, roll), then stiffness and damping, 3×3 row by row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Pressed {
    #[default]
    Push = 0,
    Stiffness = 3,
    Damping = 12,
    Size = 21,
}

impl Pressed {
    pub const COUNT: i32 = 4;

    pub fn from_i32(value: i32) -> Option<Pressed> {
        match value {
            0 => Some(Pressed::Push),
            3 => Some(Pressed::Stiffness),
            12 => Some(Pressed::Damping),
            21 => Some(Pressed::Size),
            _ => None,
        }
    }
}

/// A plane pushing her lowest points back like stiff, critically damped springs, with friction.
#[derive(Clone, Debug)]
pub struct Seabed {
    /// Metres under the still sea.
    depth: f64,
    spring: f64,
    friction: f64,
    /// x, y, z each, from her centre of mass.
    points: Vec<f64>,
    reach: f64,
}

impl Seabed {
    /// m/s across the bottom under which friction eases off in proportion (est.).
    pub const EASED: f64 = 0.01;

    /// Share of critical damping on the contacts' springs (est.).
    pub const DAMPING: f64 = 1.0;

    /// `own`: her weight in m³ of sea.
    pub fn new(depth: f64, own: f64, sea: &SeaPhysics, points: &[f64], centre: &[f64]) -> Self {
        let mut made = Seabed {
            depth,
            spring: own / (f64::from(sea.seabed_contacts) * sea.seabed_sink),
            friction: sea.seabed_friction,
            points: vec![0.0; points.len() / 3 * 3],
            reach: 0.0,
        };
        for index in 0..points.len() / 3 {
            let x = points[index * 3] - centre[0];
            let y = points[(index * 3) + 1] - centre[1];
            let z = points[(index * 3) + 2] - centre[2];
            made.points[index * 3] = x;
            made.points[(index * 3) + 1] = y;
            made.points[(index * 3) + 2] = z;
            made.reach = SimMath::max(made.reach, SimMath::sqrt((x * x) + (y * y) + (z * z)));
        }

        made
    }

    /// `rise`: her centre of mass over the still sea.
    pub fn touches(&self, rotation: &[f64], rise: f64) -> bool {
        if rise - self.reach > -self.depth {
            return false;
        }

        for index in 0..self.points.len() / 3 {
            if self.sunk(rotation, rise, index) > 0.0 {
                return true;
            }
        }

        false
    }

    /// Times g; stiffness negated, as ShipMotion's.
    pub fn press(&self, rotation: &[f64], rise: f64, rates: &[f64], g: f64) -> Vec<f64> {
        const PUSH: usize = Pressed::Push as usize;
        const STIFFNESS: usize = Pressed::Stiffness as usize;
        const DAMPED: usize = Pressed::Damping as usize;
        let mut made = vec![0.0; Pressed::Size as usize];
        if rise - self.reach > -self.depth {
            return made;
        }

        let a_x = rotation[0];
        let a_y = rotation[3];
        let a_z = rotation[6];
        let mut lifts = [0.0; 3];
        let mut forward = [0.0; 3];
        let mut across = [0.0; 3];
        for index in 0..self.points.len() / 3 {
            let sunk = self.sunk(rotation, rise, index);
            if sunk <= 0.0 {
                continue;
            }

            let x = self.points[index * 3];
            let y = self.points[(index * 3) + 1];
            let z = self.points[(index * 3) + 2];

            // Where it stands from her centre along the world's axes: ahead, up, abeam.
            let q_x = Attitude::ahead(rotation, x, y, z);
            let q_y = (rotation[3] * x) + (rotation[4] * y) + (rotation[5] * z);
            let q_z = Attitude::abeam(rotation, x, y, z);
            let push = self.spring * sunk;

            // How the point rises as she heaves, pitches bow up and rolls starboard down.
            lifts[0] = 1.0;
            lifts[1] = q_x;
            lifts[2] = (a_z * q_x) - (a_x * q_z);
            for row in 0..3 {
                made[PUSH + row] += push * lifts[row];
                for column in 0..3 {
                    made[STIFFNESS + (row * 3) + column] +=
                        g * self.spring * lifts[row] * lifts[column];
                }
            }

            // Sliding forward and athwartships as she pitches and rolls; friction as damping.
            forward[0] = 0.0;
            forward[1] = -q_y;
            forward[2] = (a_y * q_z) - (a_z * q_y);
            across[0] = 0.0;
            across[1] = 0.0;
            across[2] = (a_x * q_y) - (a_y * q_x);
            let v_x = (forward[1] * rates[1]) + (forward[2] * rates[2]);
            let v_z = across[2] * rates[2];
            let speed = SimMath::sqrt((v_x * v_x) + (v_z * v_z));
            let drag = g * self.friction * push / SimMath::max(speed, Self::EASED);
            for row in 0..3 {
                for column in 0..3 {
                    made[DAMPED + (row * 3) + column] +=
                        drag * ((forward[row] * forward[column]) + (across[row] * across[column]));
                }
            }
        }

        made
    }

    /// Under 0: clear of the bottom.
    fn sunk(&self, rotation: &[f64], rise: f64, index: usize) -> f64 {
        let height = rise
            + (rotation[3] * self.points[index * 3])
            + (rotation[4] * self.points[(index * 3) + 1])
            + (rotation[5] * self.points[(index * 3) + 2]);
        -self.depth - height
    }
}
