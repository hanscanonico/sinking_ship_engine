//! A named room in ship space (D6): an annotation over the platforms it stands on and the walls
//! round it, read by the lint, the bots' walk graph, the HUD and the greybox. One rule reads
//! it, and only its floor: a bonus comes to the room's spot only while no water stands anywhere
//! on it (#311). The walls are blockers and stop bodies as blockers do, and the water inside is
//! its cells' own, each at its level (D7).
//!
//! Ported from the C# `ShipRoom.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::rect2::Rect2;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// A gap in a room's walls along one of its sides: a doorway, open, never closed.
#[derive(Clone, Debug)]
pub struct Door {
    /// The gap's two ends in the ship's x/z plane, along the room's side.
    pub from: Vec2,
    pub to: Vec2,
    /// Unit vector in the ship plane, out of the room.
    pub outward: Vec2,
}

impl Door {
    pub fn new(gap_from: Vec2, gap_to: Vec2, out_of_room: Vec2) -> Self {
        todo!()
    }

    pub fn width(&self) -> f64 {
        todo!()
    }

    pub fn middle(&self) -> Vec2 {
        todo!()
    }
}

/// A named room in ship space (D6): an annotation over the platforms it stands on and the walls round it, read by the lint, the bots' walk graph, the HUD and the greybox. One rule reads it, and only its floor: a bonus comes to the room's spot only while no water stands anywhere on it (#311). The walls are blockers and stop bodies as blockers do, and the water inside is its cells' own, each at its level (D7).
#[derive(Clone, Debug)]
pub struct ShipRoom {
    pub name: String,
    /// The floor in the ship's x/z plane, out to the middle of its walls: position is its (x, z) minimum corner.
    pub area: Rect2,
    /// The height of the deck it stands on.
    pub floor_height: f64,
    /// A crawl space: somewhere on its floor the headroom is enough to crawl, not to stand (BrawlRules.crawl_height). The lint holds every other room's floor to standing headroom; a body crawls wherever the headroom is that low, marked or not.
    pub crawl_space: bool,
}

impl Default for ShipRoom {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipRoom {
            name: String::new(),
            area: Default::default(),
            floor_height: 0.0,
            crawl_space: false,
        }
    }
}

impl ShipRoom {
    /// A room as this one is, its own: what a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipRoom {
        todo!()
    }

    /// Whether feet at a point stand in this room: inside its area, within a step of its floor.
    pub fn holds(&self, ship_point: Vec3, step: f64) -> bool {
        todo!()
    }

    /// Every gap in the walls along this room's four sides for a body so tall standing on its floor — what stands where, the surfaces answer.
    pub fn doors(&self, surfaces: &mut Surfaces, body_height: f64, step: f64) -> Vec<Door> {
        todo!()
    }
}
