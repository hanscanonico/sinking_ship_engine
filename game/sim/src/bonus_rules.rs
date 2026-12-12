//! How bonuses come (MatchRules.BonusRules): the kinds and their odds, when the first comes and
//! how far apart the next (BonusPlan), on her sinking's clock; and how they come loose — knocked
//! out of hands, dropped going out, spilled by her events, afloat alongside her (ADR 0105).

use crate::bonus_kind::BonusKind;
use crate::brawl_rules::BrawlRules;
use crate::match_state::MatchState;
use crate::seat_rules::SeatRules;
use crate::snapshot_field::field;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

/// How bonuses come aboard: the kinds and their odds, their timing, and how they come loose.
#[derive(Clone, Debug)]
pub struct BonusRules {
    /// The kinds a bonus may be, and per kind its odds: a weight, each kind's chance its share of their sum.
    pub kinds: Vec<Arc<BonusKind>>,
    pub odds: Vec<f64>,
    /// When the first bonus comes, in seconds after the start; then the seconds from one to the next, give or take up to jitter.
    pub first: f64,
    pub interval: f64,
    pub jitter: f64,
    /// Whether a planned bonus may come on her open decks — at a spawn of hers, dry and
    /// standing — as well as at the bonus spots of her rooms.
    pub deck_spots: bool,
    /// How many of a seat's bonuses a landed shove knocks loose (which, drawn from a stream of
    /// their own; as many as it has at most), and how far each flies along the shove, in metres,
    /// before it lies there or floats.
    pub knocked_loose: i32,
    pub knock_flight: f64,
    /// Seconds a bonus knocked loose lies before anyone may take it, and before the seat it was
    /// knocked from and its shover may (ADR 0113): each the longer of its own and the settle.
    pub loose_settle: f64,
    pub loser_waits: f64,
    pub knocker_waits: f64,
    /// Whether a seat going out drops every bonus it has where it was.
    pub drop_on_out: bool,
    /// The chance, 0…1, that one of her events spills bonuses: a funnel landing, her hull
    /// parting, water first pouring through an opening, an opening giving way, a crate lifted
    /// off its floor; then how many at most (1 to that), and how far round it they land, in m.
    pub spill_funnel: f64,
    pub spill_parted: f64,
    pub spill_pour: f64,
    pub spill_gave_way: f64,
    pub spill_cargo: f64,
    pub spill_most: i32,
    pub spill_spread: f64,
    /// How far over an event's point its bonuses fall from, in metres (a deck's height, so they
    /// land on the floor there or the next under it); how high over her keel a parting's do (over
    /// all her decks); and between which shares of a fallen funnel's length from its base, 0…1.
    pub spill_lift: f64,
    pub parted_from: f64,
    pub spill_along_near: f64,
    pub spill_along_far: f64,
    /// How near another a bonus planned for her open decks may come, in metres (one a spawn); how
    /// little water under one afloat sets it down on the floor there; and how far over where a
    /// loose one falls from the floor it lands on is looked for.
    pub deck_clear: f64,
    pub aground_depth: f64,
    pub fall_lift: f64,
    /// How far off a seat the Finder still shows what it carries, in metres (ADR 0112): the
    /// client's alone, so outside the data hash.
    pub finder_seat_range: f64,
    /// From this share of her sinking on, a planned bonus comes afloat alongside her while
    /// fewer than `sea_least` float there; one with no spot open comes so at any time. It
    /// comes `sea_off` metres off her side.
    pub sea_from: f64,
    pub sea_least: i32,
    pub sea_off: f64,
    /// How fast a bonus afloat off her drifts away from her, in m/s, and how far off her side
    /// or ends, in metres, it is lost.
    pub sea_drift: f64,
    pub adrift_at: f64,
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
            deck_spots: false,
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

    /// Every reason these rules cannot be played, their kinds' and those of a seat holding one of
    /// every kind at once — and so any number of each (BonusKind.problems) — beside `brawl_rules`
    /// when given; empty when they can.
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
