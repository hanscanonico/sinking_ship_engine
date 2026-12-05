//! How a match is set up (Data/match/*.json): seats, the bot fill, the countdown, and which
//! rules, ship and sinking scenario it plays, and how bonuses come aboard — the menu's default;
//! the seat counts a match takes are its ship's (ShipLayout).
//!
//! Ported from the C# `MatchRules.cs`.

use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::rules_loaders::RulesLoaders;
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use std::sync::Arc;

/// What a seat plays for (#60): to be the last one in — the battle royale, over once one seat is left — or to stay in as long as she lasts — survival, over once none is left, or one is and her sinking is over (MatchVerdict.place).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum MatchGoal {
    #[default]
    LastStanding = 0,
    Survival = 1,
}

impl MatchGoal {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 2;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<MatchGoal> {
        match value {
            0 => Some(MatchGoal::LastStanding),
            1 => Some(MatchGoal::Survival),
            _ => None,
        }
    }
}

/// How a match is set up (Data/match/*.json): seats, the bot fill, the countdown, and which rules, ship and sinking scenario it plays, and how bonuses come aboard — the menu's default; the seat counts a match takes are its ship's (ShipLayout).
#[derive(Clone, Debug)]
pub struct MatchRules {
    pub seats: i32,
    /// Seats 0…humans-1 are played locally; the rest are bots of bot_tier.
    pub humans: i32,
    /// A BotProfile under Data/bots/, by file name.
    pub bot_tier: String,
    /// Seconds the sim stays frozen before the brawl starts.
    pub countdown: f64,
    pub rules: Option<Arc<BrawlRules>>,
    pub ship: Option<Arc<ShipLayout>>,
    pub sinking: Option<Arc<SinkScenario>>,
    /// The scenario clock a fast match plays at (Q20): her paced clock that many times quicker, its limits too — the same sinking played sooner.
    pub fast_clock: f64,
    /// What the match is played for: the battle royale unless the data says survival.
    pub goal: MatchGoal,
    /// How bonuses come aboard (#307), the match config's to check (MatchConfig.Problems); null for matches without bonuses.
    pub bonus_rules: Option<Arc<BonusRules>>,
    /// The Data folder these were loaded from, which a match made of them reads the rest of its data in (MatchConfig.DataRoot): no number of the match's. The Godot game's data is its project's, wherever it is asked.
    pub data_root: String,
}

impl Default for MatchRules {
    /// The C# field initializers; C#'s own default where there is none.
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
            goal: MatchGoal::LastStanding,
            bonus_rules: Default::default(),
            data_root: String::new(),
        }
    }
}

impl MatchRules {
    /// The default match, under the Data folder.
    pub const DEFAULT_PATH: &str = "match/default.json";

    /// How many goals there are.
    pub const GOAL_COUNT: i32 = 2;

    /// A match's rules from a file under the Data folder, each resource it names read anew
    /// (docs/porting.md: two loads are two ships).
    /// C# defaults: relative = DefaultPath.
    pub fn load(data_root: &str, relative: &str) -> Result<MatchRules, DataError> {
        let value = DataFiles::new(data_root).file(relative)?;
        RulesLoaders::read_match_rules(&value, relative, data_root)
    }

    /// The rules as these are, their own (C# `MemberwiseClone`: what they name is shared).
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
