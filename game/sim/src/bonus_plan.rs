//! The bonuses a match plans to bring aboard (#307): for each, the tick it comes, its kind by
//! the bonus rules' odds, and how far along the open spots its pick lands — drawn once at the
//! start from a stream of its own (SeedStreams' "bonus"), so turning bonuses on or off moves no
//! other draw: a pure function of the match's bonus rules, seed and sinking, as her sinking is
//! (D4, D7). The first comes the rules' first seconds in, each next an interval on, give or
//! take its jitter, until her sinking's end, every time on her sinking's clock: quickened with
//! her on the fast clock. Nothing is drawn once it is made, so none of it is in the snapshot: a
//! match continued from one draws it again.
//!
//! Ported from the C# `BonusPlan.cs`.

use crate::bonus_rules::BonusRules;
use crate::seed_streams::SeedStreams;
use crate::sim_math::SimMath;
use crate::ticks::Ticks;
use std::sync::Arc;

/// The bonuses a match plans to bring aboard (#307): for each, the tick it comes, its kind by the bonus rules' odds, and how far along the open spots its pick lands — drawn once at the start from a stream of its own (SeedStreams' "bonus"), so turning bonuses on or off moves no other draw: a pure function of the match's bonus rules, seed and sinking, as her sinking is (D4, D7). The first comes the rules' first seconds in, each next an interval on, give or take its jitter, until her sinking's end, every time on her sinking's clock: quickened with her on the fast clock. Nothing is drawn once it is made, so none of it is in the snapshot: a match continued from one draws it again.
#[derive(Clone, Debug, Default)]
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
        let mut plan = BonusPlan::default();
        let Some(rules) = rules else {
            return plan;
        };
        if !rules.problems(None).is_empty() || clock <= 0.0 {
            return plan;
        }

        let mut stream = SeedStreams::derive(match_seed, "bonus");
        let mut total = 0.0;
        for odd in &rules.odds {
            total += odd;
        }

        let mut seconds = rules.first;
        let mut tick = Ticks::from_seconds(seconds / clock);
        while tick <= end_tick {
            plan.ticks.push(tick);
            let roll = stream.randf() * total;
            plan.kinds.push(Self::kind(&rules.odds, roll));
            plan.picks.push(stream.randf());
            seconds += rules.interval + stream.randf_range(-rules.jitter, rules.jitter);
            tick = Ticks::from_seconds(seconds / clock);
        }

        plan
    }

    /// The planned bonuses due on a tick, by their index in the plan, in its order.
    pub fn due(&self, tick: i32) -> Vec<i32> {
        let mut found = Vec::new();
        let mut at = 0;
        let mut end = self.ticks.len();
        while at < end {
            let middle = (at + end) / 2;
            if self.ticks[middle] < tick {
                at = middle + 1;
            } else {
                end = middle;
            }
        }

        while at < self.ticks.len() && self.ticks[at] == tick {
            found.push(at as i32);
            at += 1;
        }

        found
    }

    /// The spot of open — spots by their index in her layout, none empty — that a planned bonus's pick lands on.
    pub fn spot_of(&self, planned: i32, open: &[i32]) -> i32 {
        let count = open.len() as i32;
        open[SimMath::min_i32(
            SimMath::floor_to_int(self.picks[planned as usize] * count as f64),
            count - 1,
        ) as usize]
    }

    /// The kind among odds a roll over their sum lands on: the first whose odds, added to those before it, pass it — the last with any, for a roll of the whole sum.
    fn kind(odds: &[f64], roll: f64) -> i32 {
        let mut landed = -1;
        let mut reached = 0.0;
        for (index, odd) in odds.iter().enumerate() {
            if *odd <= 0.0 {
                continue;
            }

            landed = index as i32;
            reached += odd;
            if roll < reached {
                break;
            }
        }

        landed
    }
}
