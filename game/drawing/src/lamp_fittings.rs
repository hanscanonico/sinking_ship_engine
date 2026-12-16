//! What glows is a thing of its own (`Glow`), so ShipLamps can light each as its room is lit.

use crate::axes;
use crate::fittings::facing;
pub use crate::lamp_places::Hung;
use glam::{Mat4, Vec3};

pub const GLOBE: &str = "deckhead_light";
pub const CAGED: &str = "bulkhead_light";

/// Its cable's way in uppermost on a wall, toward her bow on a deckhead.
pub(crate) fn caged_place(hung: &Hung) -> Mat4 {
    let up = if hung.out.y.abs() > 0.9 {
        crate::axes::BOW
    } else {
        Vec3::Y
    };
    facing(axes::point(hung.mount), axes::point(hung.out), up)
}
