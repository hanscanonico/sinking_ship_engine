//! A value drawn after a target as fast as it can come without going past it (a critically
//! damped spring): what a figure's clips are brought in by, and its lean, its recoil and its
//! head's turn eased by (`seat_figure`, `figure_sway`). Stepped by its exact solution for a
//! target held over the step, so a frame of 1/30 s and two of 1/60 s land in the same place:
//! nothing of it hangs on the frame rate, only on the seconds gone.
//!
//! From rest it eases in (it sets off at no speed) and out (it comes in on its target, never
//! past it), and a target that moves mid-way is taken up from where it is and how fast it goes.

use std::ops::{Add, Mul, Sub};

/// What a spring can draw: a number, or a vector of them.
pub(crate) trait Springy:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self>
{
}

impl<T> Springy for T where
    T: Copy + Default + Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>
{
}

/// How many of its own `1 / omega`s a spring takes to come within 4% of a target from rest:
/// a spring of `omega = SETTLE / seconds` is there, to the eye, in those seconds.
pub(crate) const SETTLE: f32 = 5.0;

/// Where a value is and how fast it goes, a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spring<T> {
    pub value: T,
    pub rate: T,
}

impl<T: Springy> Spring<T> {
    /// At rest at a value.
    pub fn at(value: T) -> Spring<T> {
        Spring {
            value,
            rate: T::default(),
        }
    }

    /// Drawn on so many seconds after a target, at a stiffness (`omega`, a second; the larger,
    /// the quicker): the value where it is then, and its rate.
    pub fn step(&mut self, target: T, omega: f32, seconds: f32) -> T {
        if seconds <= 0.0 || omega <= 0.0 {
            return self.value;
        }

        let off = self.value - target;
        let carried = (self.rate + (off * omega)) * seconds;
        let decay = (-omega * seconds).exp();
        self.value = target + ((off + carried) * decay);
        self.rate = (self.rate - (carried * omega)) * decay;
        self.value
    }
}

/// The stiffness that brings a spring in, to the eye, in so many seconds.
pub fn omega(seconds: f32) -> f32 {
    SETTLE / seconds.max(1e-3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn its_steps_land_where_one_long_step_does() {
        let mut one = Spring::at(0.0f32);
        one.step(1.0, 12.0, 0.2);
        for steps in [2, 7, 12, 50] {
            let mut many = Spring::at(0.0f32);
            for _ in 0..steps {
                many.step(1.0, 12.0, 0.2 / steps as f32);
            }
            assert!((many.value - one.value).abs() < 1e-5, "{steps} steps");
            assert!((many.rate - one.rate).abs() < 1e-4, "{steps} steps");
        }

        // A vector the same, moving when it starts.
        let start = Spring {
            value: Vec3::new(1.0, -2.0, 0.5),
            rate: Vec3::new(-3.0, 4.0, 0.0),
        };
        let mut one = start;
        one.step(Vec3::ZERO, 9.0, 0.3);
        let mut many = start;
        for _ in 0..18 {
            many.step(Vec3::ZERO, 9.0, 0.3 / 18.0);
        }
        assert!((many.value - one.value).length() < 1e-5);
    }

    #[test]
    fn from_rest_it_eases_in_and_comes_in_without_going_past() {
        let mut spring = Spring::at(0.0f32);
        let omega = omega(0.2);
        let mut last = 0.0;
        let mut first = None;
        for _ in 0..60 {
            let now = spring.step(1.0, omega, 1.0 / 60.0);
            assert!(now >= last - 1e-6 && now <= 1.0 + 1e-6, "{now}");
            first.get_or_insert(now);
            last = now;
        }

        // Slower off the mark than a straight line over the same 0.2 s, and there by its end.
        assert!(first.unwrap() < (1.0 / 60.0) / 0.2);
        let mut spring = Spring::at(0.0f32);
        spring.step(1.0, omega, 0.2);
        assert!(spring.value > 0.95);
    }

    #[test]
    fn a_still_step_changes_nothing() {
        let mut spring = Spring {
            value: 2.0f32,
            rate: 1.0,
        };
        assert_eq!(spring.step(0.0, 10.0, 0.0), 2.0);
        assert_eq!(spring.rate, 1.0);
    }
}
