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
//! Ported from the C# `ReplayFile.cs`.

use crate::byte_cursor::ByteCursor;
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

impl Default for ReplayFile {
    /// C#'s `new ReplayFile()`.
    fn default() -> Self {
        ReplayFile {
            choices: None,
            log: None,
            recorded_at: 0,
            ship: String::new(),
            match_seed: 0,
            seats: 0,
            ticks: 0,
            winner: -1,
            ended: false,
        }
    }
}

impl ReplayFile {
    pub const MAGIC: &str = "SSRP";

    pub const FORMAT: i32 = 1;

    /// The choices a file of this format may name that there are no longer any of, read and let
    /// be: the goal, gone once every match was played for survival (ADR 0056). A file of the
    /// battle royale's reads, and its data hash, without survival's goal in it, refuses to play.
    pub const GONE_CHOICES: &'static [&'static str] = &["goal"];

    /// A replay of the match chosen made, stepped with an input log, recorded at unix time at; its summary read off them under the match rules.
    pub fn record(
        chosen: &MatchChoices,
        input_log: &InputLog,
        at: i64,
        match_rules: &Arc<MatchRules>,
    ) -> ReplayFile {
        let ship = chosen.ship_name(match_rules);
        ReplayFile {
            choices: Some(chosen.clone()),
            log: Some(Arc::new(input_log.clone())),
            recorded_at: at,
            ship,
            match_seed: input_log.match_seed,
            seats: input_log.seats,
            ticks: input_log.last_tick() - input_log.first_tick + 1,
            winner: -1,
            ended: false,
        }
    }

    /// The match the choices make under the match rules; null when they no longer make one.
    pub fn config(&mut self, match_rules: &Arc<MatchRules>) -> Option<Arc<MatchConfig>> {
        let choices = self.choices.as_mut().expect("a replay's choices");
        if !choices.problems(match_rules).is_empty() {
            return None;
        }

        choices.config(match_rules, None)
    }

    /// Whether this file plays the match it recorded: its choices still make a match, with the seed, seats and data the log was played under, from its first tick.
    pub fn playable(&mut self, match_rules: &Arc<MatchRules>) -> bool {
        match &self.log {
            Some(log) if self.choices.is_some() && log.first_tick == 0 => {}
            _ => return false,
        }

        let log = Arc::clone(self.log.as_ref().expect("a log"));
        match self.config(match_rules) {
            Some(made) => log.matches(&made),
            None => false,
        }
    }

    /// One input source per seat, answering the log's frames.
    pub fn replay_sources(&self) -> Vec<Box<dyn InputSource>> {
        self.log.as_ref().expect("a replay's log").replay_sources()
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut written = ByteCursor::new();
        written.put_bytes(Self::MAGIC.as_bytes());
        written.put_s32(Self::FORMAT);
        written.put_s64(self.recorded_at);
        written.put_string(&self.ship);
        written.put_s64(self.match_seed);
        written.put_s32(self.seats);
        written.put_s32(self.ticks);
        written.put_s32(self.winner);
        written.put_s32(if self.ended { 1 } else { 0 });
        let fields = self.choices.as_ref().expect("a replay's choices").fields();
        written.put_s32(fields.len() as i32);
        for (field, value) in &fields {
            written.put_string(field);
            written.put_var(value);
        }

        written.put_bytes(&self.log.as_ref().expect("a replay's log").to_bytes());
        written.bytes()
    }

    /// The file some bytes hold, as ToBytes wrote it; null for a buffer cut short, garbled, of another layout, or naming a choice there is none of. fixtures is the folder its choices find a tool's test fixtures in (MatchChoices.Fixtures), which no file keeps.
    /// C# defaults: fixtures = "".
    pub fn from_bytes(bytes: &[u8], fixtures: &str) -> Option<ReplayFile> {
        let mut read = ByteCursor::from_bytes(bytes);
        let magic = read.bytes_next();
        // C# reads the magic as ASCII, a byte past 127 as '?': never "SSRP" either way.
        if magic != Self::MAGIC.as_bytes() || read.s32() != Self::FORMAT {
            return None;
        }

        let mut file = ReplayFile {
            choices: None,
            log: None,
            recorded_at: read.s64(),
            ship: read.string(),
            match_seed: read.s64(),
            seats: read.s32(),
            ticks: read.s32(),
            winner: read.s32(),
            ended: read.s32() != 0,
        };
        let mut chosen = MatchChoices::new();
        chosen.fixtures = fixtures.to_string();
        let known = (chosen.fields().len() + Self::GONE_CHOICES.len()) as i32;
        let count = read.s32();
        if !read.ok || count < 0 || count > known {
            return None;
        }

        for _ in 0..count {
            let field = read.string();
            let value = read.variant();
            let value = value?;
            if read.ok && Self::GONE_CHOICES.contains(&field.as_str()) {
                continue;
            }

            if !read.ok || !chosen.set(&field, value) {
                return None;
            }
        }

        file.choices = Some(chosen);
        file.log = InputLog::from_bytes(&read.bytes_next()).map(Arc::new);
        if !read.ok || !read.at_end() || file.log.is_none() {
            return None;
        }

        Some(file)
    }
}
