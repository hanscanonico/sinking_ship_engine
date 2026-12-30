//! What the results say, from the events alone (the Unity ResultsText; the Godot EndOverlay).

use std::sync::Arc;

use sim::match_stats::{MatchStats, SeatStats};
use sim::match_transcript::MatchTranscript;
use sim::player_state::Cause;
use sim::sim_text::SimText;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::outcome_classifier::OutcomeClassifier;

use crate::f;
use crate::hud_text::Words;
use crate::keys::{Action, KeyWords};

pub use crate::language::titled_english as titled;

/// In English: a seat's time in is the score.
pub const HEADINGS: [&str; 5] = ["Place", "Seat", "Survived", "Shoves landed", "Knock-outs"];

impl Words<'_> {
    pub fn headed(&self) -> Vec<String> {
        HEADINGS
            .iter()
            .map(|heading| self.lang.t(heading))
            .collect()
    }

    /// On a pad only what plays again.
    pub fn results_hint(&self) -> String {
        let (what, keyboard) = if self.seats.online {
            ("back to room", "R or Start — back to room")
        } else {
            ("play again", "R or Start — play again")
        };
        hint_on(self, self.keys, Action::Restart, what, keyboard)
    }

    /// A server's match offers no rematch.
    pub fn out_hint(&self) -> String {
        let keyboard = if self.seats.online {
            "Esc — watch"
        } else {
            "Esc — watch   ·   R — rematch"
        };
        hint_on(self, self.keys, Action::Pause, "watch", keyboard)
    }

    pub fn win_hint(&self) -> String {
        hint_on(
            self,
            self.keys,
            Action::Pause,
            "continue",
            "Esc — continue   ·   R — results",
        )
    }

    /// Over the match once its win's plate is closed, with the key that brings it back (ADR 0107).
    pub fn won_line(&self) -> String {
        let key = if self.keys.pad {
            format!(
                "{} — {}",
                self.keys.word(Action::Pause),
                self.lang.t("results")
            )
        } else {
            self.lang.t("Esc — results")
        };
        format!("{}   ·   {key}", self.lang.t("You won"))
    }

    /// For a watcher (-1), who lasted longest: every match is played for survival (ADR 0056).
    pub fn title(&self, stats: &MatchStats, local_seat: i32) -> String {
        if local_seat < 0 {
            return self.watched(stats);
        }
        let mine = &stats.seats[local_seat as usize];
        self.survived(stats.on_clock(mine.dry_ticks), mine.place, mine.out_cause)
    }

    pub fn watched(&self, stats: &MatchStats) -> String {
        let mut first = Vec::new();
        let mut lasted = 0;
        for line in stats.standings() {
            if line.place == 1 {
                first.push(self.results_name(line.seat, true));
                lasted = stats.on_clock(line.dry_ticks);
            }
        }
        f!(
            self.lang,
            "Lasted longest: %s · %s",
            first.join(", "),
            MatchTranscript::clock(lasted)
        )
    }

    fn survived(&self, ticks: i32, place: i32, cause: Cause) -> String {
        let title = f!(
            self.lang,
            "Survived %s · %s",
            MatchTranscript::clock(ticks),
            self.ordinal(place)
        );
        if cause == Cause::WithHer {
            title + &self.lang.t(" — sunk with her")
        } else {
            title
        }
    }

    pub fn row(&self, stats: &MatchStats, line: &SeatStats, watched: bool) -> [String; 5] {
        [
            self.ordinal(line.place),
            self.results_name(line.seat, watched),
            MatchTranscript::clock(stats.on_clock(line.dry_ticks)),
            line.shoves_landed.to_string(),
            line.knockouts.to_string(),
        ]
    }

    /// "" while her sinking has no timeline.
    pub fn fate(&self, ship_name: &str, schedule: &Arc<SinkSchedule>, tick: i32) -> String {
        let Some(timeline) = schedule.timeline() else {
            return String::new();
        };
        let share = MatchTranscript::share_played(schedule, tick).clamp(0.0, 1.0) * 100.0;
        let share = SimText::fixed(share, 0);
        let end = f!(
            self.lang,
            "%s · %s · %.0f%% of her sinking played",
            self.lang.titled(&ship_name.to_lowercase()),
            self.lang
                .t(&MatchTranscript::founders(&OutcomeClassifier::labels(
                    &timeline
                ))),
            share
        );
        match MatchTranscript::wounds_told(schedule) {
            Some((told, holed)) => format!("{} {end}", self.wounds(&told, holed)),
            None => end,
        }
    }

    /// "Struck head-on, her bow crushed; her seams sprang: 3 compartments open." (ADR 0146)
    pub fn wounds(&self, told: &[String], holed: usize) -> String {
        let causes: Vec<String> = told.iter().map(|cause| self.lang.t(cause)).collect();
        let causes = crate::language::capital(&causes.join(self.lang.semicolon()));
        if holed == 1 {
            f!(self.lang, "%s: 1 compartment open.", causes)
        } else {
            f!(self.lang, "%s: %d compartments open.", causes, holed)
        }
    }
}

fn hint_on(words: &Words, keys: &KeyWords, action: Action, what: &str, keyboard: &str) -> String {
    if keys.pad {
        format!("{} — {}", keys.word(action), words.lang.t(what))
    } else {
        words.lang.t(keyboard)
    }
}
