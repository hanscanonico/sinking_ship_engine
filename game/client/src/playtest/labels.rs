//! The words on screen, and which of them a script presses.

use std::fmt::Write as _;

/// From a word's start, any case: "play" is not in "Replays".
pub(super) fn matches_words(label: &str, words: &str) -> bool {
    let label = label.to_lowercase();
    let want = words.trim().to_lowercase();
    !want.is_empty()
        && label.match_indices(&want).any(|(i, _)| {
            label[..i]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric())
        })
}

/// A pressable label of exactly those words, else a pressable one holding them, else any.
pub(super) fn find_label(labels: &[(String, (f64, f64), bool)], words: &str) -> Option<(f64, f64)> {
    let want = words.trim().to_lowercase();
    let exact = |l: &&(String, (f64, f64), bool)| l.0.to_lowercase() == want;
    let holds = |l: &&(String, (f64, f64), bool)| matches_words(&l.0, words);
    labels
        .iter()
        .filter(|l| l.2)
        .find(exact)
        .or_else(|| labels.iter().filter(|l| l.2).find(holds))
        .or_else(|| labels.iter().find(exact))
        .map(|l| l.1)
}
