//! A bonus spot of hers: a point on the floor of a room below her main deck, one per such room,
//! where a bonus can come aboard. The seed says which spot and when (BonusPlan).

use crate::vec3::Vec3;

/// A bonus spot of hers: a point on the floor of a room below her main deck, one per such room,
/// where a bonus can come aboard. The seed says which spot and when (BonusPlan).
#[derive(Clone, Debug)]
pub struct ShipBonusSpot {
    /// Where a bonus there lies, ship-local: a point on its room's floor.
    pub point: Vec3,
    /// The room it lies in, by its index in ShipLayout.Rooms. Left unset, -1, it lies in none, which ShipLayout.Problems() refuses.
    pub room: i32,
}

impl Default for ShipBonusSpot {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipBonusSpot {
            point: Default::default(),
            room: -1,
        }
    }
}
