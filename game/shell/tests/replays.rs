//! The replays kept and listed (the Unity game's ReplayTests for ReplayStore and
//! ReplaysMenu), and the command line (MatchArguments, as LanguageTests, DuskTests and
//! CellOverlayTests read it).

use std::path::PathBuf;
use std::sync::Arc;

use shell::match_arguments::{MatchArguments, ObserverSide};
use shell::replays::{self, ReplayStore, ReplaysAction, ReplaysChoice, ReplaysMenu, Stamp};
use shell::Language;
use sim::match_args::RunMatch;
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::replay_listing::ReplayListing;
use sim::replay_rules::ReplayRules;
use sim::replay_timeline::ReplayTimeline;

const PLAYED: i32 = 120;

/// The build the tests record by: the version alone.
const BUILD: &str = env!("CARGO_PKG_VERSION");

fn rules() -> Arc<MatchRules> {
    Arc::new(
        MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the match rules"),
    )
}

/// A bots' match of the data's ship on a seed, watched, played so many ticks.
fn played(rules: &Arc<MatchRules>, seed: &str) -> (MatchChoices, MatchRunner) {
    let mut chosen = MatchChoices::new().with_seed(seed);
    chosen.watch = true;
    let config = chosen.config(rules, None).expect("a match");
    let mut runner = RunMatch::bots_only(&config);
    runner.run(PLAYED);
    (chosen, runner)
}

/// A folder of its own in the temp folder, gone when dropped.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new(tag: &str) -> TempFolder {
        let path = std::env::temp_dir().join(format!("shell_replays_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        TempFolder(path)
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const NOON: Stamp = Stamp {
    year: 2026,
    month: 12,
    day: 6,
    hour: 12,
    minute: 0,
    second: 0,
};

#[test]
fn a_match_is_kept_and_plays_back_to_the_same_snapshot() {
    let rules = rules();
    let (chosen, runner) = played(&rules, "1701");
    let mut recorded = ReplayStore::record(&chosen, &runner, &rules, 1_765_022_400, BUILD);
    assert!(
        recorded.playable(&rules),
        "{}",
        ReplayListing::reason(Some(&mut recorded), &rules)
    );
    let folder = TempFolder::new("kept");
    let store = ReplayStore::new(&folder.0);
    let path = store.save(&recorded, 20, NOON).expect("written");
    assert!(path.exists());
    assert_eq!(store.list(), std::slice::from_ref(&path));
    assert!(path
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("2026-12-06_12-00-00_"));

    let mut read = store.load(&path).expect("read back");
    assert_eq!(read.match_seed, 1701);
    let config = read.config(&rules).expect("its match");
    let replay_rules =
        Arc::new(ReplayRules::load_default(&rules.data_root).expect("the replay rules"));
    let mut timeline = ReplayTimeline::new(&read, replay_rules, config);
    while !timeline.at_end() {
        timeline.step();
    }
    assert_eq!(
        timeline.tick(),
        runner.tick(),
        "played to where the match stood"
    );
    assert_eq!(
        timeline.runner().digest.hex(),
        runner.digest.hex(),
        "the same match, tick for tick"
    );

    let lang = Language::english();
    let menu = ReplaysMenu::list(&lang, &store, &rules, 20, 0);
    assert_eq!(menu.rows.len(), 1);
    let row = &menu.rows[0];
    assert!(row.watchable);
    assert!(
        row.head.contains("8 seats") || row.head.contains(" seats"),
        "{}",
        row.head
    );
    assert!(row.head.ends_with("Left unfinished"), "{}", row.head);
    assert!(row.sub.contains("Seed 1701"), "{}", row.sub);
    assert_eq!(
        menu.choose(&store, ReplaysChoice::Watch(0)),
        Some(ReplaysAction::Watch(path.clone()))
    );
    assert_eq!(
        menu.choose(&store, ReplaysChoice::Delete(0)),
        Some(ReplaysAction::Relist)
    );
    assert!(store.list().is_empty());
    assert_eq!(
        menu.choose(&store, ReplaysChoice::Back),
        Some(ReplaysAction::Close)
    );
}

#[test]
fn the_store_keeps_the_newest_so_many_and_forgets_what_is_no_replay() {
    let rules = rules();
    let (chosen, runner) = played(&rules, "7");
    let recorded = ReplayStore::record(&chosen, &runner, &rules, 0, BUILD);
    let folder = TempFolder::new("pruned");
    let store = ReplayStore::new(&folder.0);
    std::fs::create_dir_all(&folder.0).unwrap();
    for old in [
        "2020-01-01_10-00-00_steamer_1",
        "2021-01-01_10-00-00_steamer_2",
        "2022-01-01_10-00-00_steamer_3",
    ] {
        std::fs::write(
            folder.0.join(format!("{old}{}", replays::EXTENSION)),
            recorded.to_bytes(),
        )
        .unwrap();
    }
    let saved = store.save(&recorded, 2, NOON).unwrap();
    let kept = store.list();
    assert_eq!(kept.len(), 2, "pruned to the newest two");
    assert_eq!(kept[0], saved, "newest first");
    assert!(kept[1]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("2022-"));

    let junk = folder.0.join(format!(
        "2023-01-01_10-00-00_steamer_4{}",
        replays::EXTENSION
    ));
    std::fs::write(&junk, [1u8, 2, 3]).unwrap();
    assert!(store.load(&junk).is_none(), "bytes that are no replay");
    let lang = Language::english();
    let menu = ReplaysMenu::list(&lang, &store, &rules, 2, 0);
    let listed = menu
        .rows
        .iter()
        .find(|row| row.path == junk)
        .expect("listed");
    assert!(!listed.watchable, "listed with a reason");
    assert_eq!(listed.sub, ReplayListing::UNREADABLE);
    assert!(store.delete(&junk));
    assert!(!store.list().contains(&junk));
    assert!(
        ReplayStore::new(folder.0.join("none")).list().is_empty(),
        "no folder, nothing kept"
    );
}

#[test]
fn a_replay_says_who_won_and_when() {
    let en = Language::english();
    assert_eq!(replays::winner(&en, 0, true, false), "You won");
    assert_eq!(replays::winner(&en, 0, true, true), "Bot 1 won");
    assert_eq!(replays::winner(&en, -1, false, false), "Left unfinished");
    assert_eq!(replays::winner(&en, -1, true, false), "The sea won");
    let fr = Language::load("fr", &PathBuf::from(bots::data_root()));
    assert_eq!(replays::winner(&fr, 2, true, false), "Bot 2 a gagné");
    assert!(replays::when(&en, Stamp::of_unix(0, 0)).contains("1970"));
    assert_eq!(
        replays::when(&en, Stamp::of_unix(1_765_022_400, 0)),
        "6 Dec 2025, 12:00"
    );
    assert_eq!(
        replays::when(&fr, Stamp::of_unix(1_765_022_400, 3600)),
        "6 déc. 2025, 13:00"
    );
}

#[test]
fn the_command_line_is_read_as_the_game_reads_it() {
    let parsed = MatchArguments::parse(&[
        "game.exe",
        "--language=fr",
        "--time=dusk",
        "--seed=7",
        "--seats=4",
        "--watch",
    ]);
    assert_eq!(parsed.language, "fr");
    assert_eq!(parsed.time, "dusk");
    assert_eq!(parsed.choices.seed_text, "7");
    assert_eq!(parsed.choices.seats, 4);
    assert!(parsed.choices.watch, "a flag alone is on");
    assert!(parsed.has("--seed") && !parsed.has("--ship"));
    let none = MatchArguments::parse(&["game.exe"]);
    assert_eq!(none.language, "");
    assert_eq!(none.time, "");
    assert_eq!(none.start_at, 1);
    assert_eq!(none.bench, -1.0);
    assert!(MatchArguments::parse(&["game.exe", "--observer", "--observer-cells"]).observer_cells);
    assert!(!MatchArguments::parse(&["game.exe", "--observer"]).observer_cells);
    let port = MatchArguments::parse(&["--observer-side=Port", "--fast=0", "--late=x"]);
    assert_eq!(port.observer_side, ObserverSide::Port);
    assert!(!port.choices.fast, "=0 is off");
    assert_eq!(
        port.late, 0.0,
        "a number that is none reads 0, as C#'s TryParse"
    );
    let wrong = MatchArguments::parse(&["--observer-side=aft", "--time=noon"]);
    assert_eq!(wrong.observer_side, ObserverSide::Starboard);
    assert_eq!(wrong.warnings.len(), 2);
}
