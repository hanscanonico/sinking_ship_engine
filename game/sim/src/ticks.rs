//! The sim's only clock (D2, `Ticks.cs`): a duration is a count of ticks at a fixed 30 Hz.
//! Data is authored in seconds and converted here, once per match. Rate is code, not
//! tuning: changing it moves every timing, the wire format and the goldens.

use crate::sim_math::SimMath;

/// The tick clock (C# `Ticks`).
pub struct Ticks;

impl Ticks {
    pub const RATE: i32 = 30;

    pub const SECONDS_PER_TICK: f64 = 1.0 / Self::RATE as f64;

    /// Rounds half away from zero, so 0.25 s is 8 ticks and -0.25 s is -8.
    pub fn from_seconds(seconds: f64) -> i32 {
        SimMath::round_half_away(seconds * Self::RATE as f64) as i32
    }

    pub fn to_seconds(ticks: i32) -> f64 {
        ticks as f64 / Self::RATE as f64
    }
}

#[cfg(test)]
mod tests {
    use super::Ticks;

    #[test]
    fn seconds_convert_once_rounding_half_away() {
        assert_eq!(Ticks::from_seconds(0.25), 8, "7.5 ticks rounds up");
        assert_eq!(Ticks::from_seconds(-0.25), -8, "-7.5 ticks rounds down");
        assert_eq!(Ticks::from_seconds(0.75), 23);
        assert_eq!(Ticks::from_seconds(0.0), 0);
        assert_eq!(Ticks::from_seconds(0.10), 3, "a shove's windup");
        assert_eq!(Ticks::from_seconds(0.27), 8, "a shove's recovery");
        assert_eq!(Ticks::from_seconds(0.40), 12, "a stagger");
    }

    #[test]
    fn from_seconds_rounds_half_away_from_zero() {
        for (seconds, ticks) in [(1.0, 30), (0.25, 8), (-0.25, -8), (0.0, 0), (0.016, 0)] {
            assert_eq!(Ticks::from_seconds(seconds), ticks);
        }
    }

    #[test]
    fn to_seconds_is_the_inverse_on_whole_ticks() {
        for ticks in -90..=90 {
            assert_eq!(Ticks::from_seconds(Ticks::to_seconds(ticks)), ticks);
        }
    }

    #[test]
    fn a_tick_is_a_thirtieth_of_a_second() {
        assert_eq!(Ticks::RATE, 30);
        assert_eq!(Ticks::SECONDS_PER_TICK * Ticks::RATE as f64, 1.0);
    }
}
