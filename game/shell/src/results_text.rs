//! What the results say once the match has ended (the Unity game's ResultsText; the Godot
//! game's EndOverlay), from MatchStats and so from the events alone: the local seat's
//! verdict, or for a watcher who won; then a row a seat.

use std::sync::Arc;

use sim::match_stats::{MatchStats, SeatStats};
use sim::match_transcript::MatchTranscript;
use sim::player_state::Cause;
use sim::sim_text::SimText;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::outcome_classifier::OutcomeClassifier;

use crate::f;
use crate::hud_text::Words;
use crate::keys::KeyWords;

pub use crate::language::titled_english as titled;

/// The table's headings, in English: a seat's time in is the score.
pub const HEADINGS: [&str; 5] = ["Place", "Seat", "Survived", "Shoves landed", "Knock-outs"];

impl Words<'_> {
    /// The table's headings in the language: [`HEADINGS`].
    pub fn headed(&self) -> Vec<String> {
        HEADINGS
            .iter()
            .map(|heading| self.lang.t(heading))
            .collect()
    }

    /// The results' hint line: the keyboard's R or a pad's Start plays again and Q quits; on a pad only what plays again.
    pub fn results_hint(&self) -> String {
        hint_on(
            self,
            self.keys,
            "restart",
            "play again",
            "R or Start — play again   ·   Q — quit",
        )
    }

    /// The out plate's hint line: Esc watches on and R plays again; on a pad only what watches.
    pub fn out_hint(&self) -> String {
        hint_on(
            self,
            self.keys,
            "pause",
            "watch",
            "Esc — watch   ·   R — rematch",
        )
    }

    /// The win's plate's hint line: Esc plays on and R goes to the results; on a pad only what
    /// plays on.
    pub fn win_hint(&self) -> String {
        hint_on(
            self,
            self.keys,
            "pause",
            "continue",
            "Esc — continue   ·   R — results",
        )
    }

    /// The line over the match once its win's plate is closed: that it is won, and the key
    /// that brings the plate back for its results (ADR 0107).
    pub fn won_line(&self) -> String {
        let key = if self.keys.pad {
            format!("{} — {}", self.keys.word("pause"), self.lang.t("results"))
        } else {
            self.lang.t("Esc — results")
        };
        format!("{}   ·   {key}", self.lang.t("You won"))
    }

    /// The results' title: how long the local seat lasted and its place, or for a watcher (-1)
    /// who lasted longest — every match is played for survival (ADR 0056).
    pub fn title(&self, stats: &MatchStats, local_seat: i32) -> String {
        if local_seat < 0 {
            return self.watched(stats);
        }
        let mine = &stats.seats[local_seat as usize];
        self.survived(mine.dry_ticks, mine.place, mine.out_cause)
    }

    /// The title for a watcher: who lasted longest and how long.
    pub fn watched(&self, stats: &MatchStats) -> String {
        let mut first = Vec::new();
        let mut lasted = 0;
        for line in stats.standings() {
            if line.place == 1 {
                first.push(self.results_name(line.seat, true));
                lasted = line.dry_ticks;
            }
        }
        f!(
            self.lang,
            "Lasted longest: %s · %s",
            first.join(", "),
            MatchTranscript::clock(lasted)
        )
    }

    /// A seat's survival as its title says it, and " — sunk with her" after it where it went down inside her.
    pub fn survived(&self, ticks: i32, place: i32, cause: Cause) -> String {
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

    /// A seat's row: its place, its name, its time dry, shoves landed and knock-outs.
    pub fn row(&self, line: &SeatStats, watched: bool) -> [String; 5] {
        [
            self.ordinal(line.place),
            self.results_name(line.seat, watched),
            MatchTranscript::clock(line.dry_ticks),
            line.shoves_landed.to_string(),
            line.knockouts.to_string(),
        ]
    }

    /// The fate line under the table: her name, how her sinking ends and how much of it was
    /// played; "" while her sinking has no timeline.
    pub fn fate(&self, ship_name: &str, schedule: &Arc<SinkSchedule>, tick: i32) -> String {
        let Some(timeline) = schedule.timeline() else {
            return String::new();
        };
        let share = MatchTranscript::share_played(schedule, tick).clamp(0.0, 1.0) * 100.0;
        let share = SimText::fixed(share, 0);
        f!(
            self.lang,
            "%s · %s · %.0f%% of her sinking played",
            self.lang.titled(&ship_name.to_lowercase()),
            self.lang
                .t(&MatchTranscript::founders(&OutcomeClassifier::labels(
                    &timeline
                ))),
            share
        )
    }
}

fn hint_on(words: &Words, keys: &KeyWords, action: &str, what: &str, keyboard: &str) -> String {
    if keys.pad {
        format!("{} — {}", keys.word(action), words.lang.t(what))
    } else {
        words.lang.t(keyboard)
    }
}
