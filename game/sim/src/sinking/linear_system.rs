//! A square system of linear equations solved (SinkStepper's solve together): row by row in a
//! fixed order, so the same system gives the same answer to the last bit (D4). Only +, −, ×, ÷
//! on 64-bit floats run here (R21).
//!
//! Ported from the C# `Sinking/LinearSystem.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

/// A square system of linear equations solved (SinkStepper's solve together): row by row in a fixed order, so the same system gives the same answer to the last bit (D4). Only +, −, ×, ÷ on 64-bit floats run here (R21).
pub struct LinearSystem;

impl LinearSystem {
    /// The x for which the matrix (rows of count) times x is the values: Gauss's elimination, the largest pivot first. A row is taken from another only where the pivot's row is not 0, and only from a row whose own entry under the pivot is not 0: taking factor × 0 leaves every number as it was — none is ever -0, the slopes starting at +0 and a difference that comes to 0 being +0 — and a factor of 0 takes nothing. Where the factor is not finite, or the pivot is not a number (so every factor is not, 0 over it too), the whole row is taken as it stands.
    pub fn solved(matrix: &[f64], values: &[f64], count: i32) -> Vec<f64> {
        todo!()
    }

    /// Solved() worked in place, with nothing made: the matrix (its first count rows of count) and the values eliminated where they stand — neither of any use after — and the x put into solution, its first count places; filled a place per column to work in. What SinkStepper's solve together asks thousands of times a bake, on matrices it fills afresh each time.
    pub fn solve(
        m: &mut [f64],
        v: &mut [f64],
        count: i32,
        filled: &mut [i32],
        solution: &mut [f64],
    ) {
        todo!()
    }

    /// The largest of the values whatever its sign, 0 for none: how far a system's surpluses stand from solved.
    pub fn largest(values: &[f64]) -> f64 {
        todo!()
    }

    /// Largest() of the first count of the values.
    pub fn largest_count(values: &[f64], count: i32) -> f64 {
        todo!()
    }
}
