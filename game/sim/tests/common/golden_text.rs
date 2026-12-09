//! C#'s `GoldenText`: reads what a tools/godot_goldens script printed — words and numbers a
//! space apart, a number as its 64 bits in sixteen hexadecimal digits — and holds numbers to
//! it, to the bit or within a share.

use std::path::Path;

use super::manifest_dir;
use sim::sim_math::SimMath;

/// The lines of `tests/golden/NAME.txt` (a C# `*Goldens.cs` table moved by
/// `tools/cs_goldens.py`).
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

/// A line's words, a space apart.
pub fn words(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

/// A number as its 64 bits in sixteen hexadecimal digits.
pub fn number(word: &str) -> f64 {
    assert_eq!(
        word.len(),
        16,
        "a number is its 64 bits, sixteen hexadecimal digits: {word}"
    );
    f64::from_bits(u64::from_str_radix(word, 16).unwrap())
}

/// A number printed as the 32 bits a Godot vector holds it as.
pub fn single(word: &str) -> f64 {
    assert_eq!(word.len(), 8, "{word}");
    f32::from_bits(u32::from_str_radix(word, 16).expect(word)) as f64
}

/// So many numbers of a line's words, from one on.
pub fn numbers(words: &[&str], from: usize, count: usize) -> Vec<f64> {
    (0..count)
        .map(|index| number(words[from + index]))
        .collect()
}

/// The same 64-bit float to the last bit, or both not a number.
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

/// Within a share of the expected number's size, and of the scale given at the least: what a
/// difference of a 32-bit float's last digit in the inputs leaves.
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
