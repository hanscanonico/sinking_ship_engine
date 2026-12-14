//! A scenario's iceberg-hit bands (her hit zone is ShipStructure's); each x to y, ship metres.

use crate::vec2::Vec2;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct HitBands {
    /// Seconds after the scenario's start.
    pub moment: Vec2,
    /// Chance of her starboard side; else port.
    pub starboard: f64,
    /// Where the gash starts, and how far forward it runs.
    pub start_x: Vec2,
    pub length: Vec2,
    /// Under her waterline at each end; below 0, above it.
    pub depth: Vec2,
    /// As one even slit, metres; drawn on a log scale, so a pinhole is as likely as more.
    pub width: Vec2,
    /// Metres inboard from her shell.
    pub bite: Vec2,
    /// Scales each cell's share of the gash: real damage is uneven.
    pub unevenness: Vec2,
    /// Metres: a cell run through for less is not holed.
    pub least_run: f64,
    /// A watertight wall within this many metres of a gash end keeps `weakened_to` of its strength.
    pub weakens_within: f64,
    pub weakened_to: f64,
    /// Wounds a match, least to most; none drawn as one hit from the bands above (ADR 0146).
    pub wounds: Vec2,
    pub causes: Vec<Arc<WoundCause>>,
}

/// One realistic way she is holed; each x to y, as the bands' (ADR 0146).
#[derive(Clone, Debug)]
pub struct WoundCause {
    pub name: String,
    /// Lower case, for the results: "struck head-on, her bow crushed".
    pub told: String,
    /// As the first wound; 0 only ever with another.
    pub weight: f64,
    /// Else no hole: the watertight wall nearest its start is weakened (a bunker fire).
    pub breach: bool,
    /// Holed on both sides alike, as a bow crushed head-on.
    pub mirrored: bool,
    pub starboard: f64,
    pub start_x: Vec2,
    pub length: Vec2,
    pub depth: Vec2,
    pub width: Vec2,
    pub bite: Vec2,
    /// The causes a wound after it is drawn from, by name.
    pub with: Vec<String>,
}

impl WoundCause {
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let named = format!("hit cause {}", self.name);
        for band in [self.start_x, self.length, self.depth, self.width, self.bite] {
            if band.y < band.x {
                found.push(format!(
                    "{named}: every band must run from its least to its most"
                ));
                break;
            }
        }

        if self.length.x <= 0.0 || self.width.x <= 0.0 || self.bite.x <= 0.0 {
            found.push(format!(
                "{named}: its length, width and bite must be more than 0"
            ));
        }

        if self.weight < 0.0 || (!self.breach && self.weight > 0.0) {
            found.push(format!(
                "{named}: a weight of 0 or more, 0 when it holes nothing"
            ));
        }

        if self.starboard < 0.0 || self.starboard > 1.0 {
            found.push(format!(
                "{named}: the chance of her starboard side must be within 0…1"
            ));
        }

        found
    }
}

impl Default for HitBands {
    fn default() -> Self {
        HitBands {
            moment: Default::default(),
            starboard: 0.5,
            start_x: Default::default(),
            length: Default::default(),
            depth: Default::default(),
            width: Default::default(),
            bite: Default::default(),
            unevenness: Default::default(),
            least_run: 0.0,
            weakens_within: 0.0,
            weakened_to: 0.0,
            wounds: Vec2::ZERO,
            causes: Vec::new(),
        }
    }
}

impl HitBands {
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        for band in [
            self.moment,
            self.start_x,
            self.length,
            self.depth,
            self.width,
            self.bite,
            self.unevenness,
        ] {
            if band.y < band.x {
                found.push("hit: every band must run from its least to its most".to_string());
                break;
            }
        }

        if self.moment.x < 0.0 {
            found.push("hit: its moment must not come before the scenario starts".to_string());
        }

        if self.starboard < 0.0 || self.starboard > 1.0 {
            found.push("hit: the chance of her starboard side must be within 0…1".to_string());
        }

        if self.length.x <= 0.0
            || self.width.x <= 0.0
            || self.bite.x <= 0.0
            || self.unevenness.x <= 0.0
        {
            found.push(
                "hit: its length, width, bite and unevenness must be more than 0".to_string(),
            );
        }

        if self.least_run < 0.0 {
            found.push("hit: the least run must not be negative".to_string());
        }

        if self.weakens_within < 0.0 || self.weakened_to <= 0.0 || self.weakened_to > 1.0 {
            found.push("hit: a weakened wall keeps a share of its strength within 0…1".to_string());
        }

        if !self.causes.is_empty() {
            if self.wounds.x < 1.0 || self.wounds.y < self.wounds.x {
                found.push("hit: wounds must run up from 1".to_string());
            }

            if !self.causes.iter().any(|cause| cause.weight > 0.0) {
                found.push("hit: some cause must be able to come first".to_string());
            }

            for cause in &self.causes {
                found.extend(cause.problems());
                for name in &cause.with {
                    if self.cause(name).is_none() {
                        found.push(format!("hit cause {}: no cause {name}", cause.name));
                    }
                }
            }
        }

        found
    }

    pub fn cause(&self, name: &str) -> Option<&Arc<WoundCause>> {
        self.causes.iter().find(|cause| cause.name == name)
    }
}
