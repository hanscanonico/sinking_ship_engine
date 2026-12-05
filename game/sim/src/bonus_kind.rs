//! What a kind of bonus is (#307), the same for every one of it: its title, for the feed and
//! the HUD; its size, which a Grab press reaches it by and its model stays inside; the colour
//! it is drawn in, and the icon it is shown by; and what it gives the seat that takes it,
//! through a rule there already is — a field a kind leaves unset leaves that rule as the brawl
//! rules have it. One file per kind, Data/bonuses/NAME.json, as the prop kinds are. What a seat
//! with it plays by is SeatRules'.
//!
//! Ported from the C# `BonusKind.cs`.

use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::vec4::Vec4;
use std::sync::Arc;

/// What a kind of bonus is (#307), the same for every one of it: its title, for the feed and the HUD; its size, which a Grab press reaches it by and its model stays inside; the colour it is drawn in, and the icon it is shown by; and what it gives the seat that takes it, through a rule there already is — a field a kind leaves unset leaves that rule as the brawl rules have it. One file per kind, Data/bonuses/NAME.json, as the prop kinds are. What a seat with it plays by is SeatRules'.
#[derive(Clone, Debug)]
pub struct BonusKind {
    /// The file it was read from, under the Data folder, or none for one written inline or made in code: what tells a kind two readers each read from one file as the same kind (BotProfile.WorthOf), as the Godot game's one resource a file is.
    pub resource_path: String,
    /// What the feed and the HUD call it.
    pub title: String,
    /// The size every bonus of the kind is, in metres: what a Grab press reaches it by, and what its model stays inside.
    pub radius: f64,
    pub height: f64,
    /// The colour a bonus of the kind is drawn in: red, green, blue and alpha.
    pub mark: Vec4,
    /// The icon a bonus of the kind is shown by, in its colour, by name: a glyph the scenes draw (BonusIcons); none, its colour alone.
    pub icon: String,
    /// Whether it gives its taker a spare cold meter (Double life): when the taker's meter runs out in the sea it fills again, once, and the bonus is spent.
    pub spare_meter: bool,
    /// How high its taker's jump lifts its feet, in metres (High jump; BrawlRules.JumpHeight), at the stamina a jump costs anyone; 0 leaves the brawl rules'. A railing holds back no body whose feet are over its top, so a jump higher than one stands clears it.
    pub jump_height: f64,
    /// The combined deck slope its taker holds at standing idle, and the tilt past which a face is no floor to it, in degrees (Sure footing; BrawlRules.GripAngleDeg, BrawlRules.StandLimitDeg); 0 leaves the brawl rules'. The brace's hold, and the floor it flips to past it, stay theirs (brace_holds_to): the same for every seat.
    pub grip_angle_deg: f64,
    pub stand_limit_deg: f64,
    /// The share of a shove's knockback its taker takes, quick or charged, before a brace takes its own share off (Steady); 1, the whole of it, as the brawl rules have it. 0…1. Nothing but a shove is touched: a crate's knockback, a falling funnel's and a body bowling it over are as they are for anyone.
    pub knockback_share: f64,
    /// The highest a ledge may stand above the sea for its taker to climb onto it, in metres (Strong arms; BrawlRules.ClimbReach), 0 leaving the brawl rules' — never lower than theirs; and how many times their ladder_speed it goes up a ladder at, 1 as they have it. The climb's least time and the cold a climber knocked back in loses stay theirs.
    pub climb_reach: f64,
    pub ladder_speed_mult: f64,
    /// What each further one of the kind gives its taker, as a share of what the one before it gave: a seat takes any number of a kind, and every one moves the rules its kind sets further (SeatRules), by less each time, toward the furthest any number of them brings them (StackedMost). 0…1: at 0 only the first gives anything; 1, every one the whole of it, is only for a kind that sets no rule (Double life: each a spare meter of its own), as rules moved so would have no furthest.
    pub stack_share: f64,
}

impl Default for BonusKind {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        BonusKind {
            resource_path: String::new(),
            title: String::new(),
            radius: 0.0,
            height: 0.0,
            mark: Vec4::new(1.0, 1.0, 1.0, 1.0),
            icon: String::new(),
            spare_meter: false,
            jump_height: 0.0,
            grip_angle_deg: 0.0,
            stand_limit_deg: 0.0,
            knockback_share: 1.0,
            climb_reach: 0.0,
            ladder_speed_mult: 1.0,
            stack_share: 0.5,
        }
    }
}

impl BonusKind {
    /// A copy of the kind, for a test to change without changing the loaded data.
    pub fn copy(&self) -> Arc<BonusKind> {
        Arc::new(self.clone())
    }

    /// How many times what one of the kind gives count of it give together: the first the whole of it, each further one stack_share of the one before.
    pub fn stacked(&self, count: i32) -> f64 {
        let mut total = 0.0;
        let mut gain = 1.0;
        for _ in 0..count {
            total += gain;
            gain *= self.stack_share;
        }

        total
    }

    /// How many times what one of the kind gives any number of it come to at most (Stacked): the furthest its rules ever go. Infinite at a stack_share of 1.
    pub fn stacked_most(&self) -> f64 {
        if self.stack_share < 1.0 {
            1.0 / (1.0 - self.stack_share)
        } else {
            f64::INFINITY
        }
    }

    /// What one more of the kind gives a seat with held of it, as a share of what the first gave: what a bot weighs the next one by.
    pub fn next_share(&self, held: i32) -> f64 {
        let mut gain = 1.0;
        for _ in 0..held {
            gain *= self.stack_share;
        }

        gain
    }

    /// Whether the kind moves a rule of its taker's (SeatRules): a jump, a slope, a shove's share, a climb reach or a ladder's pace.
    pub fn sets_a_rule(&self) -> bool {
        self.jump_height > 0.0
            || self.grip_angle_deg > 0.0
            || self.stand_limit_deg > 0.0
            || self.knockback_share != 1.0
            || self.climb_reach > 0.0
            || self.ladder_speed_mult != 1.0
    }

    /// Every reason this kind cannot be played — beside rules, the match's brawl rules, when they are given, for a seat holding one of it, and for one holding any number (SeatRules.AtMost, SeatRules.Problems); empty when it can.
    /// C# defaults: rules = null.
    pub fn problems(&self, rules: Option<&Arc<BrawlRules>>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.title.trim().is_empty() {
            found.push("bonus kind: a title".into());
        }

        if self.radius <= 0.0 || self.height <= 0.0 {
            found.push("bonus kind: a size is a radius and a height, both positive".into());
        }

        if self.knockback_share < 0.0 || self.knockback_share > 1.0 {
            found.push("bonus kind: a shove share within 0…1".into());
        }

        if self.jump_height < 0.0 || self.climb_reach < 0.0 || self.ladder_speed_mult <= 0.0 {
            found.push(
                "bonus kind: a jump and a climb reach of 0 or more, a ladder pace above 0".into(),
            );
        }

        if self.grip_angle_deg < 0.0 || self.stand_limit_deg < 0.0 {
            found.push("bonus kind: a grip angle and a stand limit of 0 or more".into());
        }

        if self.stack_share < 0.0 || self.stack_share > 1.0 {
            found.push("bonus kind: a stack share within 0…1".into());
            return found;
        }

        if self.stack_share == 1.0 && self.sets_a_rule() {
            found.push("bonus kind: a stack share under 1 for a kind that sets a rule".into());
            return found;
        }

        let Some(rules) = rules else {
            return found;
        };

        if self.stand_limit_deg >= rules.brace_holds_to {
            found.push("bonus kind: a stand limit under the brace's hold".into());
        }

        let held = vec![Arc::new(self.clone())];
        for seat in [
            SeatRules::of(rules, None, Some(&held)),
            SeatRules::at_most(rules, &held),
        ] {
            for problem in seat.problems(rules) {
                if !found.contains(&problem) {
                    found.push(problem);
                }
            }
        }

        found
    }
}
