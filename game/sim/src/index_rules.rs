//! The spatial index's cells (SpatialIndex, SH18), in metres; the numbers live in
//! Data/sim/index.json. They are meant to change how fast the sim answers, not what: but some
//! answers come in their cells' order, so a match's data hash takes them in (ADR 0057). A side
//! of infinity makes a grid of one cell, and a band of infinity one band — every query a scan
//! of everything, as before the index.
//!
//! Ported from the C# `IndexRules.cs`, whole.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;

/// The spatial index's cells (SpatialIndex, SH18), in metres; the numbers live in Data/sim/index.json. A side of infinity makes a grid of one cell, and a band of infinity one band — every query a scan of everything, as before the index.
#[derive(Clone, Debug)]
pub struct IndexRules {
    /// The side of a cell of the grid each Surfaces keeps of its surfaces and railings.
    pub surface_cell: f64,
    /// The height of a band of that grid: a query meets only the surfaces and railings whose heights reach the bands its own do.
    pub surface_band: f64,
    /// How many of that grid's cells a query may reach before it is handed every surface instead, a scan cheaper than gathering so many: a long sight line's.
    pub scan_over: f64,
    /// The side of a cell of the grid a piece's bodies are put on to find who touches whom and who a shove could reach.
    pub body_cell: f64,
}

impl Default for IndexRules {
    /// The C# field initializers; C#'s own default where there is none.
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

    /// The Data folder's grid (`sim/index.json`).
    pub fn load_default(data_root: &str) -> Result<IndexRules, DataError> {
        let value = DataFiles::new(data_root).file(Self::RULES_PATH)?;
        RulesLoaders::read_index_rules(&value, Self::RULES_PATH)
    }

    /// Every reason these cells cannot serve; empty when they can. Infinity is a side.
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
