//! The reference's data, frozen in `tests/fixtures/reference` (ADR 0117), is the game's but for
//! the ships the game reworked or dropped: the goldens of `tests/golden/` read it, so a change
//! to any other file of `data/` still shows in them.

use std::path::{Path, PathBuf};

use crate::common;

/// The ships whose layout the game changed from the reference's (ADR 0117).
const REWORKED: [&str; 4] = [
    "ships/barque.json",
    "ships/freighter.json",
    "ships/steamer.json",
    "ships/trawler.json",
];

/// The ships the game dropped from her fleet, kept in the reference for its goldens (ADR 0122).
const DROPPED: [&str; 2] = [
    "ships/small_titanic.json",
    "sinking/small_titanic_open_sea.json",
];

/// What no golden of the sim reads, so the game's own: the online play's rules (ADR 0118) and
/// the translations.
const UNREAD: [&str; 2] = ["net/", "locale/"];

/// Every file under a folder, by its path from there with `/`, in order.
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
