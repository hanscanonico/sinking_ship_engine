//! What the menu says and keeps (the Unity game's MenuText; the Godot game's MainMenu).

use crate::language::Language;

/// Every number of this many digits is a seed (MatchChoices).
pub const SEED_DIGITS: usize = 18;

/// In words, each first letter up ("Flat Deck"), or translated ("Cargo").
pub fn shown(lang: &Language, named: &str) -> String {
    lang.titled(named)
}

pub fn seat_counts(least: i32, most: i32) -> Vec<i32> {
    (least..=most).collect()
}

/// Its digits, [`SEED_DIGITS`] at the most; blank for a seed still to be drawn.
pub fn seed_typed(text: &str) -> String {
    text.chars()
        .filter(|letter| letter.is_ascii_digit())
        .take(SEED_DIGITS)
        .collect()
}

/// "dev" for a build that sets no version.
pub fn version(version: &str) -> String {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        "dev".to_string()
    } else {
        format!("v{trimmed}")
    }
}

pub fn fold(lang: &Language, open: bool) -> String {
    format!(
        "{}{}",
        if open { "− " } else { "+ " },
        lang.t("Custom match")
    )
}
