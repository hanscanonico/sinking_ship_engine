//! One cut across the hull (§5b.2): the outline of everything enclosed at X — the hull from its
//! keel to its sheer and the deckhouses on it — standing for the stretch of hull Length long
//! about it. Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/HullSection.cs`.

use crate::sim_math::SimMath;
use crate::sim_text::SimText;
use crate::vec2::Vec2;

/// One cut across the hull (§5b.2): the outline of everything enclosed at X — the hull from its keel to its sheer and the deckhouses on it — standing for the stretch of hull Length long about it. Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct HullSection {
    /// Where along the ship it is cut, and the length of hull it stands for, centred on it.
    pub x: f64,
    pub length: f64,
    /// Closed and counter-clockwise in (z, y) — z to starboard, y up — its last point joining its first.
    pub outline: Vec<Vec2>,
}

impl Default for HullSection {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        HullSection {
            x: 0.0,
            length: 0.0,
            outline: Default::default(),
        }
    }
}

impl HullSection {
    /// The z of the outline's outermost point at a height on a side — 1 for starboard, -1 for port: where her shell stands there; NaN where the outline does not reach that height.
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

    /// ShellAt() at each of some heights on a side.
    pub fn shells_at(&self, heights: &[f64], side: i32) -> Vec<f64> {
        heights
            .iter()
            .map(|&height| self.shell_at(height, side))
            .collect()
    }

    /// Every reason this section cannot be read; empty when it can.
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
