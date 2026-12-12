//! The rules as they stand for one seat: the brawl rules, changed by its bonuses (every copy of
//! a kind adding the whole of what one gives, ADR 0104) and by the prop in its hands. Derived
//! from what the seat has, never in the snapshot; shared by every seat it stands for: read only.

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::prop_kind::PropKind;
use crate::prop_state::PropState;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

/// The rules as they stand for one seat: the brawl rules, changed by its bonuses (every copy of
/// a kind adding the whole of what one gives) and by the prop in its hands. Derived from what
/// the seat has, never in the snapshot; shared by every seat it stands for: read only.
#[derive(Clone, Debug)]
pub struct SeatRules {
    /// How high a jump lifts its feet above where it left the ground (BrawlRules.JumpHeight).
    pub jump_height: f64,
    /// The combined deck slope it holds at standing idle, and the tilt past which a face is no floor to it (BrawlRules.GripAngleDeg, BrawlRules.StandLimitDeg).
    pub grip_angle_deg: f64,
    pub stand_limit_deg: f64,
    /// The share of a shove's knockback it takes, before a brace takes its own share off; 0…1.
    pub knockback_share: f64,
    /// The highest a ledge may stand above the sea for it to climb onto, and how fast it goes up a ladder, in m/s (BrawlRules.ClimbReach, BrawlRules.LadderSpeed).
    pub climb_reach: f64,
    pub ladder_speed: f64,
    /// The fastest it walks for what it holds (PropKind.CarryWalk); infinite with empty hands.
    pub walk_cap: f64,
    /// Whether what it holds lets it brace, and charge a shove: one it may not charge it throws quick, as an exhausted one does.
    pub may_brace: bool,
    pub may_charge: bool,
    /// The share of the open water's rate its cold meter drains at in the sea: a held prop's sea_cold_rate where that keeps it afloat, else 1. In a pocket of trapped air the lower of this and pocket_cold_rate drains.
    pub sea_cold_rate: f64,
    /// Its paces under its own power — walking, wading, crawling, carrying, swimming, steering in
    /// the air — and how quickly it reaches and turns them, as a multiple of the brawl rules'
    /// (Sprint, ADR 0109); 1 for the rules' own.
    pub pace: f64,
    /// How fast it must cross a railing to be tipped over it (BrawlRules.VaultSpeed), raised by
    /// what its pace adds to a walk: running at a railing under its own power never vaults it.
    pub vault_speed: f64,
    /// The share of its closing speed a slide tackle sends a seat on with, and the closing speed
    /// a tackle takes (Slide tackle); a share of 0, none.
    pub tackle_share: f64,
    pub tackle_from: f64,
    /// The multiple of its knockback a shove from a braced stance lands with (Brace kick); 1, a
    /// shove like any.
    pub kick: f64,
    /// How far over a shove's reach of height its shove from the water reaches up to pull a seat
    /// standing over it (Undertow), in metres; 0, it throws no shove swimming.
    pub undertow: f64,
    /// The multiple of their knockback its shoves land with, the seconds longer they stagger, and
    /// how many more bonuses they knock loose (Heavy hands).
    pub shove_mult: f64,
    pub shove_stagger: f64,
    pub knocks_loose: i32,
    /// How many of the nearest bonuses its finders point it to (Finder).
    pub finds: i32,
}

impl SeatRules {
    /// The tilt past which a slope means any face at all: where a stack of bonuses stops.
    pub const ANY_FACE_DEG: f64 = 90.0;

    /// The rules for a seat holding `held` (or nothing) with `bonuses`, two of a kind listed twice:
    /// each copy brings the whole of its change, with no ceiling but where the physics needs
    /// one: a slope past 90° is any face, a shove's share under 0 is none of it.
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

        seat.vault_speed = rules.vault_speed + (rules.walk_speed * (seat.pace - 1.0));
        seat.grip_angle_deg = SimMath::min(seat.grip_angle_deg, Self::ANY_FACE_DEG);
        seat.stand_limit_deg = SimMath::min(seat.stand_limit_deg, Self::ANY_FACE_DEG);
        seat.knockback_share = SimMath::max(seat.knockback_share, 0.0);
        seat
    }

    /// Every reason a seat on these rules cannot be played beside the brawl rules they came from:
    /// out-of-range shares, slopes or reaches. No speed is bounded: a stack of High jumps may
    /// throw a body faster than anything else moves (ADR 0104): the fine steps meet it (ADR 0110).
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

    /// The rules for a seat as a snapshot has it: by the prop it holds there (asked only of
    /// `holdable` when given) and by its bonuses.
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

    /// The rules under the brawl rules for a seat holding held — a kind, or null — and no bonus.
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
            vault_speed: rules.vault_speed,
            tackle_share: 0.0,
            tackle_from: f64::INFINITY,
            kick: 1.0,
            undertow: 0.0,
            shove_mult: 1.0,
            shove_stagger: 0.0,
            knocks_loose: 0,
            finds: 0,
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

    /// Gives the seat what one bonus sets: each rule it sets as far from the brawl rules' own
    /// as one of it brings it, on top of what the seat has.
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

        // The powers (ADR 0109): each copy adds its share over the rules' own; a tackle is
        // taken from the lowest speed any held kind tackles from.
        self.pace += bonus.pace_mult - 1.0;
        if bonus.gives_tackle() {
            self.tackle_share += bonus.tackle_share;
            self.tackle_from = SimMath::min(self.tackle_from, bonus.tackle_from);
        }

        self.kick += bonus.kick_mult - 1.0;
        self.undertow += bonus.undertow_reach;
        self.shove_mult += bonus.shove_mult - 1.0;
        self.shove_stagger += bonus.shove_stagger;
        self.knocks_loose += bonus.knocks_loose;
        self.finds += bonus.finds;
    }

    /// Whether it slide-tackles: some share, from some speed.
    pub fn tackles(&self) -> bool {
        self.tackle_share > 0.0
    }
}
