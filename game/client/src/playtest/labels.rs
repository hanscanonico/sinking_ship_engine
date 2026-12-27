//! The words on screen: where each is pressed (fractions of the window), whether it may be.

pub type Label = (String, (f64, f64), bool);

/// From a word's start, any case: "play" is not in "Replays".
fn matches_words(label: &str, words: &str) -> bool {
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
pub(super) fn find_label(labels: &[Label], words: &str) -> Option<(f64, f64)> {
    let want = words.trim().to_lowercase();
    let exact = |l: &&Label| l.0.to_lowercase() == want;
    let holds = |l: &&Label| matches_words(&l.0, words);
    labels
        .iter()
        .filter(|l| l.2)
        .find(exact)
        .or_else(|| labels.iter().filter(|l| l.2).find(holds))
        .or_else(|| labels.iter().find(exact))
        .map(|l| l.1)
}

pub(super) fn on_screen(labels: &[Label], words: &str) -> bool {
    find_label(labels, words).is_some() || labels.iter().any(|l| matches_words(&l.0, words))
}

/// The pressable ones' words, for a press that found none.
pub(super) fn pressable(labels: &[Label]) -> String {
    let words: Vec<_> = labels.iter().filter(|l| l.2).map(|l| &*l.0).collect();
    words.join(" | ")
}

pub(super) fn all_placed(labels: &[Label]) -> String {
    let placed = |(words, (x, y), press): &Label| {
        let press = if *press { " [press]" } else { "" };
        format!("{words} ({x:.3}, {y:.3}){press}")
    };
    labels.iter().map(placed).collect::<Vec<_>>().join(" | ")
}
