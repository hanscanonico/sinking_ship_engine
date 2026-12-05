//! The laws water passes an opening by (§5b.1), as SinkStepper's step asks them: the orifice
//! law where both sides stand over it, the weir law over a sill, a wall's opening part under
//! and part over, each solved over the step where it has a closed form. Only +, −, ×, ÷ and
//! square roots on 64-bit floats run here (D4, R21). Metres, seconds.
//!
//! Ported from the C# `Sinking/OpeningFlow.cs`.

use crate::sim_math::SimMath;
use crate::sinking::sea_physics::SeaPhysics;
use std::sync::Arc;

/// The laws water passes an opening by (§5b.1), as SinkStepper's step asks them: the orifice law where both sides stand over it, the weir law over a sill, a wall's opening part under and part over, each solved over the step where it has a closed form. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Metres, seconds.
#[derive(Clone, Debug)]
pub struct OpeningFlow {
    g: f64,
    discharge: f64,
    /// √(2g), and ⅔ × discharge — the weir law's first product — worked out once: each law takes them as it would have worked them, and the solve asks the laws millions of times a bake.
    root_two_g: f64,
    weir_discharge: f64,
}

impl OpeningFlow {
    /// Under LevelHead an opening passes water in proportion to the head, not its root (Root). Metres.
    pub const LEVEL_HEAD: f64 = 1e-2;

    pub fn new(sea: &SeaPhysics) -> Self {
        let g = sea.gravity;
        let discharge = sea.discharge;
        OpeningFlow {
            g,
            discharge,
            root_two_g: SimMath::sqrt(2.0 * g),
            weir_discharge: 2.0 / 3.0 * discharge,
        }
    }

    /// The water an opening of area passes in seconds with a difference of head across it, the two sides' heads moving give together per m³ it passes: the orifice law, discharge × area × √(2g × difference), solved over the step — the root of the difference falls evenly — so it lands on the level and never past it.
    pub fn orifice(&self, area: f64, difference: f64, give: f64, seconds: f64) -> f64 {
        let rate = self.discharge * area * self.root_two_g;
        if give <= 0.0 {
            return rate * Self::root(difference) * seconds;
        }

        let falling = SimMath::sqrt(difference) - (rate * give * seconds * 0.5);
        let left = if falling > 0.0 {
            falling * falling
        } else {
            0.0
        };
        (difference - left) / give
    }

    /// The square root of the head difference across an opening, but in proportion to it under LevelHead: the root's slope runs to infinity at the level, which no real opening's flow does and no solve for a held head could follow.
    pub fn root(difference: f64) -> f64 {
        if difference >= Self::LEVEL_HEAD {
            return SimMath::sqrt(difference);
        }

        // C#'s static readonly RootLevelHead: √LevelHead, worked out once.
        difference / SimMath::sqrt(Self::LEVEL_HEAD)
    }

    /// The water a sill of width passes in seconds with depth of water over it, the upstream side's head falling give per m³: the weir law, ⅔ × discharge × width × √(2g) × depth^1.5, solved over the step.
    pub fn weir(&self, width: f64, depth: f64, give: f64, seconds: f64) -> f64 {
        let rate = self.weir_discharge * width * self.root_two_g;
        if give <= 0.0 {
            return rate * depth * SimMath::sqrt(depth) * seconds;
        }

        let inverse_root = (1.0 / SimMath::sqrt(depth)) + (rate * give * seconds * 0.5);
        (depth - (1.0 / (inverse_root * inverse_root))) / give
    }

    /// The flow through a wall's opening width wide from bottom to top, the water at high on one side and low on the other, in m³/s: the orifice law where both sides are over it, the weir law summed over the rest of its wet height.
    pub fn wall_flow(&self, width: f64, bottom: f64, top: f64, high: f64, low: f64) -> f64 {
        let rate = self.discharge * width * self.root_two_g;
        let mut flow = 0.0;
        let under = SimMath::min(low, top) - bottom;
        if under > 0.0 {
            flow += rate * under * Self::root(high - low);
        }

        let from = SimMath::max(bottom, low);
        let to = SimMath::min(top, high);
        if to > from {
            let deep = high - from;
            let shallow = high - to;
            flow += rate * 2.0 / 3.0
                * ((deep * SimMath::sqrt(deep)) - (shallow * SimMath::sqrt(shallow)));
        }

        flow
    }
}
