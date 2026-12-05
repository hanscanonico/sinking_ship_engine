//! How a sinking is paced in match time (Q20, decided 2026-10-18): the physics untouched, its
//! seconds played faster or slower by how far she has flooded — her share of the most water she
//! ever holds, which while she floats is the spare buoyancy she has lost. The opening, the
//! middle and the end each take their share of the match's length; the plunge, the last of it,
//! at least PlungeLeast; and the clock never runs slower than Slowest or faster than Fastest
//! times the physics, where realism wins over the length. A scenario's clock (Fast sinking)
//! plays the whole of it that many times quicker. The numbers live in rules/sink_pacing.json; a
//! scenario may carry its own.
//!
//! Ported from the C# `Sinking/SinkPacing.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::sinking_loaders::SinkingLoaders;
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
        todo!()
    }

    /// The share of the length the end, the plunge with it, takes: what the opening and the middle leave.
    pub fn end_share(&self) -> f64 {
        todo!()
    }

    /// Every reason this pacing cannot pace a sinking; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }
}
