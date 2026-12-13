use crate::sim_math::SimMath;
use crate::sinking::sea_physics::SeaPhysics;

/// Orifice and weir laws, solved over the step in closed form where there is one. Metres, seconds.
#[derive(Clone, Debug)]
pub struct OpeningFlow {
    discharge: f64,
    /// Worked out once: the solve asks the laws millions of times a bake.
    root_two_g: f64,
    weir_discharge: f64,
}

impl OpeningFlow {
    /// Metres of head under which flow goes as the head, not its root (Root).
    pub const LEVEL_HEAD: f64 = 1e-2;

    pub fn new(sea: &SeaPhysics) -> Self {
        let g = sea.gravity;
        let discharge = sea.discharge;
        OpeningFlow {
            discharge,
            root_two_g: SimMath::sqrt(2.0 * g),
            weir_discharge: 2.0 / 3.0 * discharge,
        }
    }

    /// Solved over the step so the head lands on the level and never past it.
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

    /// Linear under LevelHead: the root's infinite slope at the level no solve could follow.
    pub fn root(difference: f64) -> f64 {
        if difference >= Self::LEVEL_HEAD {
            return SimMath::sqrt(difference);
        }

        difference / SimMath::sqrt(Self::LEVEL_HEAD)
    }

    /// `give`: the upstream head's fall per m³ passed.
    pub fn weir(&self, width: f64, depth: f64, give: f64, seconds: f64) -> f64 {
        let rate = self.weir_discharge * width * self.root_two_g;
        if give <= 0.0 {
            return rate * depth * SimMath::sqrt(depth) * seconds;
        }

        let inverse_root = (1.0 / SimMath::sqrt(depth)) + (rate * give * seconds * 0.5);
        (depth - (1.0 / (inverse_root * inverse_root))) / give
    }

    /// m³/s: orifice where both sides are over it, weir over the rest of its wet height.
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
