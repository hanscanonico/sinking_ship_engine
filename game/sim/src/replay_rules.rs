//! How a replay is played back (Data/match/replay.json): the numbers the timeline and the
//! viewer tune by. No match reads them, so a match's data hash leaves them out: a replay stays
//! playable whatever they become.
//!
//! Ported from the C# `ReplayRules.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

/// How a replay is played back (Data/match/replay.json): the numbers the timeline and the viewer tune by. No match reads them, so a match's data hash leaves them out: a replay stays playable whatever they become.
#[derive(Clone, Debug)]
pub struct ReplayRules {
    /// Ticks between the snapshots a timeline keeps to seek from (ReplayTimeline). Fewer ticks seek faster and keep more: a snapshot every 60 ticks of an 8-seat match is about a kilobyte a second of match.
    pub keyframe_every: i32,
    /// How many saved replays are kept: the newest so many, the rest pruned as one is saved (ReplayRecorder).
    pub keep_newest: i32,
    /// The speeds a replay is watched at, slowest first, as multiples of match time (ReplayClock); the viewer starts at 1×.
    pub speeds: Vec<f64>,
}

impl ReplayRules {
    /// The replay rules, under the Data folder.
    pub const DEFAULT_PATH: &str = "match/replay.json";

    pub fn load_default(data_root: &str) -> ReplayRules {
        todo!()
    }
}
