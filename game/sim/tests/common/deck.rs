//! What the deck's tests share (P3): the C# tests' `GoldenText`, reading what a
//! tools/godot_goldens script printed, and the parts of `TestData` that load a ship and her
//! surfaces from the data.

use std::sync::Arc;

use sim::data::{DataFiles, ShipLoaders};
use sim::{BrawlRules, IndexRules, PropKinds, ShipLayout, Surfaces};

use super::data_root;

/// The data folder, as the loaders take it.
pub fn root() -> String {
    data_root().to_string_lossy().into_owned()
}

/// TestData.Rules: the brawl's rules as the data has them, loaded anew.
pub fn rules() -> BrawlRules {
    BrawlRules::load_default(&root()).expect("the brawl's rules")
}

/// TestData.Grid: the spatial indexes' cells as the data has them.
pub fn grid() -> Arc<IndexRules> {
    Arc::new(IndexRules::load_default(&root()).expect("the grid"))
}

/// TestData.Layout: a ship's layout, whole and loaded anew, her props handed the data's kinds.
pub fn layout(name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(&root()).expect("the kinds"));
    let relative = format!("ships/{name}.json");
    let value = DataFiles::new(root()).file(&relative).expect(&relative);
    let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// TestData.Surfaces: a ship's Surfaces over a layout, on the data's grid.
pub fn surfaces(layout: &Arc<ShipLayout>) -> Surfaces {
    Surfaces::new(Arc::clone(layout), Some(grid()), None)
}

/// GoldenText.Words: a line's words, a space apart.
pub fn words(line: &str) -> Vec<&str> {
    line.split(' ').collect()
}

/// GoldenText.Number: a number as its 64 bits in sixteen hexadecimal digits.
pub fn number(word: &str) -> f64 {
    assert_eq!(
        word.len(),
        16,
        "a number is its 64 bits, sixteen hexadecimal digits: {word}"
    );
    f64::from_bits(u64::from_str_radix(word, 16).expect(word))
}

/// GoldenText.Numbers: so many numbers of a line's words, from one on.
pub fn numbers(words: &[&str], from: usize, count: usize) -> Vec<f64> {
    words[from..from + count]
        .iter()
        .map(|word| number(word))
        .collect()
}

/// A number printed as the 32 bits a Godot vector holds it as.
pub fn single(word: &str) -> f64 {
    assert_eq!(word.len(), 8, "{word}");
    f32::from_bits(u32::from_str_radix(word, 16).expect(word)) as f64
}

/// GoldenText.Same: the same 64-bit float to the last bit, or both not a number.
pub fn same(actual: f64, expected: f64, what: &str) {
    if expected.is_nan() || actual.is_nan() {
        assert!(
            actual.is_nan() && expected.is_nan(),
            "{what}: {actual}, not {expected}"
        );
        return;
    }

    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{what}: {actual:?}, not {expected:?}"
    );
}

/// GoldenText.Same, for numbers in order.
pub fn same_all(actual: &[f64], expected: &[f64], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}");
    for (index, (a, e)) in actual.iter().zip(expected).enumerate() {
        same(*a, *e, &format!("{what} [{index}]"));
    }
}

/// GoldenText.Near: within a share of the expected number's size, and of the scale given at
/// the least — what a difference of a 32-bit float's last digit in the inputs leaves.
pub fn near(actual: f64, expected: f64, share: f64, scale: f64, what: &str) {
    if expected.is_infinite() || expected.is_nan() {
        same(actual, expected, what);
        return;
    }

    let within = share * expected.abs().max(scale);
    assert!(
        (actual - expected).abs() <= within,
        "{what}: {actual:?}, not {expected:?} within {within:?}"
    );
}
