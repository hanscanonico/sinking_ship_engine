//! How bonuses come aboard (#307), the match data's (MatchRules.BonusRules): the kinds a bonus
//! may be and their odds, when the first comes, how far apart the next ones come and by how
//! much that varies, and the most aboard at once. A seat takes any number of them, of any kind
//! (BonusKind.StackShare). Every time is on her sinking's clock, quickened with her on the fast
//! clock (BonusPlan). A match without bonuses has none.
//!
//! Ported from the C# `BonusRules.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_kind::BonusKind;
use crate::brawl_rules::BrawlRules;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

/// How bonuses come aboard (#307), the match data's (MatchRules.BonusRules): the kinds a bonus may be and their odds, when the first comes, how far apart the next ones come and by how much that varies, and the most aboard at once. A seat takes any number of them, of any kind (BonusKind.StackShare). Every time is on her sinking's clock, quickened with her on the fast clock (BonusPlan). A match without bonuses has none.
#[derive(Clone, Debug)]
pub struct BonusRules {
    /// The kinds a bonus may be, and per kind its odds: a weight, each kind's chance its share of their sum.
    pub kinds: Vec<Arc<BonusKind>>,
    pub odds: Vec<f64>,
    /// When the first bonus comes, in seconds after the start; then the seconds from one to the next, give or take up to jitter.
    pub first: f64,
    pub interval: f64,
    pub jitter: f64,
    /// The most bonuses aboard at once: one the plan brings while as many are aboard never comes.
    pub most_aboard: i32,
}

impl Default for BonusRules {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        BonusRules {
            kinds: Default::default(),
            odds: Default::default(),
            first: 0.0,
            interval: 0.0,
            jitter: 0.0,
            most_aboard: 0,
        }
    }
}

impl BonusRules {
    /// A copy of the rules, their kinds the same ones, for a test to change without changing the loaded data.
    pub fn copy(&self) -> Arc<BonusRules> {
        todo!()
    }

    /// The kinds of the bonuses held names among the rules' kinds — a seat's (PlayerState.Bonuses), two of a kind listed twice — in its order; none in a match without bonuses (null rules).
    pub fn kinds_of(rules: Option<&Arc<BonusRules>>, held: &[i32]) -> Vec<Arc<BonusKind>> {
        todo!()
    }

    /// The kinds of the bonuses a seat has in a snapshot — whose seats are listed by id, maybe only some of them (SH22) — of a match played with the rules (KindsOf); none for a seat with none, or one the snapshot does not list.
    pub fn of_seat(
        rules: Option<&Arc<BonusRules>>,
        snapshot: &Snapshot,
        seat: i32,
    ) -> Vec<Arc<BonusKind>> {
        todo!()
    }

    /// Every reason these rules cannot be played — their kinds' beside brawlRules, the match's, when they are given, for one of each and for any number (BonusKind.Problems), and those of a seat holding any number of every kind at once (SeatRules.AtMost); empty when they can.
    /// C# defaults: brawlRules = null.
    pub fn problems(&self, brawl_rules: Option<&Arc<BrawlRules>>) -> Vec<String> {
        todo!()
    }
}
