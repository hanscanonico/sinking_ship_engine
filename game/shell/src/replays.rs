//! The replays kept on disk and the menu that lists them (the Unity game's ReplayStore and
//! ReplaysMenu): a match recorded through the sim's ReplayFile, saved under its date, ship
//! and seed in a folder the client names, the oldest past the newest kept pruned; and each
//! file listed with what it was and whether it can still be played.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_runner::MatchRunner;
use sim::match_transcript::MatchTranscript;
use sim::replay_file::ReplayFile;
use sim::replay_listing::ReplayListing;
use sim::replay_names::ReplayNames;

use crate::f;
use crate::language::Language;

/// A replay file's extension.
pub const EXTENSION: &str = ".replay";

/// A moment as a calendar has it, for a replay's name and its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// The year.
    pub year: i32,
    /// The month, 1…12.
    pub month: i32,
    /// The day, 1…31.
    pub day: i32,
    /// The hour, 0…23.
    pub hour: i32,
    /// The minute.
    pub minute: i32,
    /// The second.
    pub second: i32,
}

impl Stamp {
    /// A moment in unix seconds, shifted by an offset from UTC in seconds (the client's local time zone; 0 for UTC).
    pub fn of_unix(unix_seconds: i64, offset_seconds: i64) -> Stamp {
        let seconds = unix_seconds + offset_seconds;
        let days = seconds.div_euclid(86_400);
        let of_day = seconds.rem_euclid(86_400);
        // Howard Hinnant's civil_from_days.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let month = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = yoe + era * 400 + i64::from(month <= 2);
        Stamp {
            year: year as i32,
            month: month as i32,
            day: day as i32,
            hour: (of_day / 3600) as i32,
            minute: (of_day / 60 % 60) as i32,
            second: (of_day % 60) as i32,
        }
    }
}

/// The time now, in unix seconds (the wall clock: the shell's, never the sim's).
pub fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() as i64)
        .unwrap_or(0)
}

/// The replays in a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayStore {
    /// Where they are kept: the settings folder's `replays`.
    pub folder: PathBuf,
}

impl ReplayStore {
    /// The replays kept in a folder.
    pub fn new(folder: impl Into<PathBuf>) -> ReplayStore {
        ReplayStore {
            folder: folder.into(),
        }
    }

    /// A replay of the match a runner played on the choices made, recorded at a unix time by a build (as the game names itself): its winner, whether it had ended, and its digest's checkpoints.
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
        file.ended = runner.sim.is_over();
        file
    }

    /// Writes a replay under its date, ship and seed, and prunes the oldest past the newest
    /// kept; its path, or `None` where it could not be written.
    pub fn save(&self, file: &ReplayFile, keep_newest: i32, at: Stamp) -> Option<PathBuf> {
        let name = ReplayNames::file_name(
            at.year,
            at.month,
            at.day,
            at.hour,
            at.minute,
            at.second,
            &file.ship,
            file.match_seed,
        );
        let path = self.folder.join(format!("{name}{EXTENSION}"));
        std::fs::create_dir_all(&self.folder).ok()?;
        std::fs::write(&path, file.to_bytes()).ok()?;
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

    /// The replay a file holds; `None` for no file or one the game cannot read.
    pub fn load(&self, path: &Path) -> Option<ReplayFile> {
        let bytes = std::fs::read(path).ok()?;
        ReplayFile::from_bytes(&bytes, "")
    }

    /// The replays kept, newest first (by name, which starts with the date).
    pub fn list(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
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

    /// Deletes a replay; whether it went.
    pub fn delete(&self, path: &Path) -> bool {
        std::fs::remove_file(path).is_ok()
    }
}

/// Who won a replay's match, in the language: the local seat is "You", the rest bots by their number; the sea when nobody stayed dry; "Left unfinished" when left before its end.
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

const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const MONTHS_FR: [&str; 12] = [
    "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.",
    "déc.",
];
const MONTHS_ES: [&str; 12] = [
    "ene.", "feb.", "mar.", "abr.", "may.", "jun.", "jul.", "ago.", "sept.", "oct.", "nov.", "dic.",
];

/// When a replay was recorded, as its row says it: "7 Mar 2026, 14:05", the month as the language shortens it.
pub fn when(lang: &Language, at: Stamp) -> String {
    let months = match lang.code() {
        "fr" => &MONTHS_FR,
        "es" => &MONTHS_ES,
        _ => &MONTHS_EN,
    };
    let month = months[(at.month.clamp(1, 12) - 1) as usize];
    format!(
        "{} {month} {}, {:02}:{:02}",
        at.day, at.year, at.hour, at.minute
    )
}

/// A row of the replays' list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayRow {
    /// The file.
    pub path: PathBuf,
    /// Its first line: ship, seats, length and who won; or the file's name where it cannot be read.
    pub head: String,
    /// Its second line: when, the seed, and why it cannot be played.
    pub sub: String,
    /// It can be played: Watch is offered.
    pub watchable: bool,
}

/// What a choice on the replays' list does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaysAction {
    /// Watch a replay (MatchLoop.WatchReplay).
    Watch(PathBuf),
    /// The list was changed: list it again.
    Relist,
    /// Back to the menu.
    Close,
}

/// A choice on the replays' list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplaysChoice {
    /// A row's Watch.
    Watch(usize),
    /// A row's Delete.
    Delete(usize),
    /// Back.
    Back,
}

/// The replays' list (ReplaysMenu): its rows, and the line for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplaysMenu {
    /// The rows, newest first.
    pub rows: Vec<ReplayRow>,
    /// What the list says when it has none.
    pub empty: String,
}

impl ReplaysMenu {
    /// The list of a store's replays under the match rules, in a language, recorded times
    /// shifted from UTC by an offset in seconds.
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

    /// What a choice does: a Watch only where its row can be played; a Delete deletes it and asks for the list again.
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
