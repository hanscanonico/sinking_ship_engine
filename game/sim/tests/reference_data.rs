//! The frozen reference data (ADR 0117) must match `data/` but for what it reworked or dropped.

use std::path::{Path, PathBuf};

use crate::common;

/// Wounds from causes (ADR 0146), rooms that burst (0311), a twelfth bonus (0341), paces (0101).
const REWORKED: [&str; 30] = [
    "bonuses/steady.json",
    "bonuses/undertow.json",
    "bots/easy.json",
    "bots/hard.json",
    "bots/normal.json",
    "match/replay.json",
    "physics/sea.json",
    "rules/bonuses.json",
    "rules/brawl.json",
    "rules/sink_pacing.json",
    "ships/barque.json",
    "ships/ferry.json",
    "ships/freighter.json",
    "ships/steamer.json",
    "ships/titanic.json",
    "ships/trawler.json",
    "ships/tug.json",
    "sinking/barque_coast.json",
    "sinking/barque_open_sea.json",
    "sinking/ferry_coast.json",
    "sinking/ferry_open_sea.json",
    "sinking/freighter_coast.json",
    "sinking/freighter_open_sea.json",
    "sinking/steamer_coast.json",
    "sinking/steamer_open_sea.json",
    "sinking/titanic_open_sea.json",
    "sinking/trawler_coast.json",
    "sinking/trawler_open_sea.json",
    "sinking/tug_coast.json",
    "sinking/tug_open_sea.json",
];

/// Kept in the reference for its goldens (ADR 0122).
const DROPPED: [&str; 2] = [
    "ships/small_titanic.json",
    "sinking/small_titanic_open_sea.json",
];

/// Read by no sim golden, so the game's own (online play: ADR 0118).
const UNREAD: [&str; 2] = ["net/", "locale/"];

fn files(root: &Path) -> Vec<String> {
    fn walk(root: &Path, at: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(at).unwrap_or_else(|e| panic!("{}: {e}", at.display())) {
            let path: PathBuf = entry.expect("an entry").path();
            if path.is_dir() {
                walk(root, &path, found);
            } else {
                let relative = path.strip_prefix(root).expect("under the root");
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut found = Vec::new();
    walk(root, root, &mut found);
    found.sort();
    found
}

#[test]
fn the_reference_is_the_games_data_but_her_reworked_ships() {
    let reference = common::reference_root();
    let game = common::manifest_dir().join("../../data");
    let held = files(&reference);
    assert!(held.len() > 40, "the reference's files");
    for file in held
        .iter()
        .filter(|file| !UNREAD.iter().any(|unread| file.starts_with(unread)))
    {
        let theirs = std::fs::read(reference.join(file)).expect("a reference file");
        if DROPPED.contains(&file.as_str()) {
            assert!(
                !game.join(file).exists(),
                "{file}: listed as dropped, yet the game's"
            );
            continue;
        }
        let ours = std::fs::read(game.join(file))
            .unwrap_or_else(|e| panic!("{file}: the game has no such file ({e})"));
        if REWORKED.contains(&file.as_str()) {
            assert_ne!(
                theirs, ours,
                "{file}: listed as reworked, yet the reference's"
            );
        } else {
            assert_eq!(
                theirs, ours,
                "{file}: the game's differs from the reference's; the goldens no longer hold \
                 it (ADR 0117)"
            );
        }
    }
}

#[test]
fn on_reference_reads_the_reference_and_then_the_game_again() {
    let game = common::data_root();
    assert_eq!(
        common::on_reference(common::data_root),
        common::reference_root()
    );
    assert_eq!(common::data_root(), game);
}
