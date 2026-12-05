//! The bands a match's iceberg hit is drawn from (§5b.2): a scenario's, not a ship's — where on
//! her shell a gash can be at all is her hit zone (ShipStructure). Each band is from x to y.
//! Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/HitBands.cs`.

use crate::vec2::Vec2;

/// The bands a match's iceberg hit is drawn from (§5b.2): a scenario's, not a ship's — where on her shell a gash can be at all is her hit zone (ShipStructure). Each band is from x to y. Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct HitBands {
    /// Seconds after the scenario's start.
    pub moment: Vec2,
    /// The chance it strikes her starboard side; the rest of the time, her port side.
    pub starboard: f64,
    /// Where along her the gash starts, and how far forward it runs from there.
    pub start_x: Vec2,
    pub length: Vec2,
    /// How far under her waterline each end of the gash is; below 0, above it.
    pub depth: Vec2,
    /// How wide the gash would be as one even slit, in metres: drawn evenly on a log scale, so a pinhole is as likely as a little more than one.
    pub width: Vec2,
    /// How deep it reaches inboard from her shell, in metres.
    pub bite: Vec2,
    /// Each cell's share of the gash is its share of the length times a factor from this band: real damage is uneven.
    pub unevenness: Vec2,
    /// A cell the gash runs through for less than this many metres is not holed: a sliver of a run opens nothing worth the name.
    pub least_run: f64,
    /// A watertight wall within this many metres of either end of the gash keeps this share of its strength.
    pub weakens_within: f64,
    pub weakened_to: f64,
}

impl Default for HitBands {
    /// The C# field initializers; C#'s own default where there is none.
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
        }
    }
}

impl HitBands {
    /// Every reason these bands cannot be drawn from; empty when they can.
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

        found
    }
}
