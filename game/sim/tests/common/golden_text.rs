//! C#'s `GoldenText`: reads what a tools/godot_goldens script printed.

use std::path::Path;

use super::manifest_dir;
use sim::sim_math::SimMath;

/// A C# `*Goldens.cs` table moved by `tools/cs_goldens.py`.
pub fn lines(golden: &str) -> Vec<String> {
    let path = manifest_dir()
        .join("tests/golden")
        .join(format!("{golden}.txt"));
    read_lines(&path)
}

fn read_lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .lines()
        .map(str::to_string)
        .collect()
}

pub fn words(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

/// Its 64 bits in sixteen hexadecimal digits.
pub fn number(word: &str) -> f64 {
    assert_eq!(
        word.len(),
        16,
        "a number is its 64 bits, sixteen hexadecimal digits: {word}"
    );
    f64::from_bits(u64::from_str_radix(word, 16).unwrap())
}

/// The 32 bits a Godot vector holds.
pub fn single(word: &str) -> f64 {
    assert_eq!(word.len(), 8, "{word}");
    f32::from_bits(u32::from_str_radix(word, 16).expect(word)) as f64
}

pub fn numbers(words: &[&str], from: usize, count: usize) -> Vec<f64> {
    (0..count)
        .map(|index| number(words[from + index]))
        .collect()
}

/// To the last bit, or both NaN.
pub fn same(actual: f64, expected: f64, what: &str) {
    if expected.is_nan() || actual.is_nan() {
        assert!(
            actual.is_nan() && expected.is_nan(),
            "{what}: {actual:?}, not {expected:?}"
        );
        return;
    }

    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{what}: {actual:?}, not {expected:?}"
    );
}

pub fn same_all(actual: &[f64], expected: &[f64], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}");
    for (index, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        same(a, e, &format!("{what} [{index}]"));
    }
}

/// What a 32-bit float's last digit off in the inputs leaves, of `scale` at least.
pub fn near(actual: f64, expected: f64, share: f64, scale: f64, what: &str) {
    if expected.is_infinite() || expected.is_nan() {
        same(actual, expected, what);
        return;
    }

    let within = share * SimMath::max(expected.abs(), scale);
    assert!(
        (actual - expected).abs() <= within,
        "{what}: {actual:?}, not {expected:?} within {within:?}"
    );
}

pub fn near_all(actual: &[f64], expected: &[f64], share: f64, scale: f64, what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}");
    for (index, (&a, &e)) in actual.iter().zip(expected).enumerate() {
        near(a, e, share, scale, &format!("{what} [{index}]"));
    }
}
