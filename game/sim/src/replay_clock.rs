//! The pace a replay is watched at (R4, #212): an accumulator of match time, as the scene's
//! driver keeps for a live match, run at a speed off the replay data's ladder
//! (ReplayRules.Speeds), paused, or stepped a tick at a time while paused. Engine-free: the
//! driver feeds it each frame's seconds and steps the timeline as many ticks as it answers, and
//! reads Alpha() to draw between two ticks.
//!
//! Ported from the C# `ReplayClock.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

/// The pace a replay is watched at (R4, #212): an accumulator of match time, as the scene's driver keeps for a live match, run at a speed off the replay data's ladder (ReplayRules.Speeds), paused, or stepped a tick at a time while paused. Engine-free: the driver feeds it each frame's seconds and steps the timeline as many ticks as it answers, and reads Alpha() to draw between two ticks.
#[derive(Clone, Debug)]
pub struct ReplayClock {
    pub paused: bool,
    speeds: Vec<f64>,
    at: i32,
    accumulator: f64,
}

impl ReplayClock {
    /// The most ticks one frame may step: the top of the ladder at 30 frames a second holds, while a stall never fast-forwards past it.
    pub const MAX_STEPS_PER_FRAME: i32 = 8;

    /// A clock over speeds, slowest first; it starts at 1×, or the middle of the ladder when 1× is not on it.
    pub fn new(speeds: &[f64]) -> Self {
        todo!()
    }

    pub fn speed(&self) -> f64 {
        todo!()
    }

    pub fn speed_up(&mut self) {
        todo!()
    }

    pub fn speed_down(&mut self) {
        todo!()
    }

    /// How many ticks to step this frame, delta seconds on at the speed: none while paused or once atEnd, when what was accumulated is dropped too.
    pub fn advance(&mut self, delta: f64, at_end: bool) -> i32 {
        todo!()
    }

    /// How far the display is into the next tick, 0…1.
    pub fn alpha(&self) -> f64 {
        todo!()
    }

    /// Drops what is accumulated — after a seek, so play goes on from the tick sought.
    pub fn reset(&mut self) {
        todo!()
    }
}
