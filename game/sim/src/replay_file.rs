//! A finished match kept to be watched again (R1, #209): the choices it was built from
//! (MatchChoices), every frame it was stepped with (InputLog), when it was recorded, and a
//! summary for a list. A replay is the sim run again from the log (D4), so the file carries
//! nothing of what happened — the same seed and frames make it again. Playable() refuses a file
//! whose data changed, or whose match started mid-way (a jump, which the choices cannot
//! rebuild): never replayed wrong. The bytes: Magic and Format, the recorded-at time, the
//! summary, from format 2 the build and the digest's checkpoints (ADR 0057), every choice by
//! name (MatchChoices.Fields), then the log's own bytes (InputLog.ToBytes: from format 3, its
//! runs). The Godot game reads the default match's data where it is given no rules; the sim has
//! no Data folder of its own, so the match rules are always given.
//!
//! Ported from the C# `ReplayFile.cs`; the build, the checkpoints and the runs are the port's own.

use crate::byte_cursor::ByteCursor;
use crate::input_log::InputLog;
use crate::input_source::InputSource;
use crate::match_choices::MatchChoices;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchRules;
use crate::match_runner::MatchRunner;
use crate::match_transcript::MatchTranscript;
use crate::snapshot_digest::Checkpoint;
use std::sync::Arc;

/// A finished match kept to be watched again (R1, #209): the choices it was built from (MatchChoices), every frame it was stepped with (InputLog), when it was recorded, and a summary for a list. A replay is the sim run again from the log (D4), so the file carries nothing of what happened but the digest's checkpoints, which tell where a replay stops making it (ReplayCheck).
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
    /// The layout it was read from: 1 for a file of before the checkpoints, which is unverified.
    pub format: i32,
    /// The build that recorded it, as the game named itself (with_checkpoints); empty for a file
    /// of format 1, or one recorded with no runner at hand.
    pub build: String,
    /// The digest every ten seconds of the log and where it ended, as recorded; none for a
    /// file of format 1, or one recorded with no runner at hand.
    pub checkpoints: Vec<Checkpoint>,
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
            format: Self::FORMAT,
            build: String::new(),
            checkpoints: Vec::new(),
        }
    }
}

impl ReplayFile {
    pub const MAGIC: &str = "SSRP";

    /// 3 from when its log kept its frames as runs and a crowd's match could be kept (ADR 0062);
    /// 2 from when a file kept its build and its digest's checkpoints (ADR 0057). 1 and 2 still read.
    pub const FORMAT: i32 = 3;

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
            format: Self::FORMAT,
            build: String::new(),
            checkpoints: Vec::new(),
        }
    }

    /// The file with the digest's checkpoints of the runner that played its log, and the build
    /// that played it as the game names itself: a value handed in, so no build of the sim
    /// depends on its commit.
    pub fn with_checkpoints(mut self, runner: &MatchRunner, build: &str) -> ReplayFile {
        self.checkpoints = runner.checkpoints();
        self.build = build.to_string();
        self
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
        written.put_string(&self.build);
        written.put_s32(self.checkpoints.len() as i32);
        for checkpoint in &self.checkpoints {
            written.put_s32(checkpoint.tick);
            written.put_string(&checkpoint.digest);
        }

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
        if magic != Self::MAGIC.as_bytes() {
            return None;
        }

        let format = read.s32();
        if !(1..=Self::FORMAT).contains(&format) {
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
            format,
            build: String::new(),
            checkpoints: Vec::new(),
        };
        if format >= 2 {
            file.build = read.string();
            let count = read.s32();
            if !read.ok || count < 0 {
                return None;
            }

            for _ in 0..count {
                let tick = read.s32();
                let digest = read.string();
                if !read.ok {
                    return None;
                }

                file.checkpoints.push(Checkpoint { tick, digest });
            }
        }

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

/// How a replay played again stands against the checkpoints it was recorded with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// A file with no checkpoints (format 1): nothing to hold it to.
    Unverified,
    /// Every checkpoint passed so far, some still ahead.
    Holding,
    /// Every checkpoint passed.
    Verified,
    /// The first checkpoint whose digest differed, by its tick: it went wrong in the ten
    /// seconds before.
    Diverged(i32),
}

/// A replay's checkpoints, met one by one as it is played again: the runner is asked after
/// each step (Check), and the verdict says how far it has held.
#[derive(Clone, Debug)]
pub struct ReplayCheck {
    checkpoints: Vec<Checkpoint>,
    /// The build that recorded the file, and the one playing it again.
    recorded_by: String,
    played_by: String,
    next: usize,
    diverged: Option<i32>,
}

impl ReplayCheck {
    /// A file's checkpoints, to be held to the match a build plays again (named as the game
    /// names itself).
    pub fn of(file: &ReplayFile, build: &str) -> ReplayCheck {
        ReplayCheck {
            checkpoints: file.checkpoints.clone(),
            recorded_by: file.build.clone(),
            played_by: build.to_string(),
            next: 0,
            diverged: None,
        }
    }

    /// Holds a runner standing at a tick, with its digest, to the checkpoint of that tick;
    /// the tick it diverged at, once, the first time one differs. A checkpoint stepped past
    /// unasked is skipped, not failed.
    pub fn check(&mut self, tick: i32, digest: &str) -> Option<i32> {
        while self
            .checkpoints
            .get(self.next)
            .is_some_and(|checkpoint| checkpoint.tick < tick)
        {
            self.next += 1;
        }

        let checkpoint = self.checkpoints.get(self.next)?;
        if checkpoint.tick != tick {
            return None;
        }

        self.next += 1;
        if checkpoint.digest == digest || self.diverged.is_some() {
            return None;
        }

        self.diverged = Some(tick);
        self.diverged
    }

    /// Check, of a runner after a step.
    pub fn check_runner(&mut self, runner: &MatchRunner) -> Option<i32> {
        self.check(runner.tick(), runner.digest.hex())
    }

    pub fn verdict(&self) -> Verdict {
        match self.diverged {
            Some(tick) => Verdict::Diverged(tick),
            None if self.checkpoints.is_empty() => Verdict::Unverified,
            None if self.next >= self.checkpoints.len() => Verdict::Verified,
            None => Verdict::Holding,
        }
    }

    /// The builds that recorded it and play it, where they differ: likely why it diverged.
    pub fn builds(&self) -> String {
        if self.recorded_by == self.played_by || self.recorded_by.is_empty() {
            return String::new();
        }

        format!(
            " (recorded by {}, played by {})",
            self.recorded_by, self.played_by
        )
    }

    /// The words a player is shown of it, where there is something to say: that it diverged
    /// and when, or that it cannot be checked.
    pub fn notice(&self) -> Option<String> {
        match self.verdict() {
            Verdict::Diverged(tick) => Some(format!(
                "This replay diverged at {}: it no longer plays the match recorded{}",
                MatchTranscript::clock(tick),
                self.builds()
            )),
            Verdict::Unverified => Some("An older replay: what it shows is unverified".into()),
            Verdict::Holding | Verdict::Verified => None,
        }
    }
}
