//! The menu only lays these words out, and dates them itself.

use crate::match_rules::MatchRules;
use crate::match_transcript::MatchTranscript;
use crate::replay_file::ReplayFile;
use indexmap::IndexMap;
use std::sync::Arc;

pub struct ReplayListing;

impl ReplayListing {
    pub const MIDWAY: &str = "started mid-way, which no replay can rebuild";

    pub const CHANGED: &str = "the match data has changed since";

    pub const UNREADABLE: &str = "not a replay the game can read";

    /// `reason` is "" for a file that can be played.
    pub fn row(file: &ReplayFile, reason: &str) -> IndexMap<String, String> {
        let watched = file.choices.as_ref().expect("a replay's choices").watch;
        let mut row = IndexMap::new();
        row.insert("ship".to_string(), Self::capitalized(&file.ship));
        row.insert("seed".to_string(), format!("Seed {}", file.match_seed));
        row.insert(
            "seats".to_string(),
            format!("{}{}", file.seats, &Self::seats_text(file.seats)[2..]),
        );
        row.insert("length".to_string(), MatchTranscript::clock(file.ticks));
        row.insert(
            "winner".to_string(),
            Self::winner_text(file.winner, file.ended, watched),
        );
        row.insert("reason".to_string(), reason.to_string());
        row
    }

    /// The local seat is "you", never in a match only watched; the sea when nobody was dry.
    pub fn winner_text(winner: i32, ended: bool, watched: bool) -> String {
        if !ended {
            return "Left unfinished".to_string();
        }

        if winner < 0 {
            return "The sea won".to_string();
        }

        let bot = Self::bot_number(winner, watched);
        if bot == 0 {
            "You won".to_string()
        } else {
            format!("Bot {bot} won")
        }
    }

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

    /// As Godot capitalizes: each word between underscores its own, its first letter a capital.
    fn capitalized(name: &str) -> String {
        let mut text = String::with_capacity(name.len());
        let mut first = true;
        for glyph in name.chars() {
            if glyph == '_' {
                text.push(' ');
                first = true;
                continue;
            }

            if first {
                // As C#'s ToUpperInvariant for every letter a ship's name holds: one char for one.
                text.extend(glyph.to_uppercase());
            } else {
                text.push(glyph);
            }

            first = false;
        }

        text
    }
}
