use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::sim_math::SimMath;
use crate::sinking::paced_clock::PacedClock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Phase {
    #[default]
    Opening = 0,
    Middle = 1,
    End = 2,
    Plunge = 3,
}

impl Phase {
    pub const COUNT: i32 = 4;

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

/// The physics untouched, its seconds played faster or slower by how far she has flooded.
#[derive(Clone, Debug)]
pub struct SinkPacing {
    /// Match seconds from the hit to her going, the clock at 1.
    pub length: f64,
    /// Flooding shares.
    pub opening_until: f64,
    pub middle_until: f64,
    pub plunge_from: f64,
    /// Shares of the length; the end takes the rest.
    pub opening_share: f64,
    pub middle_share: f64,
    /// Match seconds.
    pub plunge_least: f64,
    /// Physics seconds per match second.
    pub slowest: f64,
    pub fastest: f64,
    /// Bounds on the share of `length` a sinking plays in, by its root against her typical one.
    pub length_least: f64,
    pub length_most: f64,
}

impl Default for SinkPacing {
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
            length_least: 1.0,
            length_most: 1.0,
        }
    }
}

impl SinkPacing {
    pub const PATH: &str = "rules/sink_pacing.json";

    /// The shared pacing; a scenario may carry its own.
    pub fn load_default(data_root: &str) -> Result<SinkPacing, DataError> {
        let value = DataFiles::new(data_root).file(Self::PATH)?;
        SinkingLoaders::read_sink_pacing(&value, Self::PATH)
    }

    /// `sunk`: when she first holds each SunkSteps-th of her water, -1 for never.
    pub fn clock_of(&self, sunk: &[f64]) -> PacedClock {
        self.clock_with(sunk, 0.0)
    }

    /// `typical`: physics seconds her sinkings take, played in `length`; 0 plays each in it.
    pub fn clock_with(&self, sunk: &[f64], typical: f64) -> PacedClock {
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
        let length = self.length_of(sunk, typical);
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
            let mut wanted = length * shares[phase as usize] / among as f64;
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

    /// Match seconds from the hit to her going.
    pub fn length_of(&self, sunk: &[f64], typical: f64) -> f64 {
        let gone = sunk.iter().copied().take_while(|&at| at >= 0.0).last();
        match gone {
            Some(gone) if typical > 0.0 && gone > 0.0 => {
                let share = SimMath::sqrt(gone / typical);
                self.length * SimMath::clamp(share, self.length_least, self.length_most)
            }
            _ => self.length,
        }
    }

    /// The plunge's included.
    pub fn end_share(&self) -> f64 {
        1.0 - self.opening_share - self.middle_share
    }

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

        if self.length_least <= 0.0 || self.length_most < self.length_least {
            found.push("pacing: the length's bounds must run from over 0 up".to_string());
        }

        if self.plunge_least < 0.0 {
            found.push("pacing: the plunge's least must not be negative".to_string());
        }

        found
    }
}
