//! The rules as they stand for one seat (#307): those a bonus may change — how high it jumps,
//! the slopes it holds on and stands on, the share of a shove's knockback it takes, how high it
//! climbs out of the sea and how fast up a ladder — and what the prop in its hands costs it
//! (#273). The brawl rules' own for a seat with empty hands and no bonus; a held prop's kind
//! sets its carry costs, and each bonus it has what its kind gives (BonusKind) on top of the
//! others': the first of a kind brings the rule it changes as far from the brawl rules' as its
//! kind sets it, and each further one of the kind a share of what the one before it did
//! (BonusKind.StackShare) — any number of them, every one further, never past what the kind's
//! most comes to (AtMost). Derived from what the seat has, never in the snapshot: the props say
//! who holds what (PropState.Holder) and each seat what bonuses it has (PlayerState.Bonuses),
//! so a snapshot needs nothing more, and the sim, the bots and the HUD each derive it from what
//! they read. One is shared by every seat it stands for, so read it, never write it. Every
//! other rule — the brace's hold and the floor it flips to among them — is the brawl rules',
//! the same for every seat.
//!
//! Ported from the C# `SeatRules.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::prop_kind::PropKind;
use crate::ship_layout::ShipLayout;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

/// The rules as they stand for one seat (#307): those a bonus may change — how high it jumps, the slopes it holds on and stands on, the share of a shove's knockback it takes, how high it climbs out of the sea and how fast up a ladder — and what the prop in its hands costs it (#273). The brawl rules' own for a seat with empty hands and no bonus; a held prop's kind sets its carry costs, and each bonus it has what its kind gives (BonusKind) on top of the others': the first of a kind brings the rule it changes as far from the brawl rules' as its kind sets it, and each further one of the kind a share of what the one before it did (BonusKind.StackShare) — any number of them, every one further, never past what the kind's most comes to (AtMost). Derived from what the seat has, never in the snapshot: the props say who holds what (PropState.Holder) and each seat what bonuses it has (PlayerState.Bonuses), so a snapshot needs nothing more, and the sim, the bots and the HUD each derive it from what they read. One is shared by every seat it stands for, so read it, never write it. Every other rule — the brace's hold and the floor it flips to among them — is the brawl rules', the same for every seat.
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
}

impl SeatRules {
    /// The rules under the brawl rules for a seat holding held — a kind, or null for empty hands — with bonuses of bonuses — their kinds, two of a kind listed twice: each kind brings what it sets from the brawl rules' own, a ladder's pace by its share more of theirs, as many times as that many of it give together (BonusKind.Stacked). The kinds are counted in the order each first comes, as Godot's dictionary keeps them.
    /// C# defaults: bonuses = null.
    pub fn of(
        rules: &Arc<BrawlRules>,
        held: Option<&Arc<PropKind>>,
        bonuses: Option<&[Arc<BonusKind>]>,
    ) -> SeatRules {
        todo!()
    }

    /// The rules under the brawl rules for a seat with empty hands and as many bonuses of every kind of kinds as it could ever take: the furthest they bring its rules (BonusKind.StackedMost), which any number of them stays short of. What the bonus rules are checked by.
    pub fn at_most(rules: &Arc<BrawlRules>, kinds: &[Arc<BonusKind>]) -> SeatRules {
        todo!()
    }

    /// Every reason a seat on these rules cannot be played beside the brawl rules its bonuses changed them from (Of) — theirs are theirs to answer for (BrawlRules.Problems): a shove share outside 0…1 or a ladder at no pace; of the slopes, a grip angle past the stand limit, a stand limit not under the brace's hold, which stays theirs for every seat, or a grip angle the deck would not pull a body past against their slide_friction (BrawlRules.PullsAt), each where it differs from theirs; a climb reach lower than theirs; or a speed it gives — its jump's take-off from a level deck (Movement.TakeOff), its pace up a ladder — as fast as the fastest the rules move anything (BrawlRules.FastestSpeed), which the online prediction bounds everything that moves by (ContactWatch).
    pub fn problems(&self, rules: &Arc<BrawlRules>) -> Vec<String> {
        todo!()
    }

    /// The rules for a seat as a snapshot — of a match on a layout under the brawl rules, played with bonusRules (null for none) — has it: by the prop it holds there, asked only of holdable (GrabReach.holdable_of) when given, and by its bonuses (BonusRules.OfSeat).
    /// C# defaults: holdable = null.
    pub fn in_snapshot(
        snapshot: &Snapshot,
        seat: i32,
        layout: &Arc<ShipLayout>,
        rules: &Arc<BrawlRules>,
        bonus_rules: Option<&Arc<BonusRules>>,
        holdable: Option<&[i32]>,
    ) -> SeatRules {
        todo!()
    }
}
