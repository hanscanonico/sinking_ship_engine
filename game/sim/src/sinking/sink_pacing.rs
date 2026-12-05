//! How a sinking is paced in match time (Q20, decided 2026-10-18): the physics untouched, its
//! seconds played faster or slower by how far she has flooded — her share of the most water she
//! ever holds, which while she floats is the spare buoyancy she has lost. The opening, the
//! middle and the end each take their share of the match's length; the plunge, the last of it,
//! at least PlungeLeast; and the clock never runs slower than Slowest or faster than Fastest
//! times the physics, where realism wins over the length. A scenario's clock (Fast sinking)
//! plays the whole of it that many times quicker. The numbers live in rules/sink_pacing.json; a
//! scenario may carry its own.
//!
//! Ported from the C# `Sinking/SinkPacing.cs`.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::sim_math::SimMath;
use crate::sinking::paced_clock::PacedClock;

/// Where a share of her flooding stands: the opening, the middle, the end before the plunge, and the plunge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Phase {
    #[default]
    Opening = 0,
    Middle = 1,
    End = 2,
    Plunge = 3,
}

impl Phase {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Phase> {
        match value {
            0 => Some(Phase::Opening),
            1 => Some(Phase::Middle),
            2 => Some(Phase::End),
            3 => Some(Phase::Plunge),
            _ => None,
        }
    }
}

/// How a sinking is paced in match time (Q20, decided 2026-10-18): the physics untouched, its seconds played faster or slower by how far she has flooded — her share of the most water she ever holds, which while she floats is the spare buoyancy she has lost. The opening, the middle and the end each take their share of the match's length; the plunge, the last of it, at least PlungeLeast; and the clock never runs slower than Slowest or faster than Fastest times the physics, where realism wins over the length. A scenario's clock (Fast sinking) plays the whole of it that many times quicker. The numbers live in rules/sink_pacing.json; a scenario may carry its own.
#[derive(Clone, Debug)]
pub struct SinkPacing {
    /// Match seconds from the hit to her going, the clock at 1.
    pub length: f64,
    /// Where her flooding share leaves the opening, the middle, and starts the plunge.
    pub opening_until: f64,
    pub middle_until: f64,
    pub plunge_from: f64,
    /// The shares of the length the opening and the middle take; the end takes the rest.
    pub opening_share: f64,
    pub middle_share: f64,
    /// The plunge's least match seconds.
    pub plunge_least: f64,
    /// Physics seconds per match second, at least and at most.
    pub slowest: f64,
    pub fastest: f64,
}

impl Default for SinkPacing {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        SinkPacing {
            length: 0.0,
            opening_until: 0.0,
            middle_until: 0.0,
            plunge_from: 0.0,
            opening_share: 0.0,
            middle_share: 0.0,
            plunge_least: 0.0,
            slowest: 0.0,
            fastest: 0.0,
        }
    }
}

impl SinkPacing {
    pub const PATH: &str = "rules/sink_pacing.json";

    /// The shared pacing in the Data folder at a path.
    pub fn load_default(data_root: &str) -> Result<SinkPacing, DataError> {
        let value = DataFiles::new(data_root).file(Self::PATH)?;
        SinkingLoaders::read_sink_pacing(&value, Self::PATH)
    }

    /// The paced clock of a sinking whose sunk is the physics second she first holds each SinkTimeline.SunkSteps-th of her water (SinkTimeline.Sunk), -1 for never: each step its phase's share of the length, split evenly among the phase's steps — the plunge's at least PlungeLeast among them — at the pace that takes, held within Slowest…Fastest. Past the last step she reached, the clock keeps that step's pace; with no flooding recorded, it is the physics itself.
    pub fn clock_of(&self, sunk: &[f64]) -> PacedClock {
        let mut clock = PacedClock::even();
        let steps = sunk.len() as i32;
        let mut counts = [0i32; 4];
        for step in 0..steps {
            counts[self.phase_of((step as f64 + 0.5) / steps as f64) as usize] += 1;
        }

        let shares = [
            self.opening_share,
            self.middle_share,
            self.end_share(),
            self.end_share(),
        ];
        let end_steps = counts[Phase::End as usize] + counts[Phase::Plunge as usize];
        let mut before = 0.0;
        for step in 0..steps {
            if sunk[step as usize] < 0.0 {
                break;
            }

            let phase = self.phase_of((step as f64 + 0.5) / steps as f64);
            let among = if phase >= Phase::End {
                end_steps
            } else {
                counts[phase as usize]
            };
            let mut wanted = self.length * shares[phase as usize] / among as f64;
            if phase == Phase::Plunge {
                wanted = SimMath::max(
                    wanted,
                    self.plunge_least / counts[Phase::Plunge as usize] as f64,
                );
            }

            let physics = sunk[step as usize] - before;
            clock.add(
                physics,
                SimMath::clamp(physics / wanted, self.slowest, self.fastest),
            );
            before = sunk[step as usize];
        }

        clock
    }

    /// The share of the length the end, the plunge with it, takes: what the opening and the middle leave.
    pub fn end_share(&self) -> f64 {
        1.0 - self.opening_share - self.middle_share
    }

    /// The phase a flooding share stands in.
    fn phase_of(&self, share: f64) -> Phase {
        if share < self.opening_until {
            return Phase::Opening;
        }

        if share < self.middle_until {
            return Phase::Middle;
        }

        if share < self.plunge_from {
            Phase::End
        } else {
            Phase::Plunge
        }
    }

    /// Every reason this pacing cannot pace a sinking; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.length <= 0.0 {
            found.push("pacing: the length must be over 0".to_string());
        }

        if !(0.0 < self.opening_until
            && self.opening_until < self.middle_until
            && self.middle_until < self.plunge_from
            && self.plunge_from < 1.0)
        {
            found.push("pacing: the phases' marks must rise within 0…1".to_string());
        }

        if self.opening_share <= 0.0
            || self.middle_share <= 0.0
            || self.opening_share + self.middle_share >= 1.0
        {
            found.push("pacing: the shares must be over 0 and leave the end some".to_string());
        }

        if self.slowest <= 0.0 || self.fastest < self.slowest {
            found.push("pacing: the limits must run from over 0 up".to_string());
        }

        if self.plunge_least < 0.0 {
            found.push("pacing: the plunge's least must not be negative".to_string());
        }

        found
    }
}
