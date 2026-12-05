//! Which way the ship points as a whole (§5b.1): a rotation from ship space to the world, nine
//! numbers row by row, never three angles. She pitches about the world's athwartships axis and
//! rolls about her own length, so her bow never swings off its heading (she never yaws); each
//! turn is a small one, built from a power series and squared back up, and every step leaves
//! the rotation square — its columns unit and at right angles. Only +, −, ×, ÷ and square roots
//! on 64-bit floats run here — no sine or cosine (D4, R21).
//!
//! Ported from the C# `Sinking/Attitude.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

/// Which way the ship points as a whole (§5b.1): a rotation from ship space to the world, nine numbers row by row, never three angles. She pitches about the world's athwartships axis and rolls about her own length, so her bow never swings off its heading (she never yaws); each turn is a small one, built from a power series and squared back up, and every step leaves the rotation square — its columns unit and at right angles. Only +, −, ×, ÷ and square roots on 64-bit floats run here — no sine or cosine (D4, R21).
pub struct Attitude;

impl Attitude {
    /// Upright: ship space is the world's.
    pub fn level() -> Vec<f64> {
        todo!()
    }

    /// A rotation pitched by an angle in radians about the world's athwartships axis (+z): a positive angle lifts her bow.
    pub fn pitched(rotation: &[f64], angle: f64) -> Vec<f64> {
        todo!()
    }

    /// A rotation rolled by an angle in radians about her own length (+x): a positive angle puts her starboard side down.
    pub fn rolled(rotation: &[f64], angle: f64) -> Vec<f64> {
        todo!()
    }

    /// A rotation squared back up: her length made a unit, her up made a unit at right angles to it, her beam the two's cross product.
    pub fn squared(rotation: &[f64]) -> Vec<f64> {
        todo!()
    }

    /// How far a rotation is from square: the most any entry of its transpose times itself stands off the identity's.
    pub fn squareness(rotation: &[f64]) -> f64 {
        todo!()
    }

    /// The world's up in a rotation's ship axes: x, y, z.
    pub fn up(rotation: &[f64]) -> Vec<f64> {
        todo!()
    }

    /// Where ship point (x, y, z) stands from her origin along the world's horizontal axes under a rotation: forward (x), and athwartships (z).
    pub fn ahead(rotation: &[f64], x: f64, y: f64, z: f64) -> f64 {
        todo!()
    }

    pub fn abeam(rotation: &[f64], x: f64, y: f64, z: f64) -> f64 {
        todo!()
    }

    /// The sine of an angle in degrees, within a right angle either way: its power series to the fifteenth power, always the same eight terms in the same order, so a limit in degrees from the data is read inside the bake without a sine (R21).
    pub fn sine_of_degrees(degrees: f64) -> f64 {
        todo!()
    }
}
