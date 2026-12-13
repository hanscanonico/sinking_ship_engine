//! Her rotation as nine numbers, no yaw, no sine or cosine: + - x / and roots only, kept square.

use crate::sim_math::SimMath;
pub struct Attitude;

impl Attitude {
    pub fn level() -> Vec<f64> {
        vec![1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
    }

    /// Radians about the world's +z: positive lifts her bow.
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

    /// Radians about her own +x: positive puts her starboard side down.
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

    /// Gram-Schmidt: her length a unit, her up square to it, her beam their cross product.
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

    /// The worst entry of RᵀR off the identity.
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

    /// The world's up in her axes.
    pub fn up(rotation: &[f64]) -> Vec<f64> {
        vec![rotation[3], rotation[4], rotation[5]]
    }

    pub fn ahead(rotation: &[f64], x: f64, y: f64, z: f64) -> f64 {
        (rotation[0] * x) + (rotation[1] * y) + (rotation[2] * z)
    }

    pub fn abeam(rotation: &[f64], x: f64, y: f64, z: f64) -> f64 {
        (rotation[6] * x) + (rotation[7] * y) + (rotation[8] * z)
    }

    /// Within ±90°: a fixed eight-term series, so the bake reads a limit in degrees without sin.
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

/// Cosine and sine of a small turn by their series, made a unit pair.
fn turn(angle: f64) -> [f64; 2] {
    let square = angle * angle;
    let c = 1.0 - (square / 2.0 * (1.0 - (square / 12.0 * (1.0 - (square / 30.0)))));
    let s = angle * (1.0 - (square / 6.0 * (1.0 - (square / 20.0 * (1.0 - (square / 42.0))))));
    let length = SimMath::sqrt((c * c) + (s * s));
    [c / length, s / length]
}
