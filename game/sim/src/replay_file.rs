//! The file holds only choices and inputs (ADR 0057): the sim replays the log to show the match.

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

#[derive(Clone, Debug)]
pub struct ReplayFile {
    pub choices: Option<MatchChoices>,
    pub log: Option<Arc<InputLog>>,
    /// Unix time, as the recorder read it; never read here (no clock in the sim).
    pub recorded_at: i64,
    /// From here on, the summary a list shows.
    pub ship: String,
    pub match_seed: i64,
    pub seats: i32,
    pub ticks: i32,
    /// -1 for none (unfinished, or a draw).
    pub winner: i32,
    /// Whether it had its result when recorded, though play may have gone on (ADR 0107).
    pub ended: bool,
    /// 1 for a file from before the checkpoints, which is unverified.
    pub format: i32,
    /// As the game named itself; empty for format 1 or one recorded with no runner at hand.
    pub build: String,
    /// The digest every ten seconds and at the end; none for format 1 or no runner at hand.
    pub checkpoints: Vec<Checkpoint>,
}

impl Default for ReplayFile {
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

    /// 3: frames as runs (ADR 0062); 2: build and checkpoints (ADR 0057). 1 and 2 still read.
    pub const FORMAT: i32 = 3;

    /// Read and let be; an old goal's file reads but its data hash refuses to play (ADR 0056).
    pub const GONE_CHOICES: &'static [&'static str] = &["goal"];

    /// `at` is unix time.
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

    /// `build` is handed in, so no build of the sim depends on its commit.
    pub fn with_checkpoints(mut self, runner: &MatchRunner, build: &str) -> ReplayFile {
        self.checkpoints = runner.checkpoints();
        self.build = build.to_string();
        self
    }

    /// `None` when the choices no longer make a match.
    pub fn config(&mut self, match_rules: &Arc<MatchRules>) -> Option<Arc<MatchConfig>> {
        let choices = self.choices.as_mut().expect("a replay's choices");
        if !choices.problems(match_rules).is_empty() {
            return None;
        }

        choices.config(match_rules, None)
    }

    /// Refuses changed data, or a match started mid-way.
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

    pub fn replay_sources(&self) -> Vec<Box<dyn InputSource>> {
        self.log.as_ref().expect("a replay's log").replay_sources()
    }

    /// Choices are written by name (MatchChoices.Fields), then the log's own bytes.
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

    /// `None` for bytes cut short, garbled, of another layout or naming an unknown choice.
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// No checkpoints (format 1): nothing to hold it to.
    Unverified,
    /// Every checkpoint passed so far, some still ahead.
    Holding,
    Verified,
    /// The tick of the first checkpoint that differed: it went wrong in the ten seconds before.
    Diverged(i32),
}

#[derive(Clone, Debug)]
pub struct ReplayCheck {
    checkpoints: Vec<Checkpoint>,
    recorded_by: String,
    played_by: String,
    next: usize,
    diverged: Option<i32>,
}

impl ReplayCheck {
    pub fn of(file: &ReplayFile, build: &str) -> ReplayCheck {
        ReplayCheck {
            checkpoints: file.checkpoints.clone(),
            recorded_by: file.build.clone(),
            played_by: build.to_string(),
            next: 0,
            diverged: None,
        }
    }

    /// The diverging tick, once, at the first differing digest; one stepped past is skipped.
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

    /// Where the builds differ: likely why it diverged.
    pub fn builds(&self) -> String {
        if self.recorded_by == self.played_by || self.recorded_by.is_empty() {
            return String::new();
        }

        format!(
            " (recorded by {}, played by {})",
            self.recorded_by, self.played_by
        )
    }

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
