//! The results and the out plate (Unity's MatchResults; Godot's EndOverlay and OutPlate).

use sim::fleet::Fleet;
use sim::match_sim::MatchSim;
use sim::match_stats::MatchStats;

use crate::hud_text::Words;
use crate::session::SessionTally;

/// Seconds before a press is heard: the jump or shove mashed going over must not close it unseen.
pub const PRESS_GUARD: f64 = 0.7;

/// The results' hint while the next match's sinking is still being worked out.
pub const WORKING: &str = "Her sinking is being worked out";

/// Once the seat played is out, and only while the match goes on.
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub cells: Vec<String>,
    /// The local seat's row, marked.
    pub local: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResultsModel {
    pub title: String,
    pub headings: Vec<String>,
    /// A row a seat, in standing order.
    pub rows: Vec<Row>,
    /// Her name, how her sinking ends and how much of it was played.
    pub fate: String,
    /// From the session's second match on.
    pub session: Option<(String, Vec<String>, Vec<Row>)>,
    pub hint: String,
}

/// The win's plate (ADR 0107): the match plays on behind it, the result as it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WinModel {
    pub title: String,
    pub line: String,
    pub hint: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutModel {
    /// "Overboard — 4th of 6 — shoved by Bot 3".
    pub title: String,
    pub hint: String,
}

/// Each seat by its number, so the standings name it as the results do whatever the language.
pub fn session_names(seats: usize) -> Vec<String> {
    (0..seats).map(|seat| seat.to_string()).collect()
}

impl Words<'_> {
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
        let rows = stats
            .standings()
            .iter()
            .map(|line| Row {
                cells: self.row(stats, line, watched).to_vec(),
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
            title: self.title(stats, local),
            headings: self.headed(),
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

    pub fn win_plate(&self) -> WinModel {
        WinModel {
            title: self.lang.t("You won"),
            line: self
                .lang
                .t("The last one in: nothing from here on changes it"),
            hint: self.win_hint(),
        }
    }

    pub fn out_plate(&self, stats: &MatchStats, baking: bool) -> OutModel {
        OutModel {
            title: self.title(stats, self.seats.local),
            hint: if baking {
                self.lang.t(WORKING)
            } else {
                self.out_hint()
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsAction {
    Again,
    Menu,
    Quit,
    WatchReplay,
    /// Close the out plate and watch on.
    Watch,
    /// Run the match on unseen to its result (ADR 0108).
    Skip,
    /// Close the win's plate and play on (ADR 0107).
    Continue,
    Results,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsPress {
    /// R, a pad's Start, or the button.
    Again,
    Quit,
    Menu,
    WatchReplay,
    /// Esc, a pad's Start, or the watch button.
    Pause,
    Skip,
    Continue,
    Results,
}

/// Which of the screens is up and since when (MatchResults.Update and .Offer).
#[derive(Clone, Debug, Default)]
pub struct ResultsScreen {
    shown_at: Option<f64>,
    out_offered: bool,
    out_at: Option<f64>,
    won_offered: bool,
    won_at: Option<f64>,
}

impl ResultsScreen {
    pub fn shown(&self) -> bool {
        self.shown_at.is_some()
    }

    pub fn out_up(&self) -> bool {
        self.out_at.is_some()
    }

    pub fn won_up(&self) -> bool {
        self.won_at.is_some()
    }

    /// The seat played has won and plays on (the epilogue: ADR 0107), the plate up or not.
    pub fn won(&self) -> bool {
        self.won_offered && self.shown_at.is_none()
    }

    pub fn offer_win(&mut self, now: f64, won: bool) {
        if won && !self.won_offered && self.shown_at.is_none() {
            self.won_offered = true;
            self.won_at = Some(now);
            self.out_at = None;
        }
    }

    /// Esc in the epilogue: its guard begun anew.
    pub fn reopen_win(&mut self, now: f64) {
        if self.won() && self.won_at.is_none() {
            self.won_at = Some(now);
        }
    }

    /// Skipped to the result from the pause: the plate says how far it has got.
    pub fn reopen_out(&mut self, now: f64) {
        if self.out_offered && !self.shown() && !self.won() {
            self.out_at = Some(now);
        }
    }

    /// The out plate is offered once a match; `now` in seconds.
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
            self.won_at = None;
        }
    }

    pub fn ready(&self, now: f64) -> bool {
        match (self.shown_at, self.won_at.or(self.out_at)) {
            (Some(at), _) | (None, Some(at)) => now - at >= PRESS_GUARD,
            _ => false,
        }
    }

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
        if self.won_up() {
            let action = match press {
                ResultsPress::Pause | ResultsPress::Continue => ResultsAction::Continue,
                ResultsPress::Again | ResultsPress::Results => ResultsAction::Results,
                _ => return None,
            };
            self.won_at = None;
            return Some(action);
        }
        let action = match press {
            ResultsPress::Pause => ResultsAction::Watch,
            // The plate stays up to show how far the skip has got.
            ResultsPress::Skip => return Some(ResultsAction::Skip),
            ResultsPress::Again if !baking => ResultsAction::Again,
            ResultsPress::Menu => ResultsAction::Menu,
            _ => return None,
        };
        self.out_at = None;
        Some(action)
    }
}
