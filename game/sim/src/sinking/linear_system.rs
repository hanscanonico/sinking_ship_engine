//! A square system of linear equations solved (SinkStepper's solve together): row by row in a
//! fixed order, so the same system gives the same answer to the last bit (D4). Only +, −, ×, ÷
//! on 64-bit floats run here (R21).
//!
//! Ported from the C# `Sinking/LinearSystem.cs`.

use crate::SimMath;

/// A square system of linear equations solved (SinkStepper's solve together): row by row in a fixed order, so the same system gives the same answer to the last bit (D4). Only +, −, ×, ÷ on 64-bit floats run here (R21).
pub struct LinearSystem;

impl LinearSystem {
    /// The x for which the matrix (rows of count) times x is the values: Gauss's elimination, the largest pivot first. A row is taken from another only where the pivot's row is not 0, and only from a row whose own entry under the pivot is not 0: taking factor × 0 leaves every number as it was — none is ever -0, the slopes starting at +0 and a difference that comes to 0 being +0 — and a factor of 0 takes nothing. Where the factor is not finite, or the pivot is not a number (so every factor is not, 0 over it too), the whole row is taken as it stands.
    pub fn solved(matrix: &[f64], values: &[f64], count: i32) -> Vec<f64> {
        let mut x = vec![0.0; count as usize];
        let mut filled = vec![0; count as usize];
        Self::solve(
            &mut matrix.to_vec(),
            &mut values.to_vec(),
            count,
            &mut filled,
            &mut x,
        );
        x
    }

    /// Solved() worked in place, with nothing made: the matrix (its first count rows of count) and the values eliminated where they stand — neither of any use after — and the x put into solution, its first count places; filled a place per column to work in. What SinkStepper's solve together asks thousands of times a bake, on matrices it fills afresh each time.
    pub fn solve(
        m: &mut [f64],
        v: &mut [f64],
        count: i32,
        filled: &mut [i32],
        solution: &mut [f64],
    ) {
        let count = count as usize;
        for column in 0..count {
            let mut pivot = column;
            for row in column + 1..count {
                if SimMath::abs(m[(row * count) + column])
                    > SimMath::abs(m[(pivot * count) + column])
                {
                    pivot = row;
                }
            }

            if pivot != column {
                for at in 0..count {
                    m.swap((column * count) + at, (pivot * count) + at);
                }

                v.swap(column, pivot);
            }

            let lead = m[(column * count) + column];
            if lead == 0.0 {
                continue;
            }

            // Over a pivot not a number, 0 is no factor of 0: every row is taken whole.
            let known = !lead.is_nan();
            let from = column * count;
            let mut filled_count = 0;
            for at in column..count {
                if m[from + at] != 0.0 {
                    filled[filled_count] = at as i32;
                    filled_count += 1;
                }
            }

            for row in column + 1..count {
                let to = row * count;
                if known && m[to + column] == 0.0 {
                    continue;
                }

                let factor = m[to + column] / lead;
                if factor == 0.0 {
                    continue;
                }

                if !factor.is_nan() && !factor.is_infinite() {
                    for &at in &filled[..filled_count] {
                        let at = at as usize;
                        m[to + at] -= factor * m[from + at];
                    }
                } else {
                    for at in column..count {
                        m[to + at] -= factor * m[from + at];
                    }
                }

                v[row] -= factor * v[column];
            }
        }

        for row in (0..count).rev() {
            let mut sum = v[row];
            for at in row + 1..count {
                sum -= m[(row * count) + at] * solution[at];
            }

            let lead = m[(row * count) + row];
            solution[row] = if lead != 0.0 { sum / lead } else { 0.0 };
        }
    }

    /// The largest of the values whatever its sign, 0 for none: how far a system's surpluses stand from solved.
    pub fn largest(values: &[f64]) -> f64 {
        Self::largest_count(values, values.len() as i32)
    }

    /// Largest() of the first count of the values.
    pub fn largest_count(values: &[f64], count: i32) -> f64 {
        let mut most = 0.0;
        for &value in &values[..count as usize] {
            most = SimMath::max(most, SimMath::abs(value));
        }

        most
    }
}
