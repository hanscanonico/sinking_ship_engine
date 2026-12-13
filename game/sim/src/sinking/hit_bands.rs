//! A scenario's iceberg-hit bands (her hit zone is ShipStructure's); each x to y, ship metres.

use crate::vec2::Vec2;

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

        found
    }
}
