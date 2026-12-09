//! The harness of the three whole-match goldens, the port's acceptance test (C#'s
//! DeterminismTests' golden transcript, BattleRoyaleDigestsTests and SurvivalTranscriptTests):
//! each works out the text its golden holds (`tests/golden/NAME.txt`). Every match is played for
//! survival since the battle royale went (ADR 0056): golden_1701_8 and fast_hit_digests were
//! taken again then, and are the sim's own, no longer the C#'s. They play every seat a
//! bot, so the tests that hold them — `common::check_golden(NAME, &text())` — are written once
//! P5's bots are ported: `tests/whole_matches.rs`.

use super::matches;
use sim::data::data_files::DataFiles;
use sim::data::sinking_loaders::SinkingLoaders;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::sink_scenario::SinkScenario;
use sim::sinking::iceberg_hit::IcebergHit;
use sim::ticks::Ticks;
use std::sync::Arc;

/// `make match`'s STOP (MatchArgs): no match is capped, the tool stops one still on.
pub const MAX_TICKS: i32 = 900 * Ticks::RATE;

/// The test fixtures' folder (C#'s `TestData.FixtureRoot`).
pub fn fixture_root() -> String {
    super::manifest_dir()
        .join("tests/fixtures")
        .to_string_lossy()
        .into_owned()
}

/// A fixture hit (tests/fixtures/sinking/hits/NAME.json), loaded anew (C#'s `TestData.Hit`).
pub fn hit(name: &str) -> IcebergHit {
    let file = format!("sinking/hits/{name}.json");
    let value = DataFiles::new(fixture_root())
        .file(&file)
        .expect("a fixture hit");
    SinkingLoaders::read_iceberg_hit(&value, &file).expect("a fixture hit")
}

/// The golden match's config: seed 1701 with eight seats (C#'s DeterminismTests.DefaultConfig).
pub fn golden_config() -> Arc<MatchConfig> {
    Arc::new(MatchConfig::from_rules(
        &matches::match_rules("default"),
        1701,
        8,
        "",
        None,
    ))
}

/// golden_1701_8: the golden match, every seat a bot, played to its end or MAX_TICKS — what
/// `make match SEED=1701` prints (C#'s DeterminismTests.Play(MaxTicks)), the runner beside.
pub fn golden_1701_8() -> (MatchRunner, String) {
    let mut runner = RunMatch::bots_only(&golden_config());
    let text = RunMatch::transcript(&mut runner, MAX_TICKS, None, None);
    (runner, text)
}

/// fast_hit_digests: three eight-seat matches on the fast fixture hit, each stopped at its time,
/// as "seed stop digest" lines (C#'s BattleRoyaleDigestsTests).
pub fn fast_hit_digests() -> String {
    const SEATS: i32 = 8;
    let matches_played: [(i64, f64); 3] = [(1, 120.0), (2, 30.0), (3, 30.0)];
    let mut played = Vec::new();
    for (seed, stop) in matches_played {
        let mut config =
            MatchConfig::from_rules(&matches::match_rules("default"), seed, SEATS, "", None);
        let mut struck: SinkScenario = (*config.scenario.copy()).clone();
        struck.explicit_hit = Some(Arc::new(hit("fast")));
        config.scenario = Arc::new(struck);
        let mut runner = RunMatch::bots_only(&Arc::new(config));
        runner.run(Ticks::from_seconds(stop));
        played.push(format!("{seed} {} {}", stop as i32, runner.digest.hex()));
    }

    played.join("\n") + "\n"
}

/// survival_1_8: seed 1, the fast fixture hit, on the fast clock (C#'s SurvivalTranscriptTests).
pub fn survival_1_8() -> String {
    let mut args = MatchArgs::parse(&["--seed=1", "--hit=fast", "--fast"]);
    args.choices.fixtures = fixture_root();
    let mut chosen = RunMatch::choices(&args);
    let config = chosen
        .config(&matches::match_rules("default"), None)
        .expect("the survival match");
    RunMatch::transcript(&mut RunMatch::bots_only(&config), MAX_TICKS, None, None)
}
