use crate::sim_math::SimMath;
use crate::sim_text::SimText;
use crate::vec2::Vec2;

/// A cut across the hull at X, keel to sheer with deckhouses, standing for Length about it.
#[derive(Clone, Debug)]
pub struct HullSection {
    pub x: f64,
    pub length: f64,
    /// Closed and counter-clockwise in (z, y): z to starboard, y up.
    pub outline: Vec<Vec2>,
}

impl Default for HullSection {
    fn default() -> Self {
        HullSection {
            x: 0.0,
            length: 0.0,
            outline: Default::default(),
        }
    }
}

impl HullSection {
    /// How far out it stands at that height, 0 where the outline does not reach it.
    pub fn reach(&self, y: f64, side: i32) -> f64 {
        let shell = self.shell_at(y, side);
        if shell.is_nan() {
            0.0
        } else {
            SimMath::abs(shell)
        }
    }

    /// Side 1 starboard, -1 port; NaN where the outline does not reach that height.
    pub fn shell_at(&self, y: f64, side: i32) -> f64 {
        let mut outermost = f64::NEG_INFINITY;
        let count = self.outline.len();
        for index in 0..count {
            let a = self.outline[index];
            let b = self.outline[(index + 1) % count];
            if a.y == b.y || (a.y - y) * (b.y - y) > 0.0 {
                continue;
            }

            let z = a.x + ((b.x - a.x) * (y - a.y) / (b.y - a.y));
            outermost = SimMath::max(outermost, z * f64::from(side));
        }

        if outermost > f64::NEG_INFINITY {
            outermost * f64::from(side)
        } else {
            f64::NAN
        }
    }

    pub fn shells_at(&self, heights: &[f64], side: i32) -> Vec<f64> {
        heights
            .iter()
            .map(|&height| self.shell_at(height, side))
            .collect()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.length <= 0.0 {
            found.push(format!(
                "structure: section at x {} has no length",
                SimText::num(self.x)
            ));
        }

        if self.outline.len() < 3 {
            found.push(format!(
                "structure: section at x {} has no outline",
                SimText::num(self.x)
            ));
            return found;
        }

        let mut twice = 0.0;
        let count = self.outline.len();
        for index in 0..count {
            let a = self.outline[index];
            let b = self.outline[(index + 1) % count];
            twice += (a.x * b.y) - (b.x * a.y);
        }

        if twice <= 0.0 {
            found.push(format!(
                "structure: section at x {} is not counter-clockwise",
                SimText::num(self.x)
            ));
        }

        found
    }
}
