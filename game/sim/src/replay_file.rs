//! A finished match kept to be watched again (R1, #209): the choices it was built from
//! (MatchChoices), every frame it was stepped with (InputLog), when it was recorded, and a
//! summary for a list. A replay is the sim run again from the log (D4), so the file carries
//! nothing of what happened — the same seed and frames make it again. Playable() refuses a file
//! whose data changed, or whose match started mid-way (a jump, which the choices cannot
//! rebuild): never replayed wrong. The bytes: Magic and Format, the recorded-at time, the
//! summary, every choice by name (MatchChoices.Fields), then the log's own bytes
//! (InputLog.ToBytes). The Godot game reads the default match's data where it is given no
//! rules; the sim has no Data folder of its own, so the match rules are always given.
//!
//! Ported from the C# `ReplayFile.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::input_log::InputLog;
use crate::input_source::InputSource;
use crate::match_choices::MatchChoices;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchRules;
use std::sync::Arc;

/// A finished match kept to be watched again (R1, #209): the choices it was built from (MatchChoices), every frame it was stepped with (InputLog), when it was recorded, and a summary for a list. A replay is the sim run again from the log (D4), so the file carries nothing of what happened — the same seed and frames make it again. Playable() refuses a file whose data changed, or whose match started mid-way (a jump, which the choices cannot rebuild): never replayed wrong. The bytes: Magic and Format, the recorded-at time, the summary, every choice by name (MatchChoices.Fields), then the log's own bytes (InputLog.ToBytes). The Godot game reads the default match's data where it is given no rules; the sim has no Data folder of its own, so the match rules are always given.
#[derive(Clone, Debug)]
pub struct ReplayFile {
    pub choices: Option<MatchChoices>,
    pub log: Option<Arc<InputLog>>,
    /// Unix time, as the recorder read it — never read here (no clock in the sim).
    pub recorded_at: i64,
    /// The summary a list shows.
    pub ship: String,
    pub match_seed: i64,
    pub seats: i32,
    pub ticks: i32,
    /// The seat that won, or -1 for none (unfinished, or a draw).
    pub winner: i32,
    /// Whether the match had ended when it was recorded, or was left early.
    pub ended: bool,
}

impl ReplayFile {
    pub const MAGIC: &str = "SSRP";

    pub const FORMAT: i32 = 1;

    /// A replay of the match chosen made, stepped with an input log, recorded at unix time at; its summary read off them under the match rules.
    pub fn record(
        chosen: &MatchChoices,
        input_log: &InputLog,
        at: i64,
        match_rules: &Arc<MatchRules>,
    ) -> ReplayFile {
        todo!()
    }

    /// The match the choices make under the match rules; null when they no longer make one.
    pub fn config(&mut self, match_rules: &Arc<MatchRules>) -> Option<Arc<MatchConfig>> {
        todo!()
    }

    /// Whether this file plays the match it recorded: its choices still make a match, with the seed, seats and data the log was played under, from its first tick.
    pub fn playable(&mut self, match_rules: &Arc<MatchRules>) -> bool {
        todo!()
    }

    /// One input source per seat, answering the log's frames.
    pub fn replay_sources(&self) -> Vec<Box<dyn InputSource>> {
        todo!()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        todo!()
    }

    /// The file some bytes hold, as ToBytes wrote it; null for a buffer cut short, garbled, of another layout, or naming a choice there is none of. fixtures is the folder its choices find a tool's test fixtures in (MatchChoices.Fixtures), which no file keeps.
    /// C# defaults: fixtures = "".
    pub fn from_bytes(bytes: &[u8], fixtures: &str) -> Option<ReplayFile> {
        todo!()
    }
}
