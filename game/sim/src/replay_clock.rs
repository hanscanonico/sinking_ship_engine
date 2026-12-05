//! The pace a replay is watched at (R4, #212): an accumulator of match time, as the scene's
//! driver keeps for a live match, run at a speed off the replay data's ladder
//! (ReplayRules.Speeds), paused, or stepped a tick at a time while paused. Engine-free: the
//! driver feeds it each frame's seconds and steps the timeline as many ticks as it answers, and
//! reads Alpha() to draw between two ticks.
//!
//! Ported from the C# `ReplayClock.cs`.

use crate::sim_math::SimMath;
use crate::ticks::Ticks;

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
        let speeds = if speeds.is_empty() {
            vec![1.0]
        } else {
            speeds.to_vec()
        };
        let at = match speeds.iter().position(|speed| *speed == 1.0) {
            Some(at) => at as i32,
            None => (speeds.len() / 2) as i32,
        };
        ReplayClock {
            paused: false,
            speeds,
            at,
            accumulator: 0.0,
        }
    }

    pub fn speed(&self) -> f64 {
        self.speeds[self.at as usize]
    }

    pub fn speed_up(&mut self) {
        self.at = SimMath::min_i32(self.at + 1, self.speeds.len() as i32 - 1);
    }

    pub fn speed_down(&mut self) {
        self.at = SimMath::max_i32(self.at - 1, 0);
    }

    /// How many ticks to step this frame, delta seconds on at the speed: none while paused or once atEnd, when what was accumulated is dropped too.
    pub fn advance(&mut self, delta: f64, at_end: bool) -> i32 {
        if self.paused || at_end {
            self.accumulator = 0.0;
            return 0;
        }

        self.accumulator += delta * self.speed();
        let mut steps = 0;
        while self.accumulator >= Ticks::SECONDS_PER_TICK && steps < Self::MAX_STEPS_PER_FRAME {
            self.accumulator -= Ticks::SECONDS_PER_TICK;
            steps += 1;
        }

        if steps == Self::MAX_STEPS_PER_FRAME {
            self.accumulator = SimMath::min(self.accumulator, Ticks::SECONDS_PER_TICK);
        }

        steps
    }

    /// How far the display is into the next tick, 0…1.
    pub fn alpha(&self) -> f64 {
        SimMath::clamp(self.accumulator / Ticks::SECONDS_PER_TICK, 0.0, 1.0)
    }

    /// Drops what is accumulated — after a seek, so play goes on from the tick sought.
    pub fn reset(&mut self) {
        self.accumulator = 0.0;
    }
}
