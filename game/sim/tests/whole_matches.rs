//! The three whole-match goldens, the port's acceptance test: matches of bots on sinking
//! ships, held to the C#'s transcripts and digests (DeterminismTests.GoldenForEveryPlatform,
//! BattleRoyaleDigestsTests, SurvivalTranscriptTests).

mod common;

use common::check_golden;
use common::whole_matches;

/// C#'s DeterminismTests.GoldenForEveryPlatform.
#[test]
#[ignore = "needs Faces (P3b): BotFloors::new builds one"]
fn golden_for_every_platform() {
    let (runner, text) = whole_matches::golden_1701_8();
    check_golden("golden_1701_8", &text);
    assert!(runner.is_over(), "the golden match ends");
}

/// C#'s BattleRoyaleDigestsTests.BattleRoyaleDigestsAreUnchanged.
#[test]
#[ignore = "needs Faces (P3b): BotFloors::new builds one"]
fn battle_royale_digests_are_unchanged() {
    check_golden("battle_royale", &whole_matches::battle_royale());
}

/// C#'s SurvivalTranscriptTests: its goal said first, who was in at the plunge, and the
/// transcript for this platform.
#[test]
#[ignore = "needs Faces (P3b): BotFloors::new builds one"]
fn the_survival_transcript() {
    let told = whole_matches::survival_1_8();
    let lines: Vec<&str> = told.split('\n').collect();
    assert_eq!(lines[0], "goal survival", "it says its goal first");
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
