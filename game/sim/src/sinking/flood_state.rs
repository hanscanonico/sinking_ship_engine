//! The sinking physics' state at one moment (§5b.1): what SinkStepper takes in and gives back —
//! never changed once given. Match data like the timeline it is baked into, never in a snapshot
//! (D5). Ship-local metres.
//!
//! Ported from the C# `Sinking/FloodState.cs`.

/// The sinking physics' state at one moment (§5b.1): what SinkStepper takes in and gives back — never changed once given. Match data like the timeline it is baked into, never in a snapshot (D5). Ship-local metres.
#[derive(Clone, Debug, PartialEq)]
pub struct FloodState {
    /// Physics seconds since the hit, and the steps taken to get here.
    pub seconds: f64,
    pub steps: i32,
    /// Per cell, in her cells' order, the water in it, in m³, and how high it stands (SinkStepper.head) — for a full cell the step held, the head it pushed with.
    pub water: Vec<f64>,
    pub heads: Vec<f64>,
    /// Per cell, the air trapped in it as the m³ it would fill at the atmosphere's pressure, or SinkAir.FREE where its air is free (SinkAir).
    pub air: Vec<f64>,
    /// The height of the sea up her: how far along the world's up from her origin it stands (Hydrostatics.Sea).
    pub sea: f64,
    /// Her attitude (Attitude): the rotation from ship space to the world, row by row.
    pub rotation: Vec<f64>,
    /// How fast her centre of mass rises, in m/s, and she pitches — bow up — and rolls — starboard down — in radians a second (ShipMotion).
    pub heave_rate: f64,
    pub pitch_rate: f64,
    pub roll_rate: f64,
    /// How hard a roll is pushed back, per radian, as a volume of sea times metres times g: at or under 0 she has lost her stability.
    pub roll_stiffness: f64,
    /// The step the physics tries next, in seconds, and how far the highest point of her hull stands over the sea, under it when negative (SinkStepper.advance).
    pub next_step: f64,
    pub above: f64,
    /// The sea as an account (§5b.1): the water it has given her, less what it took back. Her water always adds up to it — water is never made or lost.
    pub sea_given: f64,
    /// Per opening the stepper moves water through, in its order, what passed in the step that led here: positive from its first side to its second.
    pub moved: Vec<f64>,
    /// What has given way (SinkFailures, SH31): per opening, in the stepper's order, how far a failure has opened it — 0 for none, its leak's share of its area once it leaks, 1 once it has given way, for good; and per funnel, 1 once it has fallen.
    pub opened: Vec<f64>,
    pub fallen: Vec<u8>,
    /// Her lights (ShipPower): whether her generator runs, her emergency power does or neither (ShipPower.Power); whether the sea has drowned the generator, for good; the seconds her emergency power has left, under 0 once spent; per cell, 1 once its water has reached its lamps, for good; and per cell what lights it now (ShipPower.Power).
    pub power: i32,
    pub drowned: bool,
    pub battery: f64,
    pub shorted: Vec<u8>,
    pub lit: Vec<u8>,
    /// Her bending at the station worst off against its strength (HullGirder): the share of that strength, positive hogging, negative sagging, and where along her.
    pub bending: f64,
    pub bending_x: f64,
}

impl FloodState {
    /// The total of her cells' water, in m³.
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
    /// The C# field initializers: no water, level, nothing above.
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
