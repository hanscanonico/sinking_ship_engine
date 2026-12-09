//! How bonuses come aboard (MatchRules.BonusRules): the kinds and their odds, when the first
//! comes, how far apart the next ones come, and the most aboard at once. Every time is on her
//! sinking's clock, quickened with her on the fast clock (BonusPlan).

use crate::bonus_kind::BonusKind;
use crate::brawl_rules::BrawlRules;
use crate::match_state::MatchState;
use crate::seat_rules::SeatRules;
use crate::snapshot_field::field;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

/// How bonuses come aboard: the kinds and their odds, their timing, and the most aboard at once.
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
        Arc::new(self.clone())
    }

    /// The kinds of the bonuses held names among the rules' kinds — a seat's (PlayerState.Bonuses), two of a kind listed twice — in its order; none in a match without bonuses (null rules).
    pub fn kinds_of(rules: Option<&Arc<BonusRules>>, held: &[i32]) -> Vec<Arc<BonusKind>> {
        let mut found = Vec::new();
        if let Some(rules) = rules {
            for &index in held {
                found.push(Arc::clone(&rules.kinds[index as usize]));
            }
        }

        found
    }

    /// The kinds of the bonuses a seat has in a snapshot — whose seats are listed by id, maybe only some of them — of a match played with the rules (KindsOf); none for a seat with none, or one the snapshot does not list.
    pub fn of_seat(
        rules: Option<&Arc<BonusRules>>,
        snapshot: &Snapshot,
        seat: i32,
    ) -> Vec<Arc<BonusKind>> {
        let seats = field(snapshot, "seats").as_records();
        match MatchState::entry_of(seats, seat) {
            Some(entry) => Self::kinds_of(rules, field(&entry, "bonuses").as_ints()),
            None => Vec::new(),
        }
    }

    /// Every reason these rules cannot be played, their kinds' and those of a seat holding any
    /// number of every kind at once, beside `brawl_rules` when given; empty when they can.
    pub fn problems(&self, brawl_rules: Option<&Arc<BrawlRules>>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.kinds.is_empty() || self.odds.len() != self.kinds.len() {
            found.push("bonus rules: a kind or more, and odds for each".into());
        }

        let mut total = 0.0;
        for odd in &self.odds {
            if *odd < 0.0 {
                found.push("bonus rules: odds are 0 or more".into());
            }

            total += odd;
        }

        if total <= 0.0 {
            found.push("bonus rules: odds that sum to more than 0".into());
        }

        if self.first < 0.0 {
            found.push("bonus rules: the first bonus comes at the start or later".into());
        }

        if self.interval <= 0.0 || self.jitter < 0.0 || self.jitter >= self.interval {
            found
                .push("bonus rules: a positive interval, its jitter 0 or more and under it".into());
        }

        if self.most_aboard < 1 {
            found.push("bonus rules: at least one aboard at once".into());
        }

        // C# skips a null kind ("a kind is missing"); a Rust list holds none.
        let mut everything: Vec<Arc<BonusKind>> = Vec::new();
        for kind in &self.kinds {
            found.extend(kind.problems(brawl_rules));
            everything.push(Arc::clone(kind));
        }

        if let Some(brawl_rules) = brawl_rules {
            if found.is_empty() {
                for problem in SeatRules::at_most(brawl_rules, &everything).problems(brawl_rules) {
                    found.push(format!(
                        "bonus rules: a seat with any number of every kind: {problem}"
                    ));
                }
            }
        }

        found
    }
}
