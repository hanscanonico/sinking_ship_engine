//! One file per kind, Data/bonuses/NAME.json; a rule left unset stays the brawl rules'.

use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::vec4::Vec4;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct BonusKind {
    /// Tells two reads of one file as the same kind (BotProfile.WorthOf), as Godot's resources.
    pub resource_path: String,
    pub title: String,
    /// Metres: what a Grab reaches it by and its model stays inside.
    pub radius: f64,
    pub height: f64,
    pub mark: Vec4,
    /// A glyph the scenes draw (BonusIcons); none, its colour alone.
    pub icon: String,
    /// Double life: a meter run out in the sea fills again, once.
    pub spare_meter: bool,
    /// Metres; a jump higher than a railing stands clears it. 0 leaves the brawl rules'.
    pub jump_height: f64,
    /// Degrees; 0 leaves the brawl rules'. The brace's hold stays the same for every seat.
    pub grip_angle_deg: f64,
    pub stand_limit_deg: f64,
    /// Share of a shove's knockback taken, 0…1, before a brace's; only a shove's is touched.
    pub knockback_share: f64,
    /// Metres over the sea; 0 leaves the brawl rules'.
    pub climb_reach: f64,
    pub ladder_speed_mult: f64,
    /// Sprint: each copy adds its share over 1.
    pub pace_mult: f64,
    /// Slide tackle: from `tackle_from` m/s closing, the hit seat sent on at this share of it.
    pub tackle_share: f64,
    pub tackle_from: f64,
    /// Brace kick: a shove from a braced stance, each copy adding its share over 1.
    pub kick_mult: f64,
    /// Metres over a shove's reach a swimmer's shove pulls a seat standing over it into the sea.
    pub undertow_reach: f64,
    /// Undertow: a swimmer's pace, each copy adding its share over 1, on top of Sprint's.
    pub swim_pace_mult: f64,
    /// Heavy hands: each copy adds its share over 1.
    pub shove_mult: f64,
    /// Seconds.
    pub shove_stagger: f64,
    pub knocks_loose: i32,
    /// 0…1: what one copy leaves of the chance a shove knocks each held bonus loose (Steady).
    pub loose_share: f64,
    /// How many nearest bonuses one copy points to; a bot holding it looks farther.
    pub finds: i32,
    /// Tireless: the stamina it holds and regains a second, each copy adding its share over 1.
    pub stamina_mult: f64,
}

impl Default for BonusKind {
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
            pace_mult: 1.0,
            tackle_share: 0.0,
            tackle_from: 0.0,
            kick_mult: 1.0,
            undertow_reach: 0.0,
            swim_pace_mult: 1.0,
            shove_mult: 1.0,
            shove_stagger: 0.0,
            knocks_loose: 0,
            loose_share: 1.0,
            finds: 0,
            stamina_mult: 1.0,
        }
    }
}

impl BonusKind {
    /// For a test to change without changing the loaded data.
    pub fn copy(&self) -> Arc<BonusKind> {
        Arc::new(self.clone())
    }

    /// Powers per ADR 0109.
    pub fn sets_a_rule(&self) -> bool {
        self.jump_height > 0.0
            || self.grip_angle_deg > 0.0
            || self.stand_limit_deg > 0.0
            || self.knockback_share != 1.0
            || self.climb_reach > 0.0
            || self.ladder_speed_mult != 1.0
            || self.pace_mult != 1.0
            || self.gives_tackle()
            || self.gives_kick()
            || self.gives_undertow()
            || self.swim_pace_mult != 1.0
            || self.shove_mult != 1.0
            || self.shove_stagger > 0.0
            || self.knocks_loose > 0
            || self.loose_share != 1.0
            || self.finds > 0
            || self.stamina_mult != 1.0
    }

    pub fn gives_tackle(&self) -> bool {
        self.tackle_share > 0.0
    }

    pub fn gives_kick(&self) -> bool {
        self.kick_mult > 1.0
    }

    pub fn gives_undertow(&self) -> bool {
        self.undertow_reach > 0.0
    }

    /// For one held, and so any number: each copy adds its whole (ADR 0104).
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

        // The powers (ADR 0109) move one way only too: faster, harder, farther, never less.
        if self.pace_mult < 1.0
            || self.swim_pace_mult < 1.0
            || self.kick_mult < 1.0
            || self.shove_mult < 1.0
        {
            found.push(
                "bonus kind: a pace, a swim pace, a kick and a shove multiple of 1 or more".into(),
            );
        }

        if self.tackle_share < 0.0 || (self.tackle_share > 0.0 && self.tackle_from <= 0.0) {
            found.push("bonus kind: a tackle share of 0 or more, from a speed above 0".into());
        }

        if self.undertow_reach < 0.0
            || self.shove_stagger < 0.0
            || self.knocks_loose < 0
            || self.finds < 0
        {
            found.push(
                "bonus kind: an undertow reach, a stagger, a count knocked loose and found of 0 or more"
                    .into(),
            );
        }

        if self.loose_share < 0.0 || self.loose_share > 1.0 {
            found.push("bonus kind: a loose share within 0…1".into());
        }

        if self.stamina_mult < 1.0 {
            found.push("bonus kind: a stamina multiple of 1 or more".into());
        }

        let Some(rules) = rules else {
            return found;
        };

        // Copies add up (ADR 0104): a rule moves one way only, so any count stays readable.
        let below = |set: f64, theirs: f64| set > 0.0 && set < theirs;
        if below(self.jump_height, rules.jump_height)
            || below(self.grip_angle_deg, rules.grip_angle_deg)
            || below(self.stand_limit_deg, rules.stand_limit_deg)
            || below(self.climb_reach, rules.climb_reach)
            || self.ladder_speed_mult < 1.0
        {
            found.push("bonus kind: a rule it sets no lower than the brawl rules'".into());
        }

        // A grip angle rising faster than the stand limit would pass it at some count.
        let rise = |set: f64, theirs: f64| if set > 0.0 { set - theirs } else { 0.0 };
        if rise(self.grip_angle_deg, rules.grip_angle_deg)
            > rise(self.stand_limit_deg, rules.stand_limit_deg)
        {
            found.push("bonus kind: a grip angle rising no faster than its stand limit".into());
        }

        let held = vec![Arc::new(self.clone())];
        for problem in SeatRules::of(rules, None, Some(&held)).problems(rules) {
            if !found.contains(&problem) {
                found.push(problem);
            }
        }

        found
    }
}
