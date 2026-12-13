//! No match reads these, so the data hash leaves them out: a replay outlives any change to them.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;

#[derive(Clone, Debug)]
pub struct ReplayRules {
    /// Fewer seek faster and keep more: every 60 ticks of 8 seats is about 1 KB a match second.
    pub keyframe_every: i32,
    pub keep_newest: i32,
    /// Slowest first, as multiples of match time; the viewer starts at 1×.
    pub speeds: Vec<f64>,
}

impl Default for ReplayRules {
    fn default() -> Self {
        ReplayRules {
            keyframe_every: 60,
            keep_newest: 20,
            speeds: vec![0.25, 0.5, 1.0, 2.0, 4.0, 8.0],
        }
    }
}

impl ReplayRules {
    pub const DEFAULT_PATH: &str = "match/replay.json";

    pub fn load_default(data_root: &str) -> Result<ReplayRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::DEFAULT_PATH)?;
        RulesLoaders::read_replay_rules(&value, Self::DEFAULT_PATH)
    }
}
