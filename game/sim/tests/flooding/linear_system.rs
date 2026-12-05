//! LinearSystemTests and LinearSystemGoldenTests: LinearSystem against the dense elimination it
//! stands in for, to the last bit (D4), and against what the Godot game answers.

use crate::common::golden_text::{self, same, same_all};
use sim::sinking::LinearSystem;
use sim::{SimMath, SimRng};

const SEED: i64 = 31;
const SYSTEMS: i32 = 40;

/// The most cells a solve together holds, and the share of a row's entries that are set.
const LARGEST: i32 = 60;
const FILLED: f64 = 0.1;

#[test]
fn sparse_systems_solve_to_the_dense_answers_bit() {
    let mut rng = SimRng::new(SEED);
    for system in 0..SYSTEMS {
        let count = rng.randi_range(1, LARGEST);
        let matrix = sparse(&mut rng, count, system % 2 == 1);
        let values = values(&mut rng, count);
        let found = LinearSystem::solved(&matrix, &values, count);
        let expected = dense(&matrix, &values, count);
        same_all(&found, &expected, &format!("system {system} of {count}"));
    }
}

#[test]
fn a_factor_not_finite_takes_the_whole_row() {
    // Infinite over infinite: the factor is NaN, and so is factor × 0, as in the dense.
    let inf = f64::INFINITY;
    let matrix = [inf, 1.0, 0.0, inf, 0.0, 2.0, 0.0, 1.0, 1.0];
    let values = [1.0, 2.0, 3.0];
    let found = LinearSystem::solved(&matrix, &values, 3);
    same_all(&found, &dense(&matrix, &values, 3), "a factor not finite");
}

#[test]
fn a_pivot_not_a_number_takes_every_row_whole() {
    // A NaN pivot: 0 over it is NaN, so the dense takes even a row with 0 under it whole.
    let nan = f64::from_bits(0xFFF8000000000000);
    let matrix = [nan, 1.0, 1.0, 0.0, 2.0, 0.0, 0.0, 0.0, 3.0];
    let values = [1.0, 2.0, 3.0];
    let found = LinearSystem::solved(&matrix, &values, 3);
    same_all(&found, &dense(&matrix, &values, 3), "a pivot not a number");
}

#[test]
fn a_small_system_is_solved() {
    let matrix = [2.0, 1.0, 0.0, 1.0, 3.0, 1.0, 0.0, 1.0, 4.0];
    let values = [3.0, 5.0, 5.0];
    let found = LinearSystem::solved(&matrix, &values, 3);
    for value in found {
        assert!((value - 1.0).abs() <= 1e-12, "{value}");
    }
}

#[test]
fn systems_solve_as_godots_to_the_last_bit() {
    let mut solved = 0;
    for line in golden_text::lines("linear_system") {
        let words = golden_text::words(&line);
        assert_eq!(words[0], "solved", "{line}");
        let count: usize = words[1].parse().unwrap();
        let matrix = golden_text::numbers(&words, 2, count * count);
        let values = golden_text::numbers(&words, 2 + (count * count), count);
        let expected = golden_text::numbers(&words, 2 + (count * count) + count, count);
        let largest = golden_text::number(words[2 + (count * count) + (2 * count)]);
        let found = LinearSystem::solved(&matrix, &values, count as i32);
        same_all(&found, &expected, &format!("system {solved} of {count}"));
        same(
            LinearSystem::largest(&found),
            largest,
            &format!("system {solved}: largest"),
        );
        solved += 1;
    }

    assert_eq!(solved, 13, "the lines were read");
}

/// The matrix (rows of count) times x is the values, as SinkStepper solved it before
/// LinearSystem: every row taken from every other, whole.
fn dense(matrix: &[f64], values: &[f64], count: i32) -> Vec<f64> {
    let count = count as usize;
    let mut m = matrix.to_vec();
    let mut v = values.to_vec();
    for column in 0..count {
        let mut pivot = column;
        for row in column + 1..count {
            if SimMath::abs(m[(row * count) + column]) > SimMath::abs(m[(pivot * count) + column]) {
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

        for row in column + 1..count {
            let factor = m[(row * count) + column] / lead;
            if factor == 0.0 {
                continue;
            }

            for at in column..count {
                m[(row * count) + at] -= factor * m[(column * count) + at];
            }

            v[row] -= factor * v[column];
        }
    }

    let mut x = vec![0.0; count];
    for row in (0..count).rev() {
        let mut sum = v[row];
        for at in row + 1..count {
            sum -= m[(row * count) + at] * x[at];
        }

        let lead = m[(row * count) + row];
        x[row] = if lead != 0.0 { sum / lead } else { 0.0 };
    }

    x
}

/// A system of count rows like a solve together's slopes: a strong diagonal, a few entries
/// either side, every other +0 — or with weak its diagonal often 0, so pivots run out and rows
/// swap.
fn sparse(rng: &mut SimRng, count: i32, weak: bool) -> Vec<f64> {
    let count = count as usize;
    let mut matrix = vec![0.0; count * count];
    for row in 0..count {
        for column in 0..count {
            if row != column && rng.randf() < FILLED {
                matrix[(row * count) + column] = rng.randf_range(-50.0, 50.0);
            }
        }

        if !weak || rng.randf() < 0.5 {
            matrix[(row * count) + row] = -rng.randf_range(100.0, 2000.0);
        }
    }

    matrix
}

fn values(rng: &mut SimRng, count: i32) -> Vec<f64> {
    (0..count)
        .map(|_| {
            if rng.randf() < 0.8 {
                rng.randf_range(-1.0, 1.0)
            } else {
                0.0
            }
        })
        .collect()
}
