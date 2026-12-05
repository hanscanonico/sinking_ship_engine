//! A turn of space (Godot's Basis): three rows, a value (`Basis.cs`). Times a vector, each
//! row's dot with it.

use std::fmt;
use std::ops::Mul;

use crate::quat::Quat;
use crate::sim_math::SimMath;
use crate::vec3::Vec3;

/// A turn of space by its rows (C# `Basis`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basis {
    pub row0: Vec3,
    pub row1: Vec3,
    pub row2: Vec3,
}

impl Default for Basis {
    fn default() -> Self {
        Basis::IDENTITY
    }
}

impl Basis {
    pub const IDENTITY: Basis = Basis::new(Vec3::RIGHT, Vec3::UP, Vec3::new(0.0, 0.0, 1.0));

    pub const fn new(row0: Vec3, row1: Vec3, row2: Vec3) -> Self {
        Basis { row0, row1, row2 }
    }

    /// The turn by an angle in radians about an axis of length one.
    pub fn from_axis_angle(axis: Vec3, angle: f64) -> Basis {
        let axis_sq = Vec3::new(axis.x * axis.x, axis.y * axis.y, axis.z * axis.z);
        let cosine = SimMath::cos(angle);
        let r00 = axis_sq.x + (cosine * (1.0 - axis_sq.x));
        let r11 = axis_sq.y + (cosine * (1.0 - axis_sq.y));
        let r22 = axis_sq.z + (cosine * (1.0 - axis_sq.z));

        let sine = SimMath::sin(angle);
        let t = 1.0 - cosine;

        let mut xyzt = axis.x * axis.y * t;
        let mut zyxs = axis.z * sine;
        let r01 = xyzt - zyxs;
        let r10 = xyzt + zyxs;

        xyzt = axis.x * axis.z * t;
        zyxs = axis.y * sine;
        let r02 = xyzt + zyxs;
        let r20 = xyzt - zyxs;

        xyzt = axis.y * axis.z * t;
        zyxs = axis.x * sine;
        let r12 = xyzt - zyxs;
        let r21 = xyzt + zyxs;

        Basis::new(
            Vec3::new(r00, r01, r02),
            Vec3::new(r10, r11, r12),
            Vec3::new(r20, r21, r22),
        )
    }

    /// The turn a quaternion is (Godot's Basis(Quaternion)).
    pub fn from_quat(q: Quat) -> Basis {
        let d = (q.x * q.x) + (q.y * q.y) + (q.z * q.z) + (q.w * q.w);
        let s = 2.0 / d;
        let xs = q.x * s;
        let ys = q.y * s;
        let zs = q.z * s;
        let wx = q.w * xs;
        let wy = q.w * ys;
        let wz = q.w * zs;
        let xx = q.x * xs;
        let xy = q.x * ys;
        let xz = q.x * zs;
        let yy = q.y * ys;
        let yz = q.y * zs;
        let zz = q.z * zs;
        Basis::new(
            Vec3::new(1.0 - (yy + zz), xy - wz, xz + wy),
            Vec3::new(xy + wz, 1.0 - (xx + zz), yz - wx),
            Vec3::new(xz - wy, yz + wx, 1.0 - (xx + yy)),
        )
    }

    /// Its first column: where it takes x (Godot's basis.x).
    pub fn x(&self) -> Vec3 {
        Vec3::new(self.row0.x, self.row1.x, self.row2.x)
    }

    /// Its second column: where it takes y (Godot's basis.y).
    pub fn y(&self) -> Vec3 {
        Vec3::new(self.row0.y, self.row1.y, self.row2.y)
    }

    /// Its third column: where it takes z (Godot's basis.z).
    pub fn z(&self) -> Vec3 {
        Vec3::new(self.row0.z, self.row1.z, self.row2.z)
    }

    /// Godot's inverse: by its cofactors, whatever it is.
    pub fn inverse(&self) -> Basis {
        let co0 = self.cofactor(1, 1, 2, 2);
        let co1 = self.cofactor(1, 2, 2, 0);
        let co2 = self.cofactor(1, 0, 2, 1);
        let det = (self.row0.x * co0) + (self.row0.y * co1) + (self.row0.z * co2);
        let s = 1.0 / det;
        Basis::new(
            Vec3::new(
                co0 * s,
                self.cofactor(0, 2, 2, 1) * s,
                self.cofactor(0, 1, 1, 2) * s,
            ),
            Vec3::new(
                co1 * s,
                self.cofactor(0, 0, 2, 2) * s,
                self.cofactor(0, 2, 1, 0) * s,
            ),
            Vec3::new(
                co2 * s,
                self.cofactor(0, 1, 2, 0) * s,
                self.cofactor(0, 0, 1, 1) * s,
            ),
        )
    }

    fn row(&self, row: usize) -> Vec3 {
        match row {
            0 => self.row0,
            1 => self.row1,
            _ => self.row2,
        }
    }

    fn cofactor(&self, row1: usize, col1: usize, row2: usize, col2: usize) -> f64 {
        (self.row(row1)[col1] * self.row(row2)[col2])
            - (self.row(row1)[col2] * self.row(row2)[col1])
    }

    /// Rows for columns: the turn back, for a basis that only turns.
    pub fn transposed(&self) -> Basis {
        Basis::new(
            Vec3::new(self.row0.x, self.row1.x, self.row2.x),
            Vec3::new(self.row0.y, self.row1.y, self.row2.y),
            Vec3::new(self.row0.z, self.row1.z, self.row2.z),
        )
    }
}

impl Mul<Vec3> for Basis {
    type Output = Vec3;

    fn mul(self, vector: Vec3) -> Vec3 {
        Vec3::new(
            self.row0.dot(vector),
            self.row1.dot(vector),
            self.row2.dot(vector),
        )
    }
}

/// One turn after another: the second, then the first.
impl Mul<Basis> for Basis {
    type Output = Basis;

    fn mul(self, b: Basis) -> Basis {
        let a = self;
        Basis::new(
            Vec3::new(b.x().dot(a.row0), b.y().dot(a.row0), b.z().dot(a.row0)),
            Vec3::new(b.x().dot(a.row1), b.y().dot(a.row1), b.z().dot(a.row1)),
            Vec3::new(b.x().dot(a.row2), b.y().dot(a.row2), b.z().dot(a.row2)),
        )
    }
}

/// As C#'s `ToString`: "[row0, row1, row2]".
impl fmt::Display for Basis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}, {}]", self.row0, self.row1, self.row2)
    }
}

#[cfg(test)]
mod tests {
    use super::Basis;
    use crate::quat::Quat;
    use crate::sim_math::SimMath;
    use crate::vec3::Vec3;

    /// Godot's vectors hold 32-bit floats, so what passed through one is held to a float's precision.
    const FLOAT: f64 = 2e-6;

    fn near(found: Vec3, expected: Vec3) {
        for each in [
            found.x - expected.x,
            found.y - expected.y,
            found.z - expected.z,
        ] {
            assert!(each.abs() <= FLOAT, "{found} for {expected}");
        }
    }

    /// Godot 4.7.1's own answers (MathsTests.ABasisTurnsAsGodotDoes).
    #[test]
    fn a_basis_turns_as_godot_does() {
        let point = Vec3::new(1.5, -2.0, 0.25);

        let quarter = Basis::from_axis_angle(Vec3::FORWARD, SimMath::PI * 0.5);
        near(quarter.row0, Vec3::new(-4.371139e-08, 1.0, 0.0));
        near(quarter.row1, Vec3::new(-1.0, -4.371139e-08, 0.0));
        near(quarter.row2, Vec3::new(0.0, 0.0, 1.0));
        near(quarter * point, Vec3::new(-2.0, -1.4999999, 0.25));
        near(
            quarter.transposed() * point,
            Vec3::new(1.9999999, 1.5000001, 0.25),
        );
        assert!(quarter != Basis::IDENTITY);

        let about = Basis::from_axis_angle(Vec3::RIGHT, 0.3);
        near(about.row0, Vec3::new(1.0, 0.0, 0.0));
        near(about.row1, Vec3::new(0.0, 0.9553365, -0.29552022));
        near(about.row2, Vec3::new(0.0, 0.29552022, 0.9553365));
        near(about * point, Vec3::new(1.5, -1.9845531, -0.3522063));
        near(
            about.transposed() * point,
            Vec3::new(1.5, -1.836793, 0.8298746),
        );

        let skew = Basis::from_axis_angle(Vec3::new(0.6, 0.0, 0.8), -1.2);
        near(skew.row0, Vec3::new(0.59190893, 0.7456313, 0.3060683));
        near(skew.row1, Vec3::new(-0.7456313, 0.3623577, 0.5592235));
        near(skew.row2, Vec3::new(0.3060683, -0.5592235, 0.7704488));
        near(skew * point, Vec3::new(-0.52688205, -1.7033564, 1.7701616));
        near(
            skew.transposed() * point,
            Vec3::new(2.4556432, 0.25392568, -0.4667323),
        );

        assert_eq!(Basis::IDENTITY * point, point);
        assert!(Basis::IDENTITY.transposed() == Basis::IDENTITY);
    }

    #[test]
    fn a_basis_undoes_itself() {
        let skew = Basis::from_axis_angle(Vec3::new(0.6, 0.0, 0.8), -1.2);
        let point = Vec3::new(1.5, -2.0, 0.25);
        near(skew.inverse() * (skew * point), point);
        near((skew * skew.inverse()).row0, Vec3::RIGHT);
        near((skew * skew.inverse()).row1, Vec3::UP);
        let stretched = Basis::new(
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(0.0, 4.0, 0.0),
            Vec3::new(0.0, 0.0, 0.5),
        );
        assert_eq!(
            stretched.inverse(),
            Basis::new(
                Vec3::new(0.5, 0.0, 0.0),
                Vec3::new(0.0, 0.25, 0.0),
                Vec3::new(0.0, 0.0, 2.0)
            )
        );
    }

    #[test]
    fn a_quaternion_is_its_turn() {
        // Half a turn about y: x to -x, z to -z.
        let half = Basis::from_quat(Quat::new(0.0, 1.0, 0.0, 0.0));
        assert_eq!(half * Vec3::new(1.0, 2.0, 3.0), Vec3::new(-1.0, 2.0, -3.0));
        assert_eq!(
            Basis::from_quat(Quat::new(0.0, 0.0, 0.0, 1.0)),
            Basis::IDENTITY
        );
        let about = Basis::from_axis_angle(Vec3::RIGHT, 0.3);
        let quat = Quat::new(SimMath::sin(0.15), 0.0, 0.0, SimMath::cos(0.15));
        let from_quat = Basis::from_quat(quat);
        near(from_quat.row1, about.row1);
        near(from_quat.row2, about.row2);
    }
}
