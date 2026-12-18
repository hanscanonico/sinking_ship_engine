//! A replay opened, played and sought in, held to its checkpoints at every step (ADR 0137).

use crate::input_log::InputLog;
use crate::input_source::InputSource;
use crate::match_config::MatchConfig;
use crate::match_rules::MatchRules;
use crate::match_runner::MatchRunner;
use crate::match_setup::{MatchSetup, Ready, Warm};
use crate::match_sim::MatchSim;
use crate::match_transcript::MatchTranscript;
use crate::replay_file::ReplayFile;
use crate::replay_listing::ReplayListing;
use crate::shape_warmer::Rest;
use crate::sim_event::SimEvent;
use crate::snapshot_digest::{Checkpoint, SnapshotDigest};
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unplayable {
    Unreadable,
    /// Its log starts after tick 0.
    Midway,
    /// Its choices no longer make a match, or not the one its log was played under.
    Changed,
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

/// A replay whose choices make the match its log was played under, nothing made yet.
pub struct Replay {
    file: Arc<ReplayFile>,
    config: Arc<MatchConfig>,
    /// The game playing it, named by the caller (ADR 0057).
    build: String,
}

impl Replay {
    pub fn read(bytes: &[u8], rules: &Arc<MatchRules>, build: &str) -> Result<Replay, Unplayable> {
        let file = ReplayFile::from_bytes(bytes, "").ok_or(Unplayable::Unreadable)?;
        Self::open(file, rules, build)
    }

    pub fn open(
        mut file: ReplayFile,
        rules: &Arc<MatchRules>,
        build: &str,
    ) -> Result<Replay, Unplayable> {
        let config = file.made(rules)?;
        Ok(Self::of(file, config, build))
    }

    /// `config` made already from its choices, as `ReplayTimeline` is handed it.
    pub(crate) fn of(file: ReplayFile, config: Arc<MatchConfig>, build: &str) -> Replay {
        Replay {
            file: Arc::new(file),
            config,
            build: build.to_string(),
        }
    }

    pub fn file(&self) -> &Arc<ReplayFile> {
        &self.file
    }

    pub fn config(&self) -> &Arc<MatchConfig> {
        &self.config
    }

    /// Before it is played: the match just played lends its sinking, baked already.
    pub fn share_sinking(&mut self, played: &MatchConfig) {
        if let Some(mine) = Arc::get_mut(&mut self.config) {
            mine.share_sinking(Some(played));
        }
    }

    /// Every seat fed from its log, in seat order.
    pub fn sources(&self) -> Vec<Box<dyn InputSource>> {
        self.file.replay_sources()
    }

    /// `Warm::Ahead`'s rest handed back for the host to build aside (ADR 0131).
    pub fn play(&self, warm: Warm) -> (ReplayedMatch, Option<Rest>) {
        self.play_on(MatchSetup::given(self.sources()).warm(warm))
    }

    /// Through a host's own setup of `sources` (a tool's shadow bots), its warming and spread.
    pub fn play_on(&self, setup: MatchSetup<'_>) -> (ReplayedMatch, Option<Rest>) {
        let Ready { runner, rest } = setup.make(&self.config);
        let log = self.file.log.as_ref().expect("a replay's log");
        let check = ReplayCheck::of(&self.file, &self.build);
        (ReplayedMatch::of(runner, log.last_tick() + 1, check), rest)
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

#[derive(Default)]
pub struct Stepped {
    pub events: Vec<SimEvent>,
    /// Told once, at the step of the first checkpoint that differs.
    pub diverged: Option<i32>,
}

/// The state at a tick it stepped through, with the digest as it stood there.
struct Keyframe {
    tick: i32,
    snapshot: Arc<Snapshot>,
    digest: SnapshotDigest,
}

pub struct ReplayedMatch {
    runner: MatchRunner,
    check: ReplayCheck,
    /// One past its log's last tick.
    end: i32,
    /// 0: only the first; a seek back then steps from the start.
    every: i32,
    keyframes: Vec<Keyframe>,
}

impl ReplayedMatch {
    /// A log alone (the soak's, a test's) under the config it was played by, held to where it stood.
    pub fn of_log(log: &Arc<InputLog>, config: &Arc<MatchConfig>, stood: Checkpoint) -> Self {
        let Ready { runner, .. } = MatchSetup::given(log.replay_sources())
            .warm(Warm::Cold)
            .make(config);
        let check = ReplayCheck {
            checkpoints: vec![stood],
            recorded_by: String::new(),
            played_by: String::new(),
            next: 0,
            diverged: None,
        };
        Self::of(runner, log.last_tick() + 1, check)
    }

    fn of(runner: MatchRunner, end: i32, check: ReplayCheck) -> Self {
        let mut replayed = ReplayedMatch {
            runner,
            check,
            end,
            every: 0,
            keyframes: Vec::new(),
        };
        replayed.keep();
        replayed
    }

    /// For a seek back: the state kept each `ticks` stepped through, from here on.
    pub fn keyframes_every(&mut self, ticks: i32) {
        self.every = ticks.max(0);
    }

    /// The next to be stepped.
    pub fn tick(&self) -> i32 {
        self.runner.tick()
    }

    /// One past its log's last frame.
    pub fn end(&self) -> i32 {
        self.end
    }

    /// The log used up, or the match over: it steps no further, whatever frames remain.
    pub fn done(&self) -> bool {
        self.runner.is_over() || self.tick() >= self.end
    }

    pub fn sim(&self) -> &MatchSim {
        &self.runner.sim
    }

    pub fn runner(&self) -> &MatchRunner {
        &self.runner
    }

    pub fn digest(&self) -> &str {
        self.runner.digest.hex()
    }

    pub fn step(&mut self) -> Stepped {
        if self.done() {
            return Stepped::default();
        }

        let events = self.runner.step();
        let diverged = self
            .check
            .check(self.runner.tick(), self.runner.digest.hex());
        self.keep();
        Stepped { events, diverged }
    }

    /// Every step to its end, events dropped.
    pub fn play_out(&mut self) -> Verdict {
        while !self.done() {
            self.step();
        }

        self.verdict()
    }

    /// From here or the latest keyframe at or before it, whichever is nearer; events dropped.
    pub fn seek(&mut self, tick: i32) {
        let to = tick.clamp(self.keyframes[0].tick, self.end);
        let from = self
            .keyframes
            .iter()
            .rev()
            .find(|kept| kept.tick <= to)
            .expect("the first keyframe");
        if to < self.tick() || from.tick > self.tick() {
            let snapshot = Arc::clone(&from.snapshot);
            self.runner.resume(&snapshot, from.digest.clone());
        }

        while self.tick() < to && !self.done() {
            self.step();
        }
    }

    /// Put where another replay of its match stood, its digest as it was there (ADR 0202).
    pub fn resume(&mut self, stood: &Snapshot, digest: SnapshotDigest) {
        self.runner.resume(stood, digest);
        self.keep();
    }

    /// Of the furthest it was stepped: a checkpoint passed is never held again after a seek back.
    pub fn verdict(&self) -> Verdict {
        self.check.verdict()
    }

    /// Where the builds differ: likely why it diverged.
    pub fn builds(&self) -> String {
        self.check.builds()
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

    /// The first always; only at the furthest tick stepped, so they stay in order.
    fn keep(&mut self) {
        let tick = self.tick();
        let due = self.keyframes.is_empty() || (self.every > 0 && tick % self.every == 0);
        if !due || self.keyframes.last().is_some_and(|kept| kept.tick >= tick) {
            return;
        }

        self.keyframes.push(Keyframe {
            tick,
            snapshot: Arc::clone(&self.runner.snapshot),
            digest: self.runner.digest.clone(),
        });
    }
}

#[derive(Clone, Debug)]
struct ReplayCheck {
    checkpoints: Vec<Checkpoint>,
    recorded_by: String,
    played_by: String,
    next: usize,
    diverged: Option<i32>,
}

impl ReplayCheck {
    fn of(file: &ReplayFile, build: &str) -> ReplayCheck {
        ReplayCheck {
            checkpoints: file.checkpoints.clone(),
            recorded_by: file.build.clone(),
            played_by: build.to_string(),
            next: 0,
            diverged: None,
        }
    }

    /// The diverging tick, once, at the first differing digest; one stepped past is skipped.
    fn check(&mut self, tick: i32, digest: &str) -> Option<i32> {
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

    fn verdict(&self) -> Verdict {
        match self.diverged {
            Some(tick) => Verdict::Diverged(tick),
            None if self.checkpoints.is_empty() => Verdict::Unverified,
            None if self.next >= self.checkpoints.len() => Verdict::Verified,
            None => Verdict::Holding,
        }
    }

    fn builds(&self) -> String {
        if self.recorded_by == self.played_by || self.recorded_by.is_empty() {
            return String::new();
        }

        format!(
            " (recorded by {}, played by {})",
            self.recorded_by, self.played_by
        )
    }
}
