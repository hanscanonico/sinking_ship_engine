//! The player's record across matches and the honours it earns, kept beside the settings.

use crate::credits::Kind;
use crate::f;
use crate::language::Language;
use serde_json::{json, Value};
use sim::match_stats::MatchStats;
use sim::match_transcript::MatchTranscript;
use sim::ticks::Ticks;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "logbook.json";

/// A podium means something from this many seats.
const PODIUM_FROM: i32 = 4;
const DRY_FEET_SECONDS: i32 = 300;

/// One match as the seat played it, once its place is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Her resource name.
    pub ship: String,
    pub seats: i32,
    pub place: i32,
    pub dry_ticks: i32,
    pub shoves: i32,
    pub knockouts: i32,
}

impl Entry {
    /// None while the seat is still dry in a match not ended, and for no seat.
    pub fn of(ship: &str, stats: &MatchStats, seat: i32) -> Option<Entry> {
        let line = stats.seats.get(usize::try_from(seat).ok()?)?;
        (line.place > 0).then(|| Entry {
            ship: ship.to_string(),
            seats: stats.seats.len() as i32,
            place: line.place,
            dry_ticks: stats.on_clock(line.dry_ticks.max(0)),
            shoves: line.shoves_landed,
            knockouts: line.knockouts,
        })
    }
}

/// What the match thread cannot say of a match.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Played {
    pub night: bool,
    pub online: bool,
    /// The day whose sinking it was ([`crate::daily::day_of`]).
    pub daily: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Honour {
    LastOneDry,
    DryFeet,
    Brawler,
    CleanHands,
    NightWatch,
    FullHouse,
    OpenWaters,
    ThreeInARow,
    EveryDeck,
    SevenTides,
    OldSalt,
    FiftySinkings,
    Admiral,
}

impl Honour {
    pub const ALL: [Honour; 13] = [
        Honour::LastOneDry,
        Honour::DryFeet,
        Honour::Brawler,
        Honour::CleanHands,
        Honour::NightWatch,
        Honour::FullHouse,
        Honour::OpenWaters,
        Honour::ThreeInARow,
        Honour::EveryDeck,
        Honour::SevenTides,
        Honour::OldSalt,
        Honour::FiftySinkings,
        Honour::Admiral,
    ];

    /// As the file names it: never changed once shipped.
    pub fn code(self) -> &'static str {
        match self {
            Honour::LastOneDry => "last_one_dry",
            Honour::DryFeet => "dry_feet",
            Honour::Brawler => "brawler",
            Honour::CleanHands => "clean_hands",
            Honour::NightWatch => "night_watch",
            Honour::FullHouse => "full_house",
            Honour::OpenWaters => "open_waters",
            Honour::ThreeInARow => "three_in_a_row",
            Honour::EveryDeck => "every_deck",
            Honour::SevenTides => "seven_tides",
            Honour::OldSalt => "old_salt",
            Honour::FiftySinkings => "fifty_sinkings",
            Honour::Admiral => "admiral",
        }
    }

    /// Its name and what earns it, in English.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Honour::LastOneDry => ("Last one dry", "Win a match."),
            Honour::DryFeet => ("Dry feet", "Stay dry for five minutes of one match."),
            Honour::Brawler => ("Brawler", "Knock three out in one match."),
            Honour::CleanHands => ("Clean hands", "Win without landing a shove."),
            Honour::NightWatch => ("Night watch", "Win at night."),
            Honour::FullHouse => ("Full house", "Win a match of eight or more."),
            Honour::OpenWaters => ("Open waters", "Win a match online."),
            Honour::ThreeInARow => ("Three in a row", "Win three matches running."),
            Honour::EveryDeck => ("Every deck", "Win aboard every ship of the fleet."),
            Honour::SevenTides => ("Seven tides", "Play the day's sinking seven days running."),
            Honour::OldSalt => ("Old salt", "Win ten matches."),
            Honour::FiftySinkings => ("Fifty sinkings", "Play fifty matches."),
            Honour::Admiral => ("Admiral", "Win fifty matches."),
        }
    }

    /// "Old salt — Win ten matches."
    pub fn told(self, lang: &Language) -> String {
        let (name, how) = self.words();
        format!("{} — {}", lang.t(name), lang.t(how))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShipRecord {
    pub matches: u32,
    pub wins: u32,
    /// 0 before any.
    pub best_place: i32,
    pub longest_dry_ticks: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Logbook {
    pub matches: u32,
    pub wins: u32,
    pub podiums: u32,
    pub knockouts: u32,
    pub shoves: u32,
    pub dry_ticks: u64,
    pub longest_dry_ticks: i32,
    /// Wins running now, and the longest such run.
    pub run: u32,
    pub best_run: u32,
    /// The last day whose sinking was played, 0 for none, and the best made of it.
    pub daily_day: u32,
    pub daily_place: i32,
    pub daily_dry_ticks: i32,
    /// Days whose sinking was played: in all, running now, and the longest such run.
    pub daily_days: u32,
    pub daily_run: u32,
    pub daily_best_run: u32,
    /// By her resource name.
    pub ships: BTreeMap<String, ShipRecord>,
    /// In the order earned.
    pub honours: Vec<Honour>,
}

impl Logbook {
    pub fn path_in(folder: &Path) -> PathBuf {
        folder.join(FILE_NAME)
    }

    /// Empty where none is kept or it does not read.
    pub fn read(path: &Path) -> Logbook {
        let saved = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        saved.map_or_else(Logbook::default, |saved| Logbook::from_json(&saved))
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(&self.to_json()).unwrap_or_default();
        crate::files::write_whole(path, text.as_bytes())
    }

    fn from_json(saved: &Value) -> Logbook {
        let whole = |from: &Value, key: &str| from.get(key).and_then(Value::as_u64).unwrap_or(0);
        let ships = saved.get("ships").and_then(Value::as_object);
        let honours = saved.get("honours").and_then(Value::as_array);
        Logbook {
            matches: whole(saved, "matches") as u32,
            wins: whole(saved, "wins") as u32,
            podiums: whole(saved, "podiums") as u32,
            knockouts: whole(saved, "knockouts") as u32,
            shoves: whole(saved, "shoves") as u32,
            dry_ticks: whole(saved, "dryTicks"),
            longest_dry_ticks: whole(saved, "longestDryTicks") as i32,
            run: whole(saved, "run") as u32,
            best_run: whole(saved, "bestRun") as u32,
            daily_day: whole(saved, "dailyDay") as u32,
            daily_place: whole(saved, "dailyPlace") as i32,
            daily_dry_ticks: whole(saved, "dailyDryTicks") as i32,
            daily_days: whole(saved, "dailyDays") as u32,
            daily_run: whole(saved, "dailyRun") as u32,
            daily_best_run: whole(saved, "dailyBestRun") as u32,
            ships: ships
                .into_iter()
                .flatten()
                .map(|(name, ship)| {
                    let record = ShipRecord {
                        matches: whole(ship, "matches") as u32,
                        wins: whole(ship, "wins") as u32,
                        best_place: whole(ship, "bestPlace") as i32,
                        longest_dry_ticks: whole(ship, "longestDryTicks") as i32,
                    };
                    (name.clone(), record)
                })
                .collect(),
            honours: Honour::ALL
                .into_iter()
                .filter(|honour| {
                    let named = |v: &Value| v.as_str() == Some(honour.code());
                    honours.is_some_and(|all| all.iter().any(named))
                })
                .collect(),
        }
    }

    fn to_json(&self) -> Value {
        let ships: serde_json::Map<String, Value> = self
            .ships
            .iter()
            .map(|(name, ship)| {
                let record = json!({
                    "matches": ship.matches,
                    "wins": ship.wins,
                    "bestPlace": ship.best_place,
                    "longestDryTicks": ship.longest_dry_ticks,
                });
                (name.clone(), record)
            })
            .collect();
        json!({
            "matches": self.matches,
            "wins": self.wins,
            "podiums": self.podiums,
            "knockouts": self.knockouts,
            "shoves": self.shoves,
            "dryTicks": self.dry_ticks,
            "longestDryTicks": self.longest_dry_ticks,
            "run": self.run,
            "bestRun": self.best_run,
            "dailyDay": self.daily_day,
            "dailyPlace": self.daily_place,
            "dailyDryTicks": self.daily_dry_ticks,
            "dailyDays": self.daily_days,
            "dailyRun": self.daily_run,
            "dailyBestRun": self.daily_best_run,
            "ships": ships,
            "honours": self.honours.iter().map(|h| h.code()).collect::<Vec<_>>(),
        })
    }

    /// Counts a match and gives the honours it earned; `fleet` her ships' resource names.
    pub fn enter(&mut self, entry: &Entry, played: Played, fleet: &[String]) -> Vec<Honour> {
        let won = entry.place == 1;
        self.matches += 1;
        self.knockouts += entry.knockouts.max(0) as u32;
        self.shoves += entry.shoves.max(0) as u32;
        self.dry_ticks += entry.dry_ticks.max(0) as u64;
        self.longest_dry_ticks = self.longest_dry_ticks.max(entry.dry_ticks);
        if entry.place <= 3 && entry.seats >= PODIUM_FROM {
            self.podiums += 1;
        }
        self.run = if won { self.run + 1 } else { 0 };
        self.best_run = self.best_run.max(self.run);
        if won {
            self.wins += 1;
        }
        let ship = self.ships.entry(entry.ship.clone()).or_default();
        ship.matches += 1;
        ship.wins += u32::from(won);
        if ship.best_place == 0 || entry.place < ship.best_place {
            ship.best_place = entry.place;
        }
        ship.longest_dry_ticks = ship.longest_dry_ticks.max(entry.dry_ticks);
        if let Some(day) = played.daily {
            self.enter_daily(day, entry);
        }

        let won_aboard = |name: &String| self.ships.get(name).is_some_and(|ship| ship.wins > 0);
        let earned = |honour: Honour| match honour {
            Honour::LastOneDry => won,
            Honour::DryFeet => entry.dry_ticks >= DRY_FEET_SECONDS * Ticks::RATE,
            Honour::Brawler => entry.knockouts >= 3,
            Honour::CleanHands => won && entry.shoves == 0,
            Honour::NightWatch => won && played.night,
            Honour::FullHouse => won && entry.seats >= 8,
            Honour::OpenWaters => won && played.online,
            Honour::ThreeInARow => self.run >= 3,
            Honour::EveryDeck => !fleet.is_empty() && fleet.iter().all(won_aboard),
            Honour::SevenTides => self.daily_run >= 7,
            Honour::OldSalt => self.wins >= 10,
            Honour::FiftySinkings => self.matches >= 50,
            Honour::Admiral => self.wins >= 50,
        };
        let new: Vec<Honour> = Honour::ALL
            .into_iter()
            .filter(|honour| !self.honours.contains(honour) && earned(*honour))
            .collect();
        self.honours.extend(&new);
        new
    }

    /// A day's sinking played: the best of the day kept, and the days running counted.
    fn enter_daily(&mut self, day: u32, entry: &Entry) {
        let made = (entry.place, -entry.dry_ticks);
        if self.daily_days > 0 && day == self.daily_day {
            if made < (self.daily_place, -self.daily_dry_ticks) {
                (self.daily_place, self.daily_dry_ticks) = (entry.place, entry.dry_ticks);
            }
            return;
        }
        let next = self.daily_days > 0 && self.daily_day.checked_add(1) == Some(day);
        self.daily_run = if next { self.daily_run + 1 } else { 1 };
        self.daily_best_run = self.daily_best_run.max(self.daily_run);
        self.daily_days += 1;
        (self.daily_day, self.daily_place, self.daily_dry_ticks) =
            (day, entry.place, entry.dry_ticks);
    }

    /// The best made of `day`'s sinking, if it was played: the place and the ticks dry.
    pub fn daily_best(&self, day: u32) -> Option<(i32, i32)> {
        (self.daily_days > 0 && self.daily_day == day)
            .then_some((self.daily_place, self.daily_dry_ticks))
    }

    /// How far along a counted honour is, as (made, wanted); None for one earned in a match.
    pub fn toward(&self, honour: Honour, fleet: &[String], today: u32) -> Option<(u32, u32)> {
        let won_aboard = |name: &&String| self.ships.get(*name).is_some_and(|ship| ship.wins > 0);
        // A day missed since the last one played ends the days running.
        let running = self.daily_days > 0 && self.daily_day.saturating_add(1) >= today;
        let (made, wanted) = match honour {
            Honour::ThreeInARow => (self.run, 3),
            Honour::EveryDeck => (
                fleet.iter().filter(won_aboard).count() as u32,
                fleet.len() as u32,
            ),
            Honour::SevenTides => (if running { self.daily_run } else { 0 }, 7),
            Honour::OldSalt => (self.wins, 10),
            Honour::FiftySinkings => (self.matches, 50),
            Honour::Admiral => (self.wins, 50),
            _ => return None,
        };
        (wanted > 0).then_some((made.min(wanted), wanted))
    }

    /// The page as lines; `named` a ship's name from her resource name, `fleet` and `today` as now.
    pub fn lines(
        &self,
        lang: &Language,
        named: impl Fn(&str) -> String,
        fleet: &[String],
        today: u32,
    ) -> Vec<(Kind, String)> {
        if self.matches == 0 {
            let nothing = lang.t("Nothing entered yet. Your first match will be.");
            return vec![(Kind::Paragraph, nothing)];
        }
        let clock = MatchTranscript::clock;
        let minutes = self.dry_ticks / (60 * Ticks::RATE as u64);
        let share = (100.0 * f64::from(self.wins) / f64::from(self.matches)).round() as i64;
        let mut lines = vec![
            (Kind::Heading, lang.t("Service")),
            (
                Kind::Row,
                f!(lang, "Matches played · %d", self.matches as i64),
            ),
            (
                Kind::Row,
                f!(lang, "Won · %d (%d%%)", self.wins as i64, share),
            ),
            (
                Kind::Row,
                f!(lang, "In the first three · %d", self.podiums as i64),
            ),
            (
                Kind::Row,
                f!(lang, "Longest run of wins · %d", self.best_run as i64),
            ),
            (Kind::Row, f!(lang, "Knockouts · %d", self.knockouts as i64)),
            (
                Kind::Row,
                f!(lang, "Shoves landed · %d", self.shoves as i64),
            ),
            (
                Kind::Row,
                f!(
                    lang,
                    "Time dry · %d h %d min",
                    (minutes / 60) as i64,
                    (minutes % 60) as i64
                ),
            ),
            (
                Kind::Row,
                f!(
                    lang,
                    "Longest dry · %s",
                    clock(self.longest_dry_ticks).as_str()
                ),
            ),
        ];
        if self.daily_days > 0 {
            let days = f!(lang, "Days' sinkings played · %d", self.daily_days as i64);
            let running = f!(lang, "Most days running · %d", self.daily_best_run as i64);
            lines.extend([(Kind::Row, days), (Kind::Row, running)]);
        }
        lines.push((Kind::Heading, lang.t("Ships")));
        for (ship, record) in &self.ships {
            let line = f!(
                lang,
                "%s · played %d · won %d · best %s · longest dry %s",
                named(ship).as_str(),
                record.matches as i64,
                record.wins as i64,
                lang.ordinal(record.best_place).as_str(),
                clock(record.longest_dry_ticks).as_str()
            );
            lines.push((Kind::Row, line));
        }
        let earned = self.honours.len() as i64;
        let heading = f!(lang, "Honours · %d of %d", earned, Honour::ALL.len() as i64);
        lines.push((Kind::Heading, heading));
        lines.extend(self.honours.iter().map(|h| (Kind::Item, h.told(lang))));
        let still: Vec<Honour> = Honour::ALL
            .into_iter()
            .filter(|honour| !self.honours.contains(honour))
            .collect();
        if !still.is_empty() {
            lines.push((Kind::Heading, lang.t("Still to earn")));
            lines.extend(still.iter().map(|honour| {
                let told = honour.told(lang);
                let line = match self.toward(*honour, fleet, today) {
                    Some((made, wanted)) => format!("{told} ({made} / {wanted})"),
                    None => told,
                };
                (Kind::Row, line)
            }));
        }
        lines
    }
}
