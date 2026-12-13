//! Some answers come in their cells' order, so a match's data hash takes these in (ADR 0057).

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;

/// Metres; a side of infinity makes one cell, a scan of everything as before the index.
#[derive(Clone, Debug)]
pub struct IndexRules {
    pub surface_cell: f64,
    pub surface_band: f64,
    /// Cells a query may reach before it is handed every surface instead: a long sight line's.
    pub scan_over: f64,
    pub body_cell: f64,
}

impl Default for IndexRules {
    fn default() -> Self {
        IndexRules {
            surface_cell: 0.0,
            surface_band: 0.0,
            scan_over: 0.0,
            body_cell: 0.0,
        }
    }
}

impl IndexRules {
    pub const RULES_PATH: &str = "sim/index.json";

    pub fn load_default(data_root: &str) -> Result<IndexRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        RulesLoaders::read_index_rules(&value, Self::RULES_PATH)
    }

    /// Infinity is a side.
    pub fn problems(&self) -> Vec<String> {
        let sides = [
            self.surface_cell,
            self.surface_band,
            self.scan_over,
            self.body_cell,
        ];
        if sides.iter().all(|&side| side > 0.0) {
            Vec::new()
        } else {
            vec!["index: every cell, band and scan must be positive".to_string()]
        }
    }
}
