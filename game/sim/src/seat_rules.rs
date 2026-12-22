//! The brawl rules for one seat, moved by its bonuses (ADR 0104) and held prop; never snapshotted.

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::prop_kind::PropKind;
use crate::prop_state::PropState;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::snapshot_field::{field, Snapshot};
use std::sync::Arc;

/// Derived from what the seat has; shared by every seat it stands for, so read only.
#[derive(Clone, Debug)]
pub struct SeatRules {
    pub jump_height: f64,
    pub grip_angle_deg: f64,
    pub stand_limit_deg: f64,
    /// 0…1, before a brace takes its own share off.
    pub knockback_share: f64,
    pub climb_reach: f64,
    /// m/s.
    pub ladder_speed: f64,
    /// Infinite with empty hands.
    pub walk_cap: f64,
    /// A shove it may not charge it throws quick, as an exhausted one does.
    pub may_brace: bool,
    pub may_charge: bool,
    /// Share of the open water's drain; in an air pocket the lower of this and pocket_cold_rate.
    pub sea_cold_rate: f64,
    /// Multiple of the brawl rules' paces (Sprint, ADR 0109).
    pub pace: f64,
    /// Multiple of the rules' swim_speed: its pace times Undertow's (ADR 0142).
    pub swim_pace: f64,
    /// Raised by what its pace adds to a walk: running at a railing never vaults it.
    pub vault_speed: f64,
    pub tackle_share: f64,
    pub tackle_from: f64,
    pub kick: f64,
    /// Metres; 0, it throws no shove swimming.
    pub undertow: f64,
    pub shove_mult: f64,
    pub shove_stagger: f64,
    pub knocks_loose: i32,
    /// 0…1: each bonus a shove would knock out of its hands goes at this chance (Steady, ADR 0284).
    pub loose_chance: f64,
    pub finds: i32,
    /// Multiple of the rules' stamina_max and stamina_regen (Tireless, ADR 0341).
    pub stamina: f64,
}

impl SeatRules {
    /// Where a stack of bonuses stops: past it a slope means any face at all.
    pub const ANY_FACE_DEG: f64 = 90.0;

    /// Each copy brings its whole change; capped only where the physics needs it.
    pub fn of(
        rules: &Arc<BrawlRules>,
        held: Option<&Arc<PropKind>>,
        bonuses: Option<&[Arc<BonusKind>]>,
    ) -> SeatRules {
        let mut seat = Self::bare(rules, held);
        let Some(bonuses) = bonuses else {
            return seat;
        };

        for bonus in bonuses {
            seat.give(rules, bonus);
        }

        seat.swim_pace *= seat.pace;
        seat.vault_speed = rules.vault_speed + (rules.walk_speed * (seat.pace - 1.0));
        seat.grip_angle_deg = SimMath::min(seat.grip_angle_deg, Self::ANY_FACE_DEG);
        seat.stand_limit_deg = SimMath::min(seat.stand_limit_deg, Self::ANY_FACE_DEG);
        seat.knockback_share = SimMath::max(seat.knockback_share, 0.0);
        seat
    }

    /// No speed is bounded: stacked High jumps are met by the fine steps (ADR 0104, 0110).
    pub fn problems(&self, rules: &Arc<BrawlRules>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.knockback_share < 0.0 || self.knockback_share > 1.0 {
            found.push("bonus kind: a shove share within 0…1".into());
        }

        if self.ladder_speed <= 0.0 {
            found.push("bonus kind: a ladder pace above 0".into());
        }

        let grip_set = self.grip_angle_deg != rules.grip_angle_deg;
        let sets_slopes = grip_set || self.stand_limit_deg != rules.stand_limit_deg;
        if sets_slopes && self.grip_angle_deg > self.stand_limit_deg {
            found.push(
                "bonus kind: a grip angle at most the stand limit its taker would have".into(),
            );
        }

        if grip_set && !rules.pulls_at(self.grip_angle_deg) {
            found
                .push("bonus kind: a grip angle the deck pulls past against slide_friction".into());
        }

        if self.climb_reach < rules.climb_reach {
            found.push("bonus kind: a climb reach no lower than the brawl rules'".into());
        }

        found
    }

    /// The held prop asked only of `holdable` when given.
    pub fn in_snapshot(
        snapshot: &Snapshot,
        seat: i32,
        layout: &Arc<ShipLayout>,
        rules: &Arc<BrawlRules>,
        bonus_rules: Option<&Arc<BonusRules>>,
        holdable: Option<&[i32]>,
    ) -> SeatRules {
        let held = PropState::held_in(snapshot, seat, holdable);
        let bonuses = BonusRules::of_seat(bonus_rules, snapshot, seat);
        let kind = if held != -1 {
            layout.props[held as usize].prop_kind()
        } else {
            None
        };
        Self::of(rules, kind.as_ref(), Some(&bonuses))
    }

    /// 0…1: what a snapshot's seat has left of its own full stamina, whatever it holds.
    pub fn stamina_share(
        entry: &Snapshot,
        rules: &BrawlRules,
        bonus_rules: Option<&Arc<BonusRules>>,
    ) -> f64 {
        let mut seat = Self::bare(rules, None);
        for bonus in BonusRules::kinds_of(bonus_rules, field(entry, "bonuses").as_ints()) {
            seat.give(rules, &bonus);
        }

        let full = rules.stamina_max * seat.stamina;
        if full <= 0.0 {
            return 1.0;
        }

        SimMath::clamp(field(entry, "stamina").as_f64() / full, 0.0, 1.0)
    }

    fn bare(rules: &BrawlRules, held: Option<&Arc<PropKind>>) -> SeatRules {
        let mut seat = SeatRules {
            jump_height: rules.jump_height,
            grip_angle_deg: rules.grip_angle_deg,
            stand_limit_deg: rules.stand_limit_deg,
            knockback_share: 1.0,
            climb_reach: rules.climb_reach,
            ladder_speed: rules.ladder_speed,
            walk_cap: f64::INFINITY,
            may_brace: true,
            may_charge: true,
            sea_cold_rate: 1.0,
            pace: 1.0,
            swim_pace: 1.0,
            vault_speed: rules.vault_speed,
            tackle_share: 0.0,
            tackle_from: f64::INFINITY,
            kick: 1.0,
            undertow: 0.0,
            shove_mult: 1.0,
            shove_stagger: 0.0,
            knocks_loose: 0,
            loose_chance: 1.0,
            finds: 0,
            stamina: 1.0,
        };
        if let Some(held) = held {
            seat.walk_cap = held.carry_walk;
            seat.may_brace = held.carry_brace;
            seat.may_charge = held.carry_charge;
            if held.afloat {
                seat.sea_cold_rate = held.sea_cold_rate;
            }
        }

        seat
    }

    /// Each rule moved as far from the brawl rules' as one copy brings it, on top of the seat's.
    fn give(&mut self, rules: &BrawlRules, bonus: &BonusKind) {
        if bonus.jump_height > 0.0 {
            self.jump_height += bonus.jump_height - rules.jump_height;
        }

        if bonus.grip_angle_deg > 0.0 {
            self.grip_angle_deg += bonus.grip_angle_deg - rules.grip_angle_deg;
        }

        if bonus.stand_limit_deg > 0.0 {
            self.stand_limit_deg += bonus.stand_limit_deg - rules.stand_limit_deg;
        }

        self.knockback_share -= 1.0 - bonus.knockback_share;
        if bonus.climb_reach > 0.0 {
            self.climb_reach += bonus.climb_reach - rules.climb_reach;
        }

        self.ladder_speed += rules.ladder_speed * (bonus.ladder_speed_mult - 1.0);

        // ADR 0109: a tackle is taken from the lowest speed any held kind tackles from.
        self.pace += bonus.pace_mult - 1.0;
        if bonus.gives_tackle() {
            self.tackle_share += bonus.tackle_share;
            self.tackle_from = SimMath::min(self.tackle_from, bonus.tackle_from);
        }

        self.kick += bonus.kick_mult - 1.0;
        self.undertow += bonus.undertow_reach;
        self.swim_pace += bonus.swim_pace_mult - 1.0;
        self.shove_mult += bonus.shove_mult - 1.0;
        self.shove_stagger += bonus.shove_stagger;
        self.knocks_loose += bonus.knocks_loose;
        self.loose_chance *= bonus.loose_share;
        self.finds += bonus.finds;
        self.stamina += bonus.stamina_mult - 1.0;
    }

    pub fn tackles(&self) -> bool {
        self.tackle_share > 0.0
    }
}
