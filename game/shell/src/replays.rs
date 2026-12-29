//! The replays kept on disk (by date, ship and seed, the oldest pruned) and the menu listing them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::match_transcript::MatchTranscript;
use sim::replay_file::ReplayFile;
use sim::replay_listing::ReplayListing;
use sim::replay_names::ReplayNames;
pub use sim::replay_names::Stamp;

use crate::f;
use crate::language::Language;

pub const EXTENSION: &str = ".replay";

/// Unix seconds by the wall clock: the shell's, never the sim's.
pub fn unix_now() -> i64 {
    shoal_os::time::SystemTime::now()
        .duration_since(shoal_os::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayStore {
    /// The settings folder's `replays`.
    pub folder: PathBuf,
}

impl ReplayStore {
    pub fn new(folder: impl Into<PathBuf>) -> ReplayStore {
        ReplayStore {
            folder: folder.into(),
        }
    }

    /// `build` as the game names itself.
    pub fn record(
        chosen: &MatchChoices,
        runner: &MatchRunner,
        rules: &Arc<MatchRules>,
        unix_seconds: i64,
        build: &str,
    ) -> ReplayFile {
        let mut file = ReplayFile::record(chosen, &runner.input_log, unix_seconds, rules)
            .with_checkpoints(runner, build);
        file.winner = runner.sim.state.winner();
        // Won is ended for the list: what came after the win changes nothing (ADR 0107).
        file.ended = runner.sim.is_decided();
        file
    }

    /// Prunes the oldest past the newest kept; `None` where it could not be written.
    pub fn save(&self, file: &ReplayFile, keep_newest: i32, at: Stamp) -> Option<PathBuf> {
        let name = ReplayNames::file_name(&at, &file.ship, file.match_seed);
        let path = self.folder.join(format!("{name}{EXTENSION}"));
        crate::files::write_whole(&path, &file.to_bytes()).ok()?;
        let listed: Vec<String> = self
            .list()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        for old in ReplayNames::to_prune(&listed, keep_newest) {
            self.delete(Path::new(&old));
        }
        Some(path)
    }

    pub fn load(&self, path: &Path) -> Option<ReplayFile> {
        let bytes = shoal_os::fs::read(path).ok()?;
        ReplayFile::from_bytes(&bytes, "")
    }

    /// Newest first, by name, which starts with the date.
    pub fn list(&self) -> Vec<PathBuf> {
        let Ok(entries) = shoal_os::fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with(EXTENSION))
            })
            .collect();
        found.sort();
        found.reverse();
        found
    }

    pub fn delete(&self, path: &Path) -> bool {
        shoal_os::fs::remove_file(path).is_ok()
    }
}

/// The local seat is "You", the rest bots by their number.
pub fn winner(lang: &Language, winner: i32, ended: bool, watched: bool) -> String {
    if !ended {
        return lang.t("Left unfinished");
    }
    if winner < 0 {
        return lang.t("The sea won");
    }
    let bot = ReplayListing::bot_number(winner, watched);
    if bot == 0 {
        lang.t("You won")
    } else {
        f!(lang, "Bot %d won", bot)
    }
}

/// In English, each asked under [`MONTH_CONTEXT`] ("Mar" is "mars" in French, "mar." in Spanish).
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MONTH_CONTEXT: &str = "month";

/// "7 Mar 2026, 14:05".
pub fn when(lang: &Language, at: Stamp) -> String {
    let month = lang.t_in(MONTHS[(at.month.clamp(1, 12) - 1) as usize], MONTH_CONTEXT);
    format!(
        "{} {month} {}, {:02}:{:02}",
        at.day, at.year, at.hour, at.minute
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayRow {
    pub path: PathBuf,
    /// Ship, seats, length and who won; or the file's name where it cannot be read.
    pub head: String,
    /// When, the seed, and why it cannot be played.
    pub sub: String,
    pub watchable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaysAction {
    /// MatchLoop.WatchReplay.
    Watch(PathBuf),
    Relist,
    Close,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaysChoice {
    Watch(usize),
    Delete(usize),
    Back,
}

/// ReplaysMenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplaysMenu {
    /// Newest first.
    pub rows: Vec<ReplayRow>,
    pub empty: String,
}

impl ReplaysMenu {
    /// Recorded times shifted from UTC by `offset_seconds`.
    pub fn list(
        lang: &Language,
        store: &ReplayStore,
        rules: &Arc<MatchRules>,
        keep_newest: i32,
        offset_seconds: i64,
    ) -> ReplaysMenu {
        let rows = store
            .list()
            .into_iter()
            .map(|path| {
                let mut file = store.load(&path);
                let reason = ReplayListing::reason(file.as_mut(), rules);
                let (head, sub) = match &file {
                    None => (
                        path.file_stem()
                            .map(|stem| stem.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                        lang.t(&reason),
                    ),
                    Some(file) => {
                        let seats = lang.format(
                            &lang.t(&ReplayListing::seats_text(file.seats)),
                            &[file.seats.into()],
                        );
                        let watched = file.choices.as_ref().is_some_and(|choices| choices.watch);
                        let head = format!(
                            "{}  ·  {seats}  ·  {}  ·  {}",
                            lang.titled(&file.ship),
                            MatchTranscript::clock(file.ticks),
                            winner(lang, file.winner, file.ended, watched)
                        );
                        let mut sub = format!(
                            "{}  ·  {}",
                            when(lang, Stamp::of_unix(file.recorded_at, offset_seconds)),
                            f!(lang, "Seed %d", file.match_seed)
                        );
                        if !reason.is_empty() {
                            sub += "  ·  ";
                            sub += &lang.t(&reason);
                        }
                        (head, sub)
                    }
                };
                ReplayRow {
                    path,
                    head,
                    sub,
                    watchable: file.is_some() && reason.is_empty(),
                }
            })
            .collect();
        ReplaysMenu {
            rows,
            empty: f!(
                lang,
                "No replays yet: every match played here is kept, the newest %d.",
                keep_newest
            ),
        }
    }

    /// A Watch only where its row can be played.
    pub fn choose(&self, store: &ReplayStore, choice: ReplaysChoice) -> Option<ReplaysAction> {
        match choice {
            ReplaysChoice::Watch(at) => self
                .rows
                .get(at)
                .filter(|row| row.watchable)
                .map(|row| ReplaysAction::Watch(row.path.clone())),
            ReplaysChoice::Delete(at) => {
                let row = self.rows.get(at)?;
                store.delete(&row.path);
                Some(ReplaysAction::Relist)
            }
            ReplaysChoice::Back => Some(ReplaysAction::Close),
        }
    }
}
