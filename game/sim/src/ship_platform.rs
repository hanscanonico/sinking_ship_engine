//! A flat standable rectangle in ship space (x to the bow, z to starboard) over the main deck.

use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;

#[derive(Clone, Debug)]
pub struct ShipPlatform {
    pub name: String,
    /// Position is its (x, z) minimum corner.
    pub area: Rect2,
    pub height: f64,
    /// Underside at its height, solid of its own; else a deck over none is solid to the keel.
    pub slab: bool,
    /// Inside her lines: her hull is not lofted round it; bots leave it out (WalkGraph).
    pub fitted: bool,
}

impl Default for ShipPlatform {
    fn default() -> Self {
        ShipPlatform {
            name: String::new(),
            area: Default::default(),
            height: 0.0,
            slab: false,
            fitted: false,
        }
    }
}

impl ShipPlatform {
    /// How far off an edge a railing's end may lie and still be on it.
    pub const EDGE: f64 = 0.001;

    /// Between a staircase's flights: of its stair, as a ramp is, and no deck (ADR 0404).
    pub const TREAD: &'static str = "stair tread";
    pub const HALF_LANDING: &'static str = "half landing";

    pub fn in_a_stair(&self) -> bool {
        self.name == Self::TREAD || self.name == Self::HALF_LANDING
    }

    pub fn contains(&self, x: f64, z: f64) -> bool {
        let end = self.area.end();
        x >= self.area.position.x && x <= end.x && z >= self.area.position.y && z <= end.y
    }

    /// Approximate: corner plus size does not always land exactly in single precision.
    pub fn edge_holds(&self, from: Vec2, to: Vec2) -> bool {
        let reach = self.area.grow(Self::EDGE);
        if !reach.has_point(from) || !reach.has_point(to) {
            return false;
        }

        let end = self.area.end();
        for x in [self.area.position.x, end.x] {
            if SimMath::is_equal_approx(from.x, x) && SimMath::is_equal_approx(to.x, x) {
                return true;
            }
        }

        for z in [self.area.position.y, end.y] {
            if SimMath::is_equal_approx(from.y, z) && SimMath::is_equal_approx(to.y, z) {
                return true;
            }
        }

        false
    }

    /// What a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipPlatform {
        self.clone()
    }
}
