//! The session round the matches: points by place, totals over rematches (Unity SessionTally).

use std::path::Path;

use sim::match_stats::MatchStats;

use crate::f;
use crate::language::Language;

/// `data/match/session_points.json`: a place never worth more than the one above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionPoints {
    /// First to last; a match of other seat counts spreads them.
    pub by_place: Vec<i32>,
}

pub const POINTS_FILE: &str = "match/session_points.json";

impl SessionPoints {
    /// None where the file is missing or unreadable.
    pub fn load(data_root: &Path) -> SessionPoints {
        let by_place = shoal_os::fs::read_to_string(data_root.join(POINTS_FILE))
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|read| {
                read.get("by_place").and_then(|places| {
                    places.as_array().map(|items| {
                        items
                            .iter()
                            .filter_map(|p| p.as_f64())
                            .map(|p| p as i32)
                            .collect()
                    })
                })
            })
            .unwrap_or_default();
        SessionPoints { by_place }
    }

    /// The table spread over the seats where their count differs; 0 for no place.
    pub fn for_place(&self, place: i32, seats: i32) -> i32 {
        if self.by_place.is_empty() || place < 1 || place > seats {
            return 0;
        }
        if seats == 1 {
            return self.by_place[0];
        }
        let last = (self.by_place.len() - 1) as f64;
        // Godot's roundi: halves away from zero (Rust's round).
        let at = ((place - 1) as f64 * last / (seats - 1) as f64).round() as usize;
        self.by_place[at]
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.by_place.is_empty() {
            found.push("session: by_place needs at least one place".to_string());
        }
        for (at, points) in self.by_place.iter().enumerate() {
            if *points < 0 {
                found.push("session: by_place must not be negative".to_string());
                break;
            }
            if at > 0 && *points > self.by_place[at - 1] {
                found.push(
                    "session: a place must not be worth more than the one above it".to_string(),
                );
                break;
            }
        }
        found
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TallyLine {
    pub name: String,
    pub points: i32,
    /// Shared with those level on points.
    pub rank: i32,
}

const TALLY_HEADINGS: [&str; 3] = ["Rank", "Seat", "Points"];

/// Kept across rematches of the same seat count, begun again by any other match.
#[derive(Clone, Debug)]
pub struct SessionTally {
    pub points: SessionPoints,
    matches: i32,
    seats: i32,
    totals: Vec<(String, i32)>,
}

impl SessionTally {
    pub fn new(points: SessionPoints) -> SessionTally {
        SessionTally {
            points,
            matches: 0,
            seats: 0,
            totals: Vec::new(),
        }
    }

    pub fn headed(lang: &Language) -> [String; 3] {
        TALLY_HEADINGS.map(|heading| lang.t(heading))
    }

    /// "Session · match 3".
    pub fn title(lang: &Language, matches: i32) -> String {
        f!(lang, "Session · match %d", matches)
    }

    pub fn matches(&self) -> i32 {
        self.matches
    }

    pub fn begin(&mut self, seats: i32, rematch: bool) {
        if !rematch || seats != self.seats {
            self.reset();
        }
        self.seats = seats;
    }

    pub fn reset(&mut self) {
        self.matches = 0;
        self.seats = 0;
        self.totals.clear();
    }

    /// Points kept under the seat's name.
    pub fn count(&mut self, stats: &MatchStats, names: &[String]) {
        if !stats.ended {
            return;
        }
        let seats = stats.seats.len() as i32;
        if seats != self.seats {
            self.reset();
            self.seats = seats;
        }
        self.matches += 1;
        for line in &stats.seats {
            let name = &names[line.seat as usize];
            let points = self.points.for_place(line.place, seats);
            match self.totals.iter_mut().find(|(named, _)| named == name) {
                Some((_, total)) => *total += points,
                None => self.totals.push((name.clone(), points)),
            }
        }
    }

    pub fn standings(&self) -> Vec<TallyLine> {
        let mut ordered: Vec<&(String, i32)> = self.totals.iter().collect();
        // A stable sort keeps the level ones in the order first counted.
        ordered.sort_by_key(|entry| std::cmp::Reverse(entry.1));
        let mut lines: Vec<TallyLine> = Vec::new();
        for (at, (name, points)) in ordered.into_iter().enumerate() {
            let rank = match lines.last() {
                Some(above) if above.points == *points => above.rank,
                _ => at as i32 + 1,
            };
            lines.push(TallyLine {
                name: name.clone(),
                points: *points,
                rank,
            });
        }
        lines
    }
}
