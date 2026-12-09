//! The bottom under her: a plane the scenario's depth under the still sea, pushing her lowest
//! hull points back like stiff, critically damped springs and dragging on them by friction.
//! ShipMotion adds it in its implicit step; its units. Only +, −, ×, ÷ and √ on f64 run here.

#![allow(clippy::needless_range_loop)]

use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::sea_physics::SeaPhysics;

/// What Press() gives, by place: the push — heave, pitch, roll — then her stiffness and the friction's damping, each three by three, row by row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Pressed {
    #[default]
    Push = 0,
    Stiffness = 3,
    Damping = 12,
    Size = 21,
}

impl Pressed {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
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

/// The bottom under her: a plane the scenario's depth under the still sea, pushing her lowest
/// hull points back like stiff, critically damped springs and dragging on them by friction.
#[derive(Clone, Debug)]
pub struct Seabed {
    /// How far under the still sea the bottom lies, in metres; each contact's push for a metre sunk into it, and the share of it friction can take.
    depth: f64,
    spring: f64,
    friction: f64,
    /// Her contact points from her centre of mass, x, y, z each, and how far the farthest of them stands from it.
    points: Vec<f64>,
    reach: f64,
}

impl Seabed {
    /// Below this a contact point's speed across the bottom, in m/s, its friction eases off in proportion (est.: a centimetre a second).
    pub const EASED: f64 = 0.01;

    /// The share of critical damping on the contacts' springs (est.).
    pub const DAMPING: f64 = 1.0;

    /// The bottom a depth under the still sea, under the sea's constants, for a hull of own m³ of sea's weight whose contact points (x, y, z each, ship space) stand about her centre of mass.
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

    /// Whether any of her points reaches into the bottom under a rotation, her centre of mass rise over the still sea.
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

    /// The bottom's part of the step (Pressed's places) under a rotation, rise and rates, times
    /// g: its push, its stiffness (negated, as ShipMotion's) and its friction's damping.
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

            // How it slides across the bottom, forward and athwartships, as she pitches and
            // rolls; the friction against it is a damping, eased below Eased.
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

    /// How far point index has sunk into the bottom under a rotation, her centre of mass rise over the still sea: under 0, clear of it.
    fn sunk(&self, rotation: &[f64], rise: f64, index: usize) -> f64 {
        let height = rise
            + (rotation[3] * self.points[index * 3])
            + (rotation[4] * self.points[(index * 3) + 1])
            + (rotation[5] * self.points[(index * 3) + 2]);
        -self.depth - height
    }
}
