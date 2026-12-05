//! What a list of saved replays says of each one (R6, #214), read off the file's summary — its
//! ship, seed, seats, length and who won — and why one can no longer be played. Engine-free:
//! the menu only lays the words out, and dates them itself.
//!
//! Ported from the C# `ReplayListing.cs`.

use crate::match_rules::MatchRules;
use crate::match_transcript::MatchTranscript;
use crate::replay_file::ReplayFile;
use indexmap::IndexMap;
use std::sync::Arc;

/// What a list of saved replays says of each one (R6, #214), read off the file's summary — its ship, seed, seats, length and who won — and why one can no longer be played. Engine-free: the menu only lays the words out, and dates them itself.
pub struct ReplayListing;

impl ReplayListing {
    pub const MIDWAY: &str = "started mid-way, which no replay can rebuild";

    pub const CHANGED: &str = "the match data has changed since";

    pub const UNREADABLE: &str = "not a replay the game can read";

    /// The words for a file: its ship, seed, seats, length as a clock and who won, and — when reason says why it cannot be played — that reason, else "".
    /// C# defaults: reason = "".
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

    /// Who won: the local seat is "you", the rest bots by their number (BotNumber); the sea when the match ended with nobody dry; nobody yet when it was left before its end. In a match only watched no seat is "you".
    /// C# defaults: watched = false.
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

    /// The number the bot on a seat goes by, as the match named it: its seat after the local one, and in a match only watched Bot 1 on from the first seat. 0 for the local seat, which is no bot.
    pub fn bot_number(seat: i32, watched: bool) -> i32 {
        if watched {
            seat + 1
        } else {
            seat
        }
    }

    /// The words for so many seats, the count still to be put in.
    pub fn seats_text(seats: i32) -> String {
        if seats == 1 {
            "%d seat".to_string()
        } else {
            "%d seats".to_string()
        }
    }

    /// Why a file cannot be played under the match rules, or "" when it can.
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

    /// A ship's name as a title, as the Godot engine capitalizes one: each word between underscores its own, its first letter a capital.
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
                // C#'s char.ToUpperInvariant: one char for one, as Rust's to_uppercase is
                // for every letter a ship's name holds.
                text.extend(glyph.to_uppercase());
            } else {
                text.push(glyph);
            }

            first = false;
        }

        text
    }
}
