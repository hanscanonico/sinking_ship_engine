//! The menu's default match (Data/match/*.json); the seat counts it takes are its ship's.

use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct MatchRules {
    pub seats: i32,
    /// Seats 0…humans-1 are played locally; the rest are bots of bot_tier.
    pub humans: i32,
    /// A BotProfile under Data/bots/, by file name.
    pub bot_tier: String,
    /// Seconds frozen before the brawl starts.
    pub countdown: f64,
    pub rules: Option<Arc<BrawlRules>>,
    pub ship: Option<Arc<ShipLayout>>,
    pub sinking: Option<Arc<SinkScenario>>,
    /// A fast match's sinking: her paced clock, limits too, this many times quicker.
    pub fast_clock: f64,
    /// Checked by MatchConfig.Problems; `None` for matches without bonuses.
    pub bonus_rules: Option<Arc<BonusRules>>,
    /// Where a match made of these reads the rest of its data (MatchConfig.DataRoot); no number.
    pub data_root: String,
}

impl Default for MatchRules {
    fn default() -> Self {
        MatchRules {
            seats: 0,
            humans: 0,
            bot_tier: String::new(),
            countdown: 0.0,
            rules: Default::default(),
            ship: Default::default(),
            sinking: Default::default(),
            fast_clock: 2.0,
            bonus_rules: Default::default(),
            data_root: String::new(),
        }
    }
}

impl MatchRules {
    pub const DEFAULT_PATH: &str = "match/default.json";

    /// Each resource it names read anew (docs/porting.md: two loads are two ships).
    pub fn load(data_root: &str, relative: &str) -> Result<MatchRules, DataError> {
        let value = DataFiles::new(data_root).file(relative)?;
        RulesLoaders::read_match_rules(&value, relative, data_root)
    }

    /// C#'s `MemberwiseClone`: what they name is shared.
    pub fn copy(&self) -> MatchRules {
        self.clone()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.seats < 1 {
            found.push("match: at least one seat".into());
        }

        if self.humans < 0 || self.humans > self.seats {
            found.push("match: humans must be within 0…seats".into());
        }

        if self.countdown < 0.0 {
            found.push("match: countdown must not be negative".into());
        }

        if self.fast_clock <= 1.0 {
            found.push("match: fast_clock must be over 1".into());
        }

        match (&self.rules, &self.ship, &self.sinking) {
            (Some(_), Some(ship), Some(_)) => {
                if self.seats < ship.min_seats || self.seats > ship.max_seats {
                    found.push("match: seats must be within the ship's min_seats…max_seats".into());
                }
            }
            _ => found.push("match: rules, ship and sinking are all required".into()),
        }

        found
    }
}
