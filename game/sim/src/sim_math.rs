//! The only door to std's float maths: just sqrt, floor, ceil, abs, exact by IEEE 754 everywhere.

use std::cmp::Ordering;

use crate::exact_math::ExactMath;

/// Godot's built-ins and the sim's rounding (C# `SimMath`).
pub struct SimMath;

/// 2^52: a double this size or over is whole.
const WHOLE: f64 = 4503599627370496.0;

const FRACTION_BITS: i64 = (1i64 << 52) - 1;

const HIDDEN_BIT: i64 = 1i64 << 52;

impl SimMath {
    pub const TAU: f64 = std::f64::consts::TAU;

    pub const PI: f64 = std::f64::consts::PI;

    /// Godot's CMP_EPSILON.
    pub const EPSILON: f64 = 0.00001;

    #[expect(
        clippy::neg_cmp_op_on_partial_ord,
        reason = "a NaN goes the way C#'s comparison sends it"
    )]
    pub fn round_half_away(value: f64) -> f64 {
        let size = value.abs();
        if !(size < WHOLE) {
            return value;
        }

        let mut rounded = size.floor();
        if size - rounded >= 0.5 {
            rounded += 1.0;
        }

        if (value.to_bits() as i64) < 0 {
            -rounded
        } else {
            rounded
        }
    }

    #[expect(
        clippy::neg_cmp_op_on_partial_ord,
        reason = "a NaN goes the way C#'s comparison sends it"
    )]
    pub fn round_half_even(value: f64) -> f64 {
        let size = value.abs();
        if !(size < WHOLE) {
            return value;
        }

        let mut rounded = size.floor();
        let rest = size - rounded;
        if rest > 0.5 || (rest == 0.5 && rounded - (2.0 * (rounded * 0.5).floor()) != 0.0) {
            rounded += 1.0;
        }

        if (value.to_bits() as i64) < 0 {
            -rounded
        } else {
            rounded
        }
    }

    /// C#'s `double.CompareTo`: NaN before every number and equal to itself, -0 equal to 0.
    pub fn compare(a: f64, b: f64) -> Ordering {
        match a.partial_cmp(&b) {
            Some(order) => order,
            None if a.is_nan() && b.is_nan() => Ordering::Equal,
            None if a.is_nan() => Ordering::Less,
            None => Ordering::Greater,
        }
    }

    /// From 0 to 1 and still at both, as a smoothstep goes.
    #[inline]
    pub fn ease(t: f64) -> f64 {
        t * t * (3.0 - (2.0 * t))
    }

    /// Godot's bsearch, step for step, whatever order the list is in.
    #[inline]
    pub fn lower_bound<T: PartialOrd>(values: &[T], value: &T) -> usize {
        let mut low = 0;
        let mut high = values.len();
        while low < high {
            let middle = (low + high) / 2;
            if values[middle] < *value {
                low = middle + 1;
            } else {
                high = middle;
            }
        }

        low
    }

    /// C#'s `Array.IndexOf`.
    pub fn index_of(values: &[i32], value: i32) -> i32 {
        values
            .iter()
            .position(|&one| one == value)
            .map_or(-1, |at| at as i32)
    }

    /// Godot's roundi.
    pub fn round_to_int(value: f64) -> i32 {
        Self::round_half_away(value) as i32
    }

    pub fn round_to_long(value: f64) -> i64 {
        Self::round_half_away(value) as i64
    }

    /// As a cast to f32 rounds, worked on the double's bits as integers so every runtime agrees.
    pub fn round_to_single(value: f64) -> f64 {
        let bits = value.to_bits() as i64;
        let biased = ((bits >> 52) & 0x7FF) as i32;
        if biased == 0x7FF || (bits & i64::MAX) == 0 {
            return value;
        }

        let negative = bits & i64::MIN;
        let mut exponent = biased - 1023;

        let significand = (bits & FRACTION_BITS) | (if biased == 0 { 0 } else { HIDDEN_BIT });

        // Bits below the float's last place: 29 for a normal float, more under 2^-126.
        let below = if exponent < -126 {
            29 + (-126 - exponent)
        } else {
            29
        };
        if below > 54 {
            return f64::from_bits(negative as u64);
        }

        let mut kept = significand >> below;
        let rest = significand & ((1i64 << below) - 1);
        let half = 1i64 << (below - 1);
        if rest > half || (rest == half && (kept & 1) != 0) {
            kept += 1;
        }

        if exponent < -126 {
            // Whole numbers of 2^-149, the float's smallest step: exactly a double.
            let small = kept as f64 * Self::power_of_two(-149);
            return if negative != 0 { -small } else { small };
        }

        if kept == 1i64 << 24 {
            kept >>= 1;
            exponent += 1;
        }

        if exponent > 127 {
            return if negative != 0 {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }

        f64::from_bits(
            (negative | (((exponent + 1023) as i64) << 52) | ((kept << 29) & FRACTION_BITS)) as u64,
        )
    }

    pub fn sqrt(value: f64) -> f64 {
        value.sqrt()
    }

    /// ExactMath's, as the other transcendentals here: libm differs between platforms.
    pub fn sin(angle: f64) -> f64 {
        ExactMath::sin(angle)
    }

    pub fn cos(angle: f64) -> f64 {
        ExactMath::cos(angle)
    }

    pub fn atan2(y: f64, x: f64) -> f64 {
        ExactMath::atan2(y, x)
    }

    pub fn tan(angle: f64) -> f64 {
        ExactMath::tan(angle)
    }

    /// Godot's asin holds its argument within -1…1 first.
    pub fn asin(value: f64) -> f64 {
        if value < -1.0 {
            -Self::PI / 2.0
        } else if value > 1.0 {
            Self::PI / 2.0
        } else {
            ExactMath::asin(value)
        }
    }

    pub fn pow(value: f64, power: f64) -> f64 {
        ExactMath::pow(value, power)
    }

    pub fn deg_to_rad(degrees: f64) -> f64 {
        degrees * (Self::PI / 180.0)
    }

    pub fn rad_to_deg(radians: f64) -> f64 {
        radians * (180.0 / Self::PI)
    }

    pub fn sign(value: f64) -> f64 {
        if value > 0.0 {
            1.0
        } else if value < 0.0 {
            -1.0
        } else {
            0.0
        }
    }

    pub fn is_zero_approx(value: f64) -> bool {
        value.abs() < Self::EPSILON
    }

    /// Exact: written in the bits where normal, else by halvings and doublings.
    pub fn power_of_two(exponent: i32) -> f64 {
        if (-1022..=1023).contains(&exponent) {
            return f64::from_bits(((exponent + 1023) as u64) << 52);
        }

        let mut value = 1.0;
        let mut i = 0;
        while i < exponent {
            value *= 2.0;
            i += 1;
        }

        let mut i = 0;
        while i > exponent {
            value *= 0.5;
            i -= 1;
        }

        value
    }

    /// The remainder that takes the divisor's sign (Godot's posmod).
    pub fn pos_mod(value: i32, divisor: i32) -> i32 {
        let mut remainder = value.wrapping_rem(divisor);
        if (remainder < 0 && divisor > 0) || (remainder > 0 && divisor < 0) {
            remainder = remainder.wrapping_add(divisor);
        }

        remainder
    }

    pub fn ceil_to_int(value: f64) -> i32 {
        value.ceil() as i32
    }

    pub fn floor_to_int(value: f64) -> i32 {
        value.floor() as i32
    }

    /// Godot's clampi(floori(), 0, most), clamped before the cast: past 32 bits it is still `most`.
    pub fn cell_within(value: f64, most: i32) -> i32 {
        if value.is_nan() || value <= 0.0 {
            return 0;
        }

        if value >= most as f64 {
            most
        } else {
            Self::floor_to_int(value)
        }
    }

    pub fn abs(value: f64) -> f64 {
        value.abs()
    }

    pub fn floor(value: f64) -> f64 {
        value.floor()
    }

    /// The sign of the dividend.
    pub fn fmod(value: f64, divisor: f64) -> f64 {
        value % divisor
    }

    /// The shortest turn.
    pub fn angle_difference(from: f64, to: f64) -> f64 {
        let difference = Self::fmod(to - from, Self::TAU);
        Self::fmod(2.0 * difference, Self::TAU) - difference
    }

    pub fn lerp_angle(from: f64, to: f64, weight: f64) -> f64 {
        from + (Self::angle_difference(from, to) * weight)
    }

    /// Godot's minf: the second where the first is not under it, a NaN among them.
    pub fn min(a: f64, b: f64) -> f64 {
        if a < b {
            a
        } else {
            b
        }
    }

    /// Godot's maxf: the second where the first is not over it, a NaN among them.
    pub fn max(a: f64, b: f64) -> f64 {
        if a > b {
            a
        } else {
            b
        }
    }

    pub fn min_i32(a: i32, b: i32) -> i32 {
        if a < b {
            a
        } else {
            b
        }
    }

    pub fn max_i32(a: i32, b: i32) -> i32 {
        if a > b {
            a
        } else {
            b
        }
    }

    /// Which stretch between neighbours of a rising list `at` lies in: the last not over it.
    pub fn stretch_of(rising: &[f64], at: f64) -> usize {
        let mut low = 0;
        let mut high = rising.len() - 1;
        while high - low > 1 {
            let middle = (low + high) >> 1;
            if rising[middle] <= at {
                low = middle;
            } else {
                high = middle;
            }
        }

        low
    }

    pub fn lerp(from: f64, to: f64, weight: f64) -> f64 {
        from + ((to - from) * weight)
    }

    pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
        if value < min {
            min
        } else if value > max {
            max
        } else {
            value
        }
    }

    /// Godot's: within EPSILON of the first's size, and of one at the least.
    pub fn is_equal_approx(a: f64, b: f64) -> bool {
        if a == b {
            return true;
        }

        let mut tolerance = Self::EPSILON * a.abs();
        if tolerance < Self::EPSILON {
            tolerance = Self::EPSILON;
        }

        (a - b).abs() < tolerance
    }

    pub fn clamp_i32(value: i32, min: i32, max: i32) -> i32 {
        if value < min {
            min
        } else if value > max {
            max
        } else {
            value
        }
    }

    /// Unchecked, as C#'s: the least int is itself.
    pub fn abs_i32(value: i32) -> i32 {
        if value < 0 {
            value.wrapping_neg()
        } else {
            value
        }
    }

    pub fn sign_i32(value: i32) -> i32 {
        if value > 0 {
            1
        } else if value < 0 {
            -1
        } else {
            0
        }
    }

    pub fn move_toward(from: f64, to: f64, delta: f64) -> f64 {
        if (to - from).abs() <= delta {
            to
        } else {
            from + (Self::sign(to - from) * delta)
        }
    }

    pub fn atan(value: f64) -> f64 {
        ExactMath::atan(value)
    }
}

#[cfg(test)]
mod tests {
    use super::SimMath;

    #[test]
    fn scalars_answer_as_godot_does() {
        assert!(SimMath::is_equal_approx(1.0, 1.000001));
        assert!(!SimMath::is_equal_approx(1.0, 1.0001));
        assert!(SimMath::is_equal_approx(1000.0, 1000.009));
        assert!(!SimMath::is_equal_approx(1000.0, 1000.011));
        assert!(SimMath::is_equal_approx(0.0, 0.000009));
        assert!(!SimMath::is_equal_approx(0.0, 0.000011));
        assert!(SimMath::is_equal_approx(-4.0, -4.00003));

        assert_eq!(SimMath::ceil_to_int(2.0), 2);
        assert_eq!(SimMath::ceil_to_int(2.1), 3);
        assert_eq!(SimMath::ceil_to_int(-2.1), -2);
        assert_eq!(SimMath::floor_to_int(2.9), 2);
        assert_eq!(SimMath::floor_to_int(-2.1), -3);
        assert_eq!(SimMath::floor_to_int(-2.0), -2);

        assert_eq!(SimMath::lerp(2.0, 5.0, 0.25), 2.75);
        assert_eq!(SimMath::clamp(1.5, 0.0, 1.0), 1.0);
        assert_eq!(SimMath::clamp(-1.5, 0.0, 1.0), 0.0);
        assert_eq!(SimMath::clamp(0.5, 0.0, 1.0), 0.5);
    }

    #[test]
    fn rounding_takes_halves_as_told() {
        assert_eq!(SimMath::round_half_away(2.5), 3.0);
        assert_eq!(SimMath::round_half_away(-2.5), -3.0);
        assert_eq!(SimMath::round_half_away(0.49999999999999994), 0.0);
        assert_eq!(SimMath::round_half_even(2.5), 2.0);
        assert_eq!(SimMath::round_half_even(3.5), 4.0);
        assert_eq!(SimMath::round_half_even(-2.5), -2.0);
        assert_eq!(
            SimMath::round_half_away(-0.3).to_bits(),
            (-0.0f64).to_bits()
        );
        assert_eq!(SimMath::round_to_int(-7.5), -8);
    }

    #[test]
    fn pos_mod_takes_the_divisors_sign() {
        assert_eq!(SimMath::pos_mod(-1, 65536), 65535);
        assert_eq!(SimMath::pos_mod(65536 + 7, 65536), 7);
        assert_eq!(SimMath::pos_mod(5, -3), -1);
        assert_eq!(SimMath::pos_mod(0, 4), 0);
    }

    #[test]
    fn angles_wrap_as_godot_does() {
        let difference = SimMath::angle_difference(0.1, SimMath::TAU - 0.1);
        assert!((difference + 0.2).abs() < 1e-12);
        assert_eq!(SimMath::move_toward(1.0, 5.0, 1.5), 2.5);
        assert_eq!(SimMath::move_toward(1.0, 2.0, 1.5), 2.0);
        assert_eq!(SimMath::asin(2.0), SimMath::PI / 2.0);
    }
}
