//! One cut across the hull (§5b.2): the outline of everything enclosed at X — the hull from its
//! keel to its sheer and the deckhouses on it — standing for the stretch of hull Length long
//! about it. Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/HullSection.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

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
        todo!()
    }

    /// ShellAt() at each of some heights on a side.
    pub fn shells_at(&self, heights: &[f64], side: i32) -> Vec<f64> {
        todo!()
    }

    /// Every reason this section cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }
}
