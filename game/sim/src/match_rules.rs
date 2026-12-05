//! How a match is set up (Data/match/*.json): seats, the bot fill, the countdown, and which
//! rules, ship and sinking scenario it plays, and how bonuses come aboard — the menu's default;
//! the seat counts a match takes are its ship's (ShipLayout).
//!
//! Ported from the C# `MatchRules.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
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

impl MatchRules {
    /// The default match, under the Data folder.
    pub const DEFAULT_PATH: &str = "match/default.json";

    /// How many goals there are.
    pub const GOAL_COUNT: i32 = 2;

    /// The match rules at a path under the Data folder at dataRoot, the default match's when none is given.
    /// C# defaults: relative = DefaultPath.
    pub fn load(data_root: &str, relative: &str) -> MatchRules {
        todo!()
    }

    /// A copy of the rules, what they play the same ones, for a test to change.
    pub fn copy(&self) -> Arc<MatchRules> {
        todo!()
    }

    pub fn problems(&self) -> Vec<String> {
        todo!()
    }
}
