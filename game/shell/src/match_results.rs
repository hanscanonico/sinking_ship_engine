//! The results once the match has ended, and the out plate before it (the Unity game's
//! MatchResults; the Godot game's EndOverlay and OutPlate): what they list, and what a press
//! on them does, as a model the client draws.

use sim::fleet::Fleet;
use sim::match_rules::MatchGoal;
use sim::match_sim::MatchSim;
use sim::match_stats::MatchStats;

use crate::hud_text::Words;
use crate::session::SessionTally;

/// How long a screen stands before a press on it is heard, in seconds: the jump or the
/// shove mashed going over the side must not close it unseen.
pub const PRESS_GUARD: f64 = 0.7;

/// What the results' hint says while the next match's sinking is still being worked out.
pub const WORKING: &str = "Her sinking is being worked out";

/// Whether the out plate is due for the seat played: once it is out and only while the match goes on.
pub fn out_due(stats: Option<&MatchStats>, seat: i32) -> bool {
    match stats {
        Some(stats) => {
            !stats.ended
                && seat >= 0
                && (seat as usize) < stats.seats.len()
                && stats.seats[seat as usize].place > 0
        }
        None => false,
    }
}

/// A row of a table: its cells, and whether it is the seat played here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Its cells, left to right.
    pub cells: Vec<String>,
    /// The local seat's row, marked.
    pub local: bool,
}

/// What the results screen shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultsModel {
    /// How the match ended for the local seat, or who won it.
    pub title: String,
    /// The table: its headings, then a row a seat in standing order.
    pub headings: Vec<String>,
    /// See [`ResultsModel::headings`].
    pub rows: Vec<Row>,
    /// Her name, how her sinking ends and how much of it was played.
    pub fate: String,
    /// The session's title and standings, from its second match on.
    pub session: Option<(String, Vec<String>, Vec<Row>)>,
    /// The keys' hint, or that the next match is being worked out.
    pub hint: String,
}

/// The out plate: how the seat went out, and its hint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutModel {
    /// How it went: "Overboard — 4th of 6 — shoved by Bot 3".
    pub title: String,
    /// The keys' hint.
    pub hint: String,
}

/// The session's seat names, as the results count them: each seat by its number, so the
/// standings name it as the results do whatever the language.
pub fn session_names(seats: usize) -> Vec<String> {
    (0..seats).map(|seat| seat.to_string()).collect()
}

impl Words<'_> {
    /// The results of a match ended, and the session's standings once it has two matches.
    pub fn results(
        &self,
        sim: &MatchSim,
        stats: &MatchStats,
        session: Option<&SessionTally>,
        baking: bool,
    ) -> ResultsModel {
        let config = &sim.config;
        let local = self.seats.local;
        let watched = local < 0;
        let survival = config.goal == MatchGoal::Survival;
        let rows = stats
            .standings()
            .iter()
            .map(|line| Row {
                cells: self.row(line, watched).to_vec(),
                local: line.seat == local,
            })
            .collect();
        let session = session.filter(|tally| tally.matches() >= 2).map(|tally| {
            let mine = local.to_string();
            let rows = tally
                .standings()
                .iter()
                .map(|line| {
                    let seat: i32 = line.name.parse().unwrap_or(-1);
                    Row {
                        cells: vec![
                            line.rank.to_string(),
                            self.results_name(seat, watched),
                            line.points.to_string(),
                        ],
                        local: line.name == mine,
                    }
                })
                .collect();
            (
                SessionTally::title(self.lang, tally.matches()),
                SessionTally::headed(self.lang).to_vec(),
                rows,
            )
        });
        ResultsModel {
            title: self.title(stats, local, survival, false),
            headings: self.headed(survival),
            rows,
            fate: self.fate(
                Fleet::name_of(&config.ship),
                &sim.schedule,
                stats.ended_tick,
            ),
            session,
            hint: if baking {
                self.lang.t(WORKING)
            } else {
                self.results_hint()
            },
        }
    }

    /// The out plate of the seat played.
    pub fn out_plate(&self, stats: &MatchStats, survival: bool, baking: bool) -> OutModel {
        OutModel {
            title: self.title(stats, self.seats.local, survival, false),
            hint: if baking {
                self.lang.t(WORKING)
            } else {
                self.out_hint()
            },
        }
    }
}

/// What a press on the results or the out plate does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsAction {
    /// Play the same match again (R, a pad's Start, Play again, Rematch).
    Again,
    /// Back to the menu.
    Menu,
    /// Quit the game (Q).
    Quit,
    /// Watch the match just played (its replay).
    WatchReplay,
    /// Close the out plate and watch on (Esc).
    Watch,
}

/// A press on the results' or the out plate's controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsPress {
    /// The again key (R, a pad's Start) or button.
    Again,
    /// The quit key (Q) or button.
    Quit,
    /// The menu button.
    Menu,
    /// The replay button.
    WatchReplay,
    /// The pause key (Esc, a pad's Start) or the watch button.
    Pause,
}

/// Which of the two screens is up and since when; says what a press does (MatchResults.Update and .Offer).
#[derive(Clone, Debug, Default)]
pub struct ResultsScreen {
    shown_at: Option<f64>,
    out_offered: bool,
    out_at: Option<f64>,
}

impl ResultsScreen {
    /// Neither up: a new match.
    pub fn new() -> ResultsScreen {
        ResultsScreen::default()
    }

    /// Whether the results are up.
    pub fn shown(&self) -> bool {
        self.shown_at.is_some()
    }

    /// Whether the out plate is up.
    pub fn out_up(&self) -> bool {
        self.out_at.is_some()
    }

    /// Once a frame, at a time in seconds: puts the out plate up once it is due (only once a
    /// match; closed by watching on), takes it down once it is not, and the results up once
    /// the match is over.
    pub fn update(&mut self, now: f64, out_due: bool, over: bool) {
        if !out_due {
            self.out_at = None;
        } else if !self.out_offered {
            self.out_offered = true;
            self.out_at = Some(now);
        }
        if over && self.shown_at.is_none() {
            self.shown_at = Some(now);
            self.out_at = None;
        }
    }

    /// Whether the controls of the screen up are heard yet ([`PRESS_GUARD`]).
    pub fn ready(&self, now: f64) -> bool {
        match (self.shown_at, self.out_at) {
            (Some(at), _) | (None, Some(at)) => now - at >= PRESS_GUARD,
            _ => false,
        }
    }

    /// What a press does at a time; `None` where nothing is up, the guard holds, or the screen
    /// up has no such control. A replay is offered only where one is playable, the match
    /// again only once its sinking is worked out.
    pub fn press(
        &mut self,
        now: f64,
        press: ResultsPress,
        replay_playable: bool,
        baking: bool,
    ) -> Option<ResultsAction> {
        if !self.ready(now) {
            return None;
        }
        if self.shown() {
            return match press {
                ResultsPress::Again if !baking => Some(ResultsAction::Again),
                ResultsPress::Quit => Some(ResultsAction::Quit),
                ResultsPress::Menu => Some(ResultsAction::Menu),
                ResultsPress::WatchReplay if replay_playable => Some(ResultsAction::WatchReplay),
                _ => None,
            };
        }
        let action = match press {
            ResultsPress::Pause => ResultsAction::Watch,
            ResultsPress::Again if !baking => ResultsAction::Again,
            ResultsPress::Menu => ResultsAction::Menu,
            _ => return None,
        };
        self.out_at = None;
        Some(action)
    }
}
