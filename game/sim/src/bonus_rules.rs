//! How bonuses come (BonusPlan) and come loose, on her sinking's clock (ADR 0105).

use crate::bonus_kind::BonusKind;
use crate::brawl_rules::BrawlRules;
use crate::match_state::MatchState;
use crate::seat_rules::SeatRules;
use crate::snapshot_field::field;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct BonusRules {
    pub kinds: Vec<Arc<BonusKind>>,
    /// Weights: each kind's chance is its share of their sum.
    pub odds: Vec<f64>,
    /// Seconds after the start; then `interval` apart, give or take up to `jitter`.
    pub first: f64,
    pub interval: f64,
    pub jitter: f64,
    /// Also at her spawns, dry and standing, beside her rooms' bonus spots.
    pub deck_spots: bool,
    /// Lying in her low rooms from the start, to a seat, rounded up (ADR 0610).
    pub below_per_seat: f64,
    /// `odds` for those.
    pub below_odds: Vec<f64>,
    /// Seconds into play their room must stay dry, or it gets none.
    pub below_dry: f64,
    /// Per landed shove, drawn from a stream of their own.
    pub knocked_loose: i32,
    /// Metres along the shove.
    pub knock_flight: f64,
    /// Seconds before anyone may take it; each wait is the longer of its own and this (ADR 0113).
    pub loose_settle: f64,
    pub loser_waits: f64,
    pub knocker_waits: f64,
    pub drop_on_out: bool,
    /// Chances 0…1 that each of her events spills bonuses.
    pub spill_funnel: f64,
    pub spill_parted: f64,
    pub spill_pour: f64,
    pub spill_gave_way: f64,
    pub spill_cargo: f64,
    pub spill_most: i32,
    /// Metres round the event.
    pub spill_spread: f64,
    /// Metres over the event, a deck's height, so they land on the floor there or the next under.
    pub spill_lift: f64,
    /// Metres over her keel, over all her decks.
    pub parted_from: f64,
    /// Shares of a fallen funnel's length from its base, 0…1.
    pub spill_along_near: f64,
    pub spill_along_far: f64,
    /// Metres.
    pub deck_clear: f64,
    pub aground_depth: f64,
    pub fall_lift: f64,
    /// Metres; the client's alone, so outside the data hash (ADR 0112).
    pub finder_seat_range: f64,
    /// Share of her sinking from which bonuses come afloat while fewer than `sea_least` float.
    pub sea_from: f64,
    pub sea_least: i32,
    /// Metres off her side.
    pub sea_off: f64,
    /// m/s.
    pub sea_drift: f64,
    /// Metres off her side or ends.
    pub adrift_at: f64,
}

impl Default for BonusRules {
    fn default() -> Self {
        BonusRules {
            kinds: Default::default(),
            odds: Default::default(),
            first: 0.0,
            interval: 0.0,
            jitter: 0.0,
            deck_spots: false,
            below_per_seat: 0.0,
            below_odds: Default::default(),
            below_dry: 0.0,
            knocked_loose: 0,
            knock_flight: 1.5,
            loose_settle: 0.0,
            loser_waits: 0.0,
            knocker_waits: 0.0,
            drop_on_out: false,
            spill_funnel: 0.0,
            spill_parted: 0.0,
            spill_pour: 0.0,
            spill_gave_way: 0.0,
            spill_cargo: 0.0,
            spill_most: 1,
            spill_spread: 2.0,
            spill_lift: 1.5,
            parted_from: 100.0,
            spill_along_near: 0.3,
            spill_along_far: 1.0,
            deck_clear: 0.5,
            aground_depth: 0.05,
            fall_lift: 0.5,
            finder_seat_range: 30.0,
            sea_from: 1.0,
            sea_least: 0,
            sea_off: 3.0,
            sea_drift: 0.0,
            adrift_at: 30.0,
        }
    }
}

impl BonusRules {
    /// For a test to change without changing the loaded data.
    pub fn copy(&self) -> Arc<BonusRules> {
        Arc::new(self.clone())
    }

    pub fn kinds_of(rules: Option<&Arc<BonusRules>>, held: &[i32]) -> Vec<Arc<BonusKind>> {
        let mut found = Vec::new();
        if let Some(rules) = rules {
            for &index in held {
                found.push(Arc::clone(&rules.kinds[index as usize]));
            }
        }

        found
    }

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

    /// Also a seat holding every kind at once, and so any number of each (BonusKind.problems).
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

        let some_below = self.below_per_seat > 0.0;
        if self.below_per_seat < 0.0
            || self.below_dry < 0.0
            || self.below_odds.iter().any(|odd| *odd < 0.0)
            || (some_below
                && (self.below_odds.len() != self.kinds.len()
                    || self.below_odds.iter().sum::<f64>() <= 0.0))
        {
            found.push(
                "bonus rules: below from the start, 0 or more to a seat, dry 0 or more seconds, odds for each kind"
                    .into(),
            );
        }

        let chances = [
            self.spill_funnel,
            self.spill_parted,
            self.spill_pour,
            self.spill_gave_way,
            self.spill_cargo,
        ];
        if chances.iter().any(|chance| !(0.0..=1.0).contains(chance))
            || self.spill_most < 1
            || self.spill_spread < 0.0
        {
            found.push(
                "bonus rules: spill chances within 0…1, one or more a spill, a spread of 0 or more"
                    .into(),
            );
        }

        if self.spill_lift < 0.0
            || self.parted_from <= 0.0
            || !(0.0 <= self.spill_along_near
                && self.spill_along_near <= self.spill_along_far
                && self.spill_along_far <= 1.0)
        {
            found.push(
                "bonus rules: a spill's lift of 0 or more, a parting's above 0, along a funnel within 0…1 nearest first"
                    .into(),
            );
        }

        if [
            self.deck_clear,
            self.aground_depth,
            self.fall_lift,
            self.finder_seat_range,
        ]
        .iter()
        .any(|metres| *metres < 0.0)
        {
            found.push(
                "bonus rules: a deck's clearance, aground depth, fall lift and finder range of 0 or more"
                    .into(),
            );
        }

        if self.knocked_loose < 0 || self.knock_flight < 0.0 {
            found.push("bonus rules: a shove knocks 0 or more loose, 0 or more metres".into());
        }

        if [self.loose_settle, self.loser_waits, self.knocker_waits]
            .iter()
            .any(|wait| *wait < 0.0)
        {
            found.push("bonus rules: a bonus knocked loose waits 0 or more seconds".into());
        }

        if !(0.0..=1.0).contains(&self.sea_from)
            || self.sea_least < 0
            || self.sea_off <= 0.0
            || self.sea_drift < 0.0
            || self.adrift_at <= self.sea_off
        {
            found.push(
                "bonus rules: afloat from a share 0…1, 0 or more kept, off her side and lost further off".into(),
            );
        }

        // C# skips a null kind ("a kind is missing"); a Rust list holds none.
        let mut everything: Vec<Arc<BonusKind>> = Vec::new();
        for kind in &self.kinds {
            found.extend(kind.problems(brawl_rules));
            everything.push(Arc::clone(kind));
        }

        if let Some(brawl_rules) = brawl_rules {
            if found.is_empty() {
                let seat = SeatRules::of(brawl_rules, None, Some(&everything));
                for problem in seat.problems(brawl_rules) {
                    found.push(format!("bonus rules: a seat with every kind: {problem}"));
                }
            }
        }

        found
    }
}
