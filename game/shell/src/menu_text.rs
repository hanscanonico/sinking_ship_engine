//! What the menu says and keeps (the Unity game's MenuText; the Godot game's MainMenu): a
//! ship's or a tier's name as its list shows it, the seat counts a ship takes, what the
//! seed field keeps of what is typed, and the build's version for its corner.

use crate::language::Language;

/// The most digits the seed field takes: every such number is a seed (MatchChoices).
pub const SEED_DIGITS: usize = 18;

/// A name out of the data as a list shows it: in words, each first letter up ("Small Titanic"), or translated ("Petit Titanic").
pub fn shown(lang: &Language, named: &str) -> String {
    lang.titled(named)
}

/// The seat counts a ship takes, fewest first.
pub fn seat_counts(least: i32, most: i32) -> Vec<i32> {
    (least..=most).collect()
}

/// What the seed field keeps of a text typed or pasted: its digits, [`SEED_DIGITS`] at the most; blank for a seed still to be drawn.
pub fn seed_typed(text: &str) -> String {
    text.chars()
        .filter(|letter| letter.is_ascii_digit())
        .take(SEED_DIGITS)
        .collect()
}

/// The build's version as the menu's corner shows it: "v" and the version, or "dev" for a build that sets none.
pub fn version(version: &str) -> String {
    let trimmed = version.trim();
    if trimmed.is_empty() {
        "dev".to_string()
    } else {
        format!("v{trimmed}")
    }
}

/// The fold's line: a plus while folded, a minus while open.
pub fn fold(lang: &Language, open: bool) -> String {
    format!(
        "{}{}",
        if open { "− " } else { "+ " },
        lang.t("Custom match")
    )
}
