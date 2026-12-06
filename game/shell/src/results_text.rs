//! What the results say once the match has ended (the Unity game's ResultsText; the Godot
//! game's EndOverlay), from MatchStats and so from the events alone (D5): the local seat's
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

/// The table's headings, in English.
pub const HEADINGS: [&str; 5] = ["Place", "Seat", "Time dry", "Shoves landed", "Knock-outs"];

/// The same under survival, where a seat's time in is the score.
pub const SURVIVAL_HEADINGS: [&str; 5] =
    ["Place", "Seat", "Survived", "Shoves landed", "Knock-outs"];

impl Words<'_> {
    /// The table's headings in the language: [`HEADINGS`], or [`SURVIVAL_HEADINGS`] under survival.
    pub fn headed(&self, survival: bool) -> Vec<String> {
        let english = if survival {
            &SURVIVAL_HEADINGS
        } else {
            &HEADINGS
        };
        english.iter().map(|heading| self.lang.t(heading)).collect()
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

    /// The results' title: how the match ended for the local seat — under survival how long
    /// it lasted —, or for a watcher (-1) who won it.
    pub fn title(
        &self,
        stats: &MatchStats,
        local_seat: i32,
        survival: bool,
        aboard: bool,
    ) -> String {
        if local_seat < 0 {
            return self.watched(stats, survival);
        }
        let mine = &stats.seats[local_seat as usize];
        let gone = self.out_word(mine.out_cause, aboard);
        if survival {
            return self.survived(mine.dry_ticks, mine.place, mine.out_cause);
        }
        if stats.winner == local_seat {
            return self.lang.t("Last one dry!");
        }
        if stats.seats.len() == 1 {
            return f!(
                self.lang,
                "%s — you stayed dry %s",
                gone,
                MatchTranscript::clock(mine.dry_ticks)
            );
        }
        if stats.winner == -1 && mine.place == 1 {
            return self.lang.t("The sea wins — nobody stays dry");
        }
        let mut title = f!(
            self.lang,
            "%s — %s of %d",
            gone,
            self.ordinal(mine.place),
            stats.seats.len()
        );
        // A shove long before she went is no shove over the side.
        if mine.out_by >= 0 && mine.out_cause != Cause::WithHer {
            title += &f!(
                self.lang,
                " — shoved by %s",
                self.results_name(mine.out_by, false)
            );
        }
        title
    }

    /// The title for a watcher: the last one dry, or that nobody stayed dry; under survival
    /// who lasted longest and how long.
    pub fn watched(&self, stats: &MatchStats, survival: bool) -> String {
        if !survival {
            return if stats.winner == -1 {
                self.lang.t("The sea wins — nobody stays dry")
            } else {
                f!(
                    self.lang,
                    "Last one dry: %s",
                    self.results_name(stats.winner, true)
                )
            };
        }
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
