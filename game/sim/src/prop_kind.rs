//! One kind of prop, data/props/NAME.json; one prop's form is its layout entry's (ShipProp).

use crate::brawl_rules::BrawlRules;
use crate::sim_math::SimMath;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct PropKind {
    pub holdable: bool,
    /// Holds bodies back, bears shoves, hurts railings, as cargo (Hazards); else walked through.
    pub solid: bool,
    /// A top bodies stand on, as a crate's; a chair has none yet holds bodies back all the same.
    pub lid: bool,
    /// Every prop of the kind this size; 0 where each has its own, as cargo.
    pub radius: f64,
    pub height: f64,
    /// Metres, both to lift it and afloat; 0 for the rules' cargo values.
    pub draft: f64,
    /// Floats anywhere aboard, pressed under the ceiling, where cargo meeting it would not.
    pub floats_aboard: bool,
    /// A body shares its speed with it by mass rather than leaning on it: furniture, not cargo.
    pub gives_way: bool,
    /// Only pushes a body it runs into, never staggers it, and never damages a railing.
    pub harmless: bool,
    /// m/s.
    pub carry_walk: f64,
    /// One that may not throws its shove quick, as an exhausted body does.
    pub carry_brace: bool,
    pub carry_charge: bool,
    /// A landed charged shove knocks it to its holder's feet.
    pub loose_on_charge: bool,
    /// Keeps its holder afloat in the sea.
    pub afloat: bool,
    /// Share of the open water's cold rate while afloat by it: above 0, so every match still ends.
    pub sea_cold_rate: f64,
}

impl Default for PropKind {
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

    /// Water over its underside that lifts it.
    pub fn lift(&self, rules: &Arc<BrawlRules>) -> f64 {
        if self.draft > 0.0 {
            self.draft
        } else {
            rules.crate_lift_depth
        }
    }

    /// Its underside's depth afloat.
    pub fn ride(&self, rules: &Arc<BrawlRules>, tall: f64) -> f64 {
        if self.draft > 0.0 {
            self.draft
        } else {
            SimMath::min(rules.crate_draft, tall * 0.5)
        }
    }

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
