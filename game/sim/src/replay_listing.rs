//! What a list of saved replays says of each one (R6, #214), read off the file's summary — its
//! ship, seed, seats, length and who won — and why one can no longer be played. Engine-free:
//! the menu only lays the words out, and dates them itself.
//!
//! Ported from the C# `ReplayListing.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::match_rules::MatchRules;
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
        todo!()
    }

    /// Who won: the local seat is "you", the rest bots by their number (BotNumber); the sea when the match ended with nobody dry; nobody yet when it was left before its end. In a match only watched no seat is "you".
    /// C# defaults: watched = false.
    pub fn winner_text(winner: i32, ended: bool, watched: bool) -> String {
        todo!()
    }

    /// The number the bot on a seat goes by, as the match named it: its seat after the local one, and in a match only watched Bot 1 on from the first seat. 0 for the local seat, which is no bot.
    pub fn bot_number(seat: i32, watched: bool) -> i32 {
        todo!()
    }

    /// The words for so many seats, the count still to be put in.
    pub fn seats_text(seats: i32) -> String {
        todo!()
    }

    /// Why a file cannot be played under the match rules, or "" when it can.
    pub fn reason(file: Option<&mut ReplayFile>, match_rules: &Arc<MatchRules>) -> String {
        todo!()
    }
}
