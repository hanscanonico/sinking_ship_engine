//! A point on the floor of a room below her main deck, one per such room (see BonusPlan).

use crate::vec3::Vec3;

/// Whether a bonus may lie at a spot from the match's start (ADR 0610).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FromStart {
    #[default]
    No = 0,
    /// And come there later, as at any spot.
    Also = 1,
    /// None comes there later: a room's second spot, so that the supply stays as it was.
    Only = 2,
}

impl FromStart {
    pub const ALL: [FromStart; 3] = [FromStart::No, FromStart::Also, FromStart::Only];
}

#[derive(Clone, Debug)]
pub struct ShipBonusSpot {
    /// Ship-local.
    pub point: Vec3,
    /// Index in ShipLayout.Rooms; -1 is none, which ShipLayout.Problems() refuses.
    pub room: i32,
    pub from_start: FromStart,
}

impl Default for ShipBonusSpot {
    fn default() -> Self {
        ShipBonusSpot {
            point: Default::default(),
            room: -1,
            from_start: FromStart::No,
        }
    }
}
