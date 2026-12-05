//! A flat, standable rectangle in ship space (D6): x toward the bow, z to starboard, at a
//! height above the main deck.
//!
//! Ported from the C# `ShipPlatform.cs`.

use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;

/// A flat, standable rectangle in ship space (D6): x toward the bow, z to starboard, at a height above the main deck.
#[derive(Clone, Debug)]
pub struct ShipPlatform {
    /// What the deck is called, for people reading the data and the tests, and what a scenario's collapse names it by (D7).
    pub name: String,
    /// The rectangle in the ship's x/z plane: position is its (x, z) minimum corner.
    pub area: Rect2,
    pub height: f64,
    /// A slab, its underside at its height whatever stands under it: a face of the ship turned to a floor (Faces), whose solid is a blocker of its own. Else a deck over none is the top of the hull, solid all the way down (Surfaces).
    pub slab: bool,
    /// Fitted inside her lines: her hull (ShipHull) is lofted round her decks and what stood in her before, never round this, which stands where her hull already lets it (#148). No rule reads it; bots leave it out of her deck area (WalkGraph).
    pub fitted: bool,
}

impl Default for ShipPlatform {
    /// The C# field initializers; C#'s own default where there is none.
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

    pub fn contains(&self, x: f64, z: f64) -> bool {
        let end = self.area.end();
        x >= self.area.position.x && x <= end.x && z >= self.area.position.y && z <= end.y
    }

    /// Whether the segment from one point to another (x/z) lies along one of this platform's four edges, to within float precision: an edge's end is its corner plus its size, which single precision does not always land exactly.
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

    /// A platform as this one is, its own: what a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipPlatform {
        self.clone()
    }
}
