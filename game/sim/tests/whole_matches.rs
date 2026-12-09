//! The three whole-match goldens, the port's acceptance test: matches of bots on sinking
//! ships, held to the C#'s transcripts and digests (DeterminismTests.GoldenForEveryPlatform,
//! BattleRoyaleDigestsTests, SurvivalTranscriptTests) until the battle royale went (ADR 0056);
//! since, every match is played for survival, and the first two goldens are the sim's own.

mod common;

use common::check_golden;
use common::whole_matches;

/// C#'s DeterminismTests.GoldenForEveryPlatform.
#[test]
fn golden_for_every_platform() {
    let (runner, text) = whole_matches::golden_1701_8();
    check_golden("golden_1701_8", &text);
    assert!(runner.is_over(), "the golden match ends");
}

/// C#'s BattleRoyaleDigestsTests.BattleRoyaleDigestsAreUnchanged, its matches played for
/// survival.
#[test]
fn fast_hit_digests_are_unchanged() {
    check_golden("fast_hit_digests", &whole_matches::fast_hit_digests());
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
    check_golden("survival_1_8", &told);
}
