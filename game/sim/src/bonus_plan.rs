//! The bonuses a match plans to bring aboard (#307): for each, the tick it comes, its kind by
//! the bonus rules' odds, and how far along the open spots its pick lands — drawn once at the
//! start from a stream of its own (SeedStreams' "bonus"), so turning bonuses on or off moves no
//! other draw: a pure function of the match's bonus rules, seed and sinking, as her sinking is
//! (D4, D7). The first comes the rules' first seconds in, each next an interval on, give or
//! take its jitter, until her sinking's end, every time on her sinking's clock: quickened with
//! her on the fast clock. Nothing is drawn once it is made, so none of it is in the snapshot: a
//! match continued from one draws it again.
//!
//! Ported from the C# `BonusPlan.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_rules::BonusRules;
use std::sync::Arc;

/// The bonuses a match plans to bring aboard (#307): for each, the tick it comes, its kind by the bonus rules' odds, and how far along the open spots its pick lands — drawn once at the start from a stream of its own (SeedStreams' "bonus"), so turning bonuses on or off moves no other draw: a pure function of the match's bonus rules, seed and sinking, as her sinking is (D4, D7). The first comes the rules' first seconds in, each next an interval on, give or take its jitter, until her sinking's end, every time on her sinking's clock: quickened with her on the fast clock. Nothing is drawn once it is made, so none of it is in the snapshot: a match continued from one draws it again.
#[derive(Clone, Debug)]
pub struct BonusPlan {
    /// Per planned bonus, in the order they come: its tick, its kind — by its index among the bonus rules' kinds — and its pick, 0…1.
    pub ticks: Vec<i32>,
    pub kinds: Vec<i32>,
    pub picks: Vec<f64>,
}

impl BonusPlan {
    /// The plan of a match on rules — seeded matchSeed, her sinking played on clock (SinkScenario.Clock) and over on endTick — or none, for no rules, or rules with problems (BonusRules.Problems).
    pub fn drawn(
        rules: Option<&Arc<BonusRules>>,
        match_seed: i64,
        clock: f64,
        end_tick: i32,
    ) -> BonusPlan {
        todo!()
    }

    /// The planned bonuses due on a tick, by their index in the plan, in its order.
    pub fn due(&self, tick: i32) -> Vec<i32> {
        todo!()
    }

    /// The spot of open — spots by their index in her layout, none empty — that a planned bonus's pick lands on.
    pub fn spot_of(&self, planned: i32, open: &[i32]) -> i32 {
        todo!()
    }
}
