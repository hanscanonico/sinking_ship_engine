//! What a kind of prop is (#273), the same for every prop of the kind: whether a Grab press may
//! take it and what holding it costs — its holder's rules read it (SeatRules) — whether it is
//! solid, how it meets bodies and the water while it lies loose, and what it does in the sea.
//! What is about one prop's form — where it starts, its size, mass and grip — is its layout
//! entry's (ShipProp). One file per kind, Data/props/NAME.json, as the bot tiers are one per
//! tier. The kinds there are, by name, are a PropKinds: the Godot game's PropKind.named and
//! PropKind.names, which keep what they load in a static.
//!
//! Ported from the C# `PropKind.cs`.

use crate::brawl_rules::BrawlRules;
use crate::sim_math::SimMath;
use std::sync::Arc;

/// What a kind of prop is (#273), the same for every prop of the kind: whether a Grab press may take it and what holding it costs — its holder's rules read it (SeatRules) — whether it is solid, how it meets bodies and the water while it lies loose, and what it does in the sea. What is about one prop's form — where it starts, its size, mass and grip — is its layout entry's (ShipProp). One file per kind, Data/props/NAME.json, as the bot tiers are one per tier. The kinds there are, by name, are a PropKinds: the Godot game's PropKind.named and PropKind.names, which keep what they load in a static.
#[derive(Clone, Debug)]
pub struct PropKind {
    /// Whether a Grab press may take it.
    pub holdable: bool,
    /// Whether it holds bodies back, its lid is a surface, a shove lands on it, it runs into bodies and it damages railings, as cargo does (Hazards); one that is not, bodies walk through, and it meets only her walls, blockers, railings and solid props.
    pub solid: bool,
    /// Whether a solid one's top is a surface a body stands and lands on, as a crate's lid is; one with none — a chair, its top a back rail — holds bodies back all the same.
    pub lid: bool,
    /// The size every prop of the kind is (ShipProp.radius, ShipProp.height) — its model stays inside it; 0 for a kind whose props are each their own size, as cargo is.
    pub radius: f64,
    pub height: f64,
    /// How deep the water stands over its underside as it lifts it, and how deep its underside rides under the water afloat, in metres; 0 for cargo's: lifted at the rules' crate_lift_depth, riding their crate_draft deep — or half its height, for one less than twice that tall. Furniture rides low, its top near the water, and stands until then.
    pub draft: f64,
    /// Whether in the water inside her it floats wherever it is: falling into it, it comes down afloat, and afloat it rides pressed under the ceiling over it — lost only as the sea sweeps it off her (crate_adrift_depth) or with nothing under it, never as cargo is when it falls in or its top meets the ceiling.
    pub floats_aboard: bool,
    /// Whether a body moving into it pushes it before it rather than leaning on it as on a wall: the two share the speed into it by their masses — furniture, not laden cargo.
    pub gives_way: bool,
    /// Whether, running into a body however fast, it only pushes it, by the two masses, never staggering it, and crossing a railing never damages it: too light to hurt anyone.
    pub harmless: bool,
    /// The fastest a body holding it walks, in m/s.
    pub carry_walk: f64,
    /// Whether a body holding it may brace, and charge a shove: one that may not throws its shove quick, as an exhausted one does.
    pub carry_brace: bool,
    pub carry_charge: bool,
    /// Whether a landed charged shove knocks it out of its holder's hands, at its feet.
    pub loose_on_charge: bool,
    /// Whether it keeps its holder afloat in the sea, and the share of the open water's rate the holder's cold meter drains at while it does: above 0, so every match still ends. In a pocket of trapped air the lower of this and pocket_cold_rate drains.
    pub afloat: bool,
    pub sea_cold_rate: f64,
}

impl Default for PropKind {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        PropKind {
            holdable: false,
            solid: false,
            lid: false,
            radius: 0.0,
            height: 0.0,
            draft: 0.0,
            floats_aboard: false,
            gives_way: false,
            harmless: false,
            carry_walk: 0.0,
            carry_brace: false,
            carry_charge: false,
            loose_on_charge: false,
            afloat: false,
            sea_cold_rate: 0.0,
        }
    }
}

impl PropKind {
    pub const DIRECTORY: &str = "props";

    /// How deep the water over the underside of one of this kind lifts it: its draft, or for cargo's the rules' crate_lift_depth.
    pub fn lift(&self, rules: &Arc<BrawlRules>) -> f64 {
        if self.draft > 0.0 {
            self.draft
        } else {
            rules.crate_lift_depth
        }
    }

    /// How deep the underside of one of this kind so tall rides under the water afloat: its draft, or cargo's — the rules' crate_draft, or half its height.
    pub fn ride(&self, rules: &Arc<BrawlRules>, tall: f64) -> f64 {
        if self.draft > 0.0 {
            self.draft
        } else {
            SimMath::min(rules.crate_draft, tall * 0.5)
        }
    }

    /// Every reason this kind cannot be played; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.radius < 0.0 || self.height < 0.0 || (self.radius == 0.0) != (self.height == 0.0) {
            found.push(
                "prop kind: a size is a radius and a height, both positive or both 0".to_string(),
            );
        }

        if self.holdable && self.carry_walk <= 0.0 {
            found.push("prop kind: one that can be held needs a positive carry_walk".to_string());
        }

        if self.afloat && (self.sea_cold_rate <= 0.0 || self.sea_cold_rate > 1.0) {
            found.push(
                "prop kind: sea_cold_rate must be above 0 and at most 1: the cold still ends"
                    .to_string(),
            );
        }

        if self.afloat && !self.holdable {
            found.push("prop kind: only one that can be held keeps its holder afloat".to_string());
        }

        if self.draft < 0.0 || (self.height > 0.0 && self.draft > self.height) {
            found
                .push("prop kind: a draft is 0 or more, and no deeper than its height".to_string());
        }

        if !self.solid && (self.lid || self.gives_way || self.harmless) {
            found.push(
                "prop kind: only a solid one has a lid, gives way or is harmless".to_string(),
            );
        }

        found
    }
}
