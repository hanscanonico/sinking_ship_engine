//! What a kind of bonus is, the same for every one of it: its title, size, colour and icon, and
//! what it gives the seat that takes it through a rule there already is (a field left unset leaves
//! that rule as the brawl rules have it). One file per kind, Data/bonuses/NAME.json.

use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::vec4::Vec4;
use std::sync::Arc;

/// What a kind of bonus is: its title, size, colour, icon and the rules it moves for its taker.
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
    /// The deck slope its taker holds at standing idle, and the tilt past which a face is no floor
    /// to it, in degrees; 0 leaves the brawl rules'. The brace's hold stays the same for every seat.
    pub grip_angle_deg: f64,
    pub stand_limit_deg: f64,
    /// The share of a shove's knockback its taker takes, quick or charged, before a brace takes its own share off (Steady); 1, the whole of it, as the brawl rules have it. 0…1. Nothing but a shove is touched: a crate's knockback, a falling funnel's and a body bowling it over are as they are for anyone.
    pub knockback_share: f64,
    /// The highest a ledge may stand above the sea for its taker to climb onto, in metres (0: the
    /// brawl rules', never lower than theirs), and its ladder speed as a multiple of theirs.
    pub climb_reach: f64,
    pub ladder_speed_mult: f64,
    /// How much faster its taker walks, wades, crawls and swims under its own power, and turns
    /// as quickly at that pace (Sprint): a multiple of the brawl rules' paces, each copy adding
    /// its share over 1. 1 leaves them.
    pub pace_mult: f64,
    /// A slide tackle: running or sliding into another seat at `tackle_from` m/s or more along
    /// the line between them knocks it over and sends it on at `tackle_share` of that speed,
    /// each copy adding its share. 0, no tackle.
    pub tackle_share: f64,
    pub tackle_from: f64,
    /// A brace kick: a shove thrown from a braced stance — Brace held as it lands, or standing
    /// where the deck pulls past its grip — lands with this multiple of its knockback, each copy
    /// adding its share over 1. 1, a shove like any.
    pub kick_mult: f64,
    /// Undertow: how far over a shove's reach of height a swimmer's shove reaches up, in metres,
    /// to pull a seat standing over it off its feet toward the sea. 0, no shove from the water.
    pub undertow_reach: f64,
    /// Heavy hands: its taker's shoves land with this multiple of their knockback (each copy
    /// adding its share over 1), stagger their target `shove_stagger` seconds longer and knock
    /// `knocks_loose` more of its bonuses loose.
    pub shove_mult: f64,
    pub shove_stagger: f64,
    pub knocks_loose: i32,
    /// Finder: how many of the nearest bonuses one copy points its taker to (drawn by the
    /// client), and what a bot holding it reads as a finder to look farther for bonuses by.
    pub finds: i32,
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
            pace_mult: 1.0,
            tackle_share: 0.0,
            tackle_from: 0.0,
            kick_mult: 1.0,
            undertow_reach: 0.0,
            shove_mult: 1.0,
            shove_stagger: 0.0,
            knocks_loose: 0,
            finds: 0,
        }
    }
}

impl BonusKind {
    /// A copy of the kind, for a test to change without changing the loaded data.
    pub fn copy(&self) -> Arc<BonusKind> {
        Arc::new(self.clone())
    }

    /// Whether the kind moves a rule of its taker's (SeatRules): a jump, a slope, a shove's share,
    /// a climb reach, a ladder's pace, or one of the powers of ADR 0109.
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
            || self.shove_mult != 1.0
            || self.shove_stagger > 0.0
            || self.knocks_loose > 0
            || self.finds > 0
    }

    /// Whether it slide-tackles (ADR 0109): some share of a closing speed passed on.
    pub fn gives_tackle(&self) -> bool {
        self.tackle_share > 0.0
    }

    /// Whether a shove from a braced stance lands harder for it: a kick (ADR 0109).
    pub fn gives_kick(&self) -> bool {
        self.kick_mult > 1.0
    }

    /// Whether its shove reaches up from the water to pull a seat in (Undertow, ADR 0109).
    pub fn gives_undertow(&self) -> bool {
        self.undertow_reach > 0.0
    }

    /// Every reason this kind cannot be played, beside the match's brawl rules when given, for a
    /// seat holding one of it — and so any number, each copy adding its whole (ADR 0104); empty
    /// when it can.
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
        if self.pace_mult < 1.0 || self.kick_mult < 1.0 || self.shove_mult < 1.0 {
            found.push("bonus kind: a pace, a kick and a shove multiple of 1 or more".into());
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

        let Some(rules) = rules else {
            return found;
        };

        // Every copy adds the whole of what one gives (ADR 0104), so a rule a kind moves must
        // move one way only: up from the brawl rules' — or, for a shove's share, down — and
        // any number of copies then stays on the side the physics reads.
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
