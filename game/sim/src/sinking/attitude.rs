//! Which way the ship points as a whole (§5b.1): a rotation from ship space to the world, nine
//! numbers row by row, never three angles. She pitches about the world's athwartships axis and
//! rolls about her own length, so her bow never swings off its heading (she never yaws); each
//! turn is a small one, built from a power series and squared back up, and every step leaves
//! the rotation square — its columns unit and at right angles. Only +, −, ×, ÷ and square roots
//! on 64-bit floats run here — no sine or cosine (D4, R21).
//!
//! Ported from the C# `Sinking/Attitude.cs`.

use crate::sim_math::SimMath;
/// Which way the ship points as a whole (§5b.1): a rotation from ship space to the world, nine numbers row by row, never three angles. She pitches about the world's athwartships axis and rolls about her own length, so her bow never swings off its heading (she never yaws); each turn is a small one, built from a power series and squared back up, and every step leaves the rotation square — its columns unit and at right angles. Only +, −, ×, ÷ and square roots on 64-bit floats run here — no sine or cosine (D4, R21).
pub struct Attitude;

impl Attitude {
    /// Upright: ship space is the world's.
    pub fn level() -> Vec<f64> {
        vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
    }

    /// A rotation pitched by an angle in radians about the world's athwartships axis (+z): a positive angle lifts her bow.
    pub fn pitched(rotation: &[f64], angle: f64) -> Vec<f64> {
        let [c, s] = turn(angle);
        let mut made = rotation.to_vec();
        for column in 0..3 {
            let x = rotation[column];
            let y = rotation[3 + column];
            made[column] = (c * x) - (s * y);
            made[3 + column] = (s * x) + (c * y);
        }

        made
    }

    /// A rotation rolled by an angle in radians about her own length (+x): a positive angle puts her starboard side down.
    pub fn rolled(rotation: &[f64], angle: f64) -> Vec<f64> {
        let [c, s] = turn(angle);
        let mut made = rotation.to_vec();
        for row in 0..3 {
            let y = rotation[(row * 3) + 1];
            let z = rotation[(row * 3) + 2];
            made[(row * 3) + 1] = (c * y) + (s * z);
            made[(row * 3) + 2] = (-s * y) + (c * z);
        }

        made
    }

    /// A rotation squared back up: her length made a unit, her up made a unit at right angles to it, her beam the two's cross product.
    pub fn squared(rotation: &[f64]) -> Vec<f64> {
        let mut ax = rotation[0];
        let mut ay = rotation[3];
        let mut az = rotation[6];
        let mut length = SimMath::sqrt((ax * ax) + (ay * ay) + (az * az));
        ax /= length;
        ay /= length;
        az /= length;
        let mut bx = rotation[1];
        let mut by = rotation[4];
        let mut bz = rotation[7];
        let along = (ax * bx) + (ay * by) + (az * bz);
        bx -= along * ax;
        by -= along * ay;
        bz -= along * az;
        length = SimMath::sqrt((bx * bx) + (by * by) + (bz * bz));
        bx /= length;
        by /= length;
        bz /= length;
        vec![
            ax,
            bx,
            (ay * bz) - (az * by),
            ay,
            by,
            (az * bx) - (ax * bz),
            az,
            bz,
            (ax * by) - (ay * bx),
        ]
    }

    /// How far a rotation is from square: the most any entry of its transpose times itself stands off the identity's.
    pub fn squareness(rotation: &[f64]) -> f64 {
        let mut worst = 0.0;
        for i in 0..3 {
            for j in 0..3 {
                let mut dot = 0.0;
                for k in 0..3 {
                    dot += rotation[(k * 3) + i] * rotation[(k * 3) + j];
                }

                worst = SimMath::max(worst, SimMath::abs(dot - if i == j { 1.0 } else { 0.0 }));
            }
        }

        worst
    }

    /// The world's up in a rotation's ship axes: x, y, z.
    pub fn up(rotation: &[f64]) -> Vec<f64> {
        vec![rotation[3], rotation[4], rotation[5]]
    }

    /// Where ship point (x, y, z) stands from her origin along the world's horizontal axes under a rotation: forward (x), and athwartships (z).
    pub fn ahead(rotation: &[f64], x: f64, y: f64, z: f64) -> f64 {
        (rotation[0] * x) + (rotation[1] * y) + (rotation[2] * z)
    }

    pub fn abeam(rotation: &[f64], x: f64, y: f64, z: f64) -> f64 {
        (rotation[6] * x) + (rotation[7] * y) + (rotation[8] * z)
    }

    /// The sine of an angle in degrees, within a right angle either way: its power series to the fifteenth power, always the same eight terms in the same order, so a limit in degrees from the data is read inside the bake without a sine (R21).
    pub fn sine_of_degrees(degrees: f64) -> f64 {
        let x = degrees * SimMath::PI / 180.0;
        let mut term = x;
        let mut sum = x;
        let mut power = 3;
        while power < 16 {
            term *= -x * x / f64::from(power * (power - 1));
            sum += term;
            power += 2;
        }

        sum
    }
}

/// The cosine and sine of a small turn, by their series, made a unit pair.
fn turn(angle: f64) -> [f64; 2] {
    let square = angle * angle;
    let c = 1.0 - (square / 2.0 * (1.0 - (square / 12.0 * (1.0 - (square / 30.0)))));
    let s = angle * (1.0 - (square / 6.0 * (1.0 - (square / 20.0 * (1.0 - (square / 42.0))))));
    let length = SimMath::sqrt((c * c) + (s * s));
    [c / length, s / length]
}
