//! A critically damped spring, stepped by its exact solution: never hangs on the frame rate.

use std::ops::{Add, Mul, Sub};

pub(crate) trait Springy:
    Copy + Default + Add<Output = Self> + Sub<Output = Self> + Mul<f32, Output = Self>
{
}

impl<T> Springy for T where
    T: Copy + Default + Add<Output = T> + Sub<Output = T> + Mul<f32, Output = T>
{
}

/// Its own `1 / omega`s a spring takes to come within 4% of a target from rest.
pub(crate) const SETTLE: f32 = 5.0;

/// `rate` a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spring<T> {
    pub value: T,
    pub rate: T,
}

impl<T: Springy> Spring<T> {
    pub fn at(value: T) -> Spring<T> {
        Spring {
            value,
            rate: T::default(),
        }
    }

    /// `omega` a second, the larger the quicker.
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

        // Slower off the mark than a straight line over the same 0.2 s.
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
