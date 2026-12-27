//! No match reads these, so the data hash leaves them out: a replay outlives any change to them.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;

#[derive(Clone, Debug)]
pub struct ReplayRules {
    pub keep_newest: i32,
}

impl Default for ReplayRules {
    fn default() -> Self {
        ReplayRules { keep_newest: 20 }
    }
}

impl ReplayRules {
    pub const DEFAULT_PATH: &str = "match/replay.json";

    pub fn load_default(data_root: &str) -> Result<ReplayRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::DEFAULT_PATH)?;
        RulesLoaders::read_replay_rules(&value, Self::DEFAULT_PATH)
    }
}
