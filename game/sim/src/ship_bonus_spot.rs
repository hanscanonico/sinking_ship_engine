//! A point on the floor of a room below her main deck, one per such room (see BonusPlan).

use crate::vec3::Vec3;

#[derive(Clone, Debug)]
pub struct ShipBonusSpot {
    /// Ship-local.
    pub point: Vec3,
    /// Index in ShipLayout.Rooms; -1 is none, which ShipLayout.Problems() refuses.
    pub room: i32,
}

impl Default for ShipBonusSpot {
    fn default() -> Self {
        ShipBonusSpot {
            point: Default::default(),
            room: -1,
        }
    }
}
