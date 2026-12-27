//! The sinking physics' state at one moment, ship-local metres; never changed once given.

use crate::vec3::Vec3;

#[derive(Clone, Debug, PartialEq)]
pub struct FloodState {
    pub seconds: f64,
    pub steps: i32,
    /// Per cell, m³.
    pub water: Vec<f64>,
    /// For a full cell, the head the step pushed with.
    pub heads: Vec<f64>,
    /// m³ at the atmosphere's pressure, or SinkAir.FREE where its air is free.
    pub air: Vec<f64>,
    /// Along the world's up from her origin (Hydrostatics.Sea).
    pub sea: f64,
    /// Ship space to the world, row by row.
    pub rotation: Vec<f64>,
    /// m/s; pitch (bow up) and roll (starboard down) in radians a second.
    pub heave_rate: f64,
    pub pitch_rate: f64,
    pub roll_rate: f64,
    /// Per radian, as sea volume times metres times g: at or under 0 she has lost her stability.
    pub roll_stiffness: f64,
    /// Seconds.
    pub next_step: f64,
    /// Her hull's highest point over the sea, negative under it.
    pub above: f64,
    /// Given less taken back: her water always adds up to it.
    pub sea_given: f64,
    /// Per opening, what passed in the last step: positive from its first side to its second.
    pub moved: Vec<f64>,
    /// Per opening: 0 shut, its leak's share of its area leaking, 1 given way for good.
    pub opened: Vec<f64>,
    pub fallen: Vec<u8>,
    /// ShipPower.Power.
    pub power: i32,
    pub drowned: bool,
    /// Seconds of emergency power left, under 0 once spent.
    pub battery: f64,
    pub shorted: Vec<u8>,
    pub lit: Vec<u8>,
    /// Share of her strength at her worst station: positive hogging, negative sagging.
    pub bending: f64,
    pub bending_x: f64,
}

impl FloodState {
    /// How high a point of hers stands as she lies, over the origin its sea is measured from.
    pub fn height_of(&self, point: Vec3) -> f64 {
        (self.rotation[3] * point.x) + (self.rotation[4] * point.y) + (self.rotation[5] * point.z)
    }

    /// m³.
    pub fn total(&self) -> f64 {
        let mut sum = 0.0;
        for volume in &self.water {
            sum += volume;
        }

        sum
    }

    pub fn copy(&self) -> FloodState {
        self.clone()
    }
}

impl Default for FloodState {
    fn default() -> Self {
        FloodState {
            seconds: 0.0,
            steps: 0,
            water: Vec::new(),
            heads: Vec::new(),
            air: Vec::new(),
            sea: 0.0,
            rotation: crate::sinking::attitude::Attitude::level(),
            heave_rate: 0.0,
            pitch_rate: 0.0,
            roll_rate: 0.0,
            roll_stiffness: 0.0,
            next_step: 0.0,
            above: f64::INFINITY,
            sea_given: 0.0,
            moved: Vec::new(),
            opened: Vec::new(),
            fallen: Vec::new(),
            power: 0,
            drowned: false,
            battery: 0.0,
            shorted: Vec::new(),
            lit: Vec::new(),
            bending: 0.0,
            bending_x: 0.0,
        }
    }
}
