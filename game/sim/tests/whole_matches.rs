//! The three whole-match goldens: matches of bots on sinking ships, once held to the C#'s
//! transcripts and digests (DeterminismTests.GoldenForEveryPlatform, BattleRoyaleDigestsTests,
//! SurvivalTranscriptTests). What the bots decide is ours now (ADR 0059): they are held to
//! `tests/ours/`, and `REWRITE_OURS=1` writes them anew.

mod common;

use common::check_ours;
use common::whole_matches;

/// C#'s DeterminismTests.GoldenForEveryPlatform.
#[test]
fn golden_for_every_platform() {
    let (runner, text) = whole_matches::golden_1701_8();
    check_ours("golden_1701_8", &text);
    assert!(runner.is_over(), "the golden match ends");
}

/// C#'s BattleRoyaleDigestsTests.BattleRoyaleDigestsAreUnchanged, its matches played for
/// survival.
#[test]
fn fast_hit_digests_are_unchanged() {
    check_ours("fast_hit_digests", &whole_matches::fast_hit_digests());
}

/// C#'s SurvivalTranscriptTests: who was in at the plunge, and the transcript for this
/// platform — no longer saying its goal first: there is only the one.
#[test]
fn the_survival_transcript() {
    let told = whole_matches::survival_1_8();
    let lines: Vec<&str> = told.split('\n').collect();
    assert!(lines[0].starts_with("hit "), "it says its hit first");
    let plunge = lines
        .iter()
        .filter(|line| line.contains("at the plunge"))
        .count();
    assert_eq!(plunge, 1, "and how many seats were in at the plunge");
    let outs = lines
        .iter()
        .filter(|line| line.contains(" seat ") && line.contains(" out · "))
        .count();
    assert_eq!(outs, 8, "every seat goes out with its place");
    check_ours("survival_1_8", &told);
}
