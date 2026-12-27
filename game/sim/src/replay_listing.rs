//! The menu only lays these words out, and dates them itself.

use crate::match_rules::MatchRules;
use crate::replay_file::{ReplayFile, Unplayable};
use std::sync::Arc;

pub struct ReplayListing;

impl ReplayListing {
    pub const MIDWAY: &str = "started mid-way, which no replay can rebuild";

    pub const CHANGED: &str = "the match data has changed since";

    pub const UNREADABLE: &str = "not a replay the game can read";

    /// As the match named it: Bot 1 the seat after the local one (or seat 0 when watched).
    pub fn bot_number(seat: i32, watched: bool) -> i32 {
        if watched {
            seat + 1
        } else {
            seat
        }
    }

    /// The count still to be put in.
    pub fn seats_text(seats: i32) -> String {
        if seats == 1 {
            "%d seat".to_string()
        } else {
            "%d seats".to_string()
        }
    }

    /// "" when it can be played.
    pub fn reason(file: Option<&mut ReplayFile>, match_rules: &Arc<MatchRules>) -> String {
        let Some(file) = file else {
            return Self::UNREADABLE.to_string();
        };
        let Some(log) = file.log.clone() else {
            return Self::UNREADABLE.to_string();
        };
        if file.choices.is_none() {
            return Self::UNREADABLE.to_string();
        }

        if log.first_tick != 0 {
            return Self::MIDWAY.to_string();
        }

        if !file.playable(match_rules) {
            return Self::CHANGED.to_string();
        }

        String::new()
    }
}

impl Unplayable {
    /// As the Replays list words it.
    pub fn reason(self) -> &'static str {
        match self {
            Unplayable::Unreadable => ReplayListing::UNREADABLE,
            Unplayable::Midway => ReplayListing::MIDWAY,
            Unplayable::Changed => ReplayListing::CHANGED,
        }
    }
}
