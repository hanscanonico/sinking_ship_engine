//! What glows is a thing of its own (`Glow`), so ShipLamps can light each as its room is lit.

use crate::axes;
use crate::fittings::{facing, Coats, Fittings};
pub use crate::lamp_places::Hung;
use crate::paint::Finish;
use glam::{Mat4, Vec3};

pub const GLOBE: &str = "deckhead_light";
pub const CAGED: &str = "bulkhead_light";

#[derive(Clone, Debug, PartialEq)]
pub struct Glow {
    pub part: &'static str,
    /// None for the whole part (a swinging globe).
    pub only: Option<Finish>,
    pub place: Mat4,
    pub inside: bool,
    /// Hangs whole from a node at its mounting face.
    pub swings: bool,
}

pub fn hang(fittings: &mut Fittings, hung: &Hung) -> Option<Glow> {
    let part = if hung.globe { GLOBE } else { CAGED };
    if !hung.fitted || !fittings.kit().has(part) {
        return None;
    }
    if hung.globe {
        return swinging(fittings, hung);
    }
    let glows = Finish::Glow;
    let place = caged_place(hung);
    let inside = fittings.inside(axes::point(hung.light));
    fittings.add_coated(part, place, inside, Coats::but(glows));
    Some(Glow {
        part,
        only: Some(glows),
        place,
        inside,
        swings: false,
    })
}

/// Its cable's way in uppermost on a wall, toward her bow on a deckhead.
pub(crate) fn caged_place(hung: &Hung) -> Mat4 {
    let up = if hung.out.y.abs() > 0.9 {
        crate::axes::BOW
    } else {
        Vec3::Y
    };
    facing(axes::point(hung.mount), axes::point(hung.out), up)
}

/// Hung whole under a node ShipLamps turns as it swings; its gallery casts no shadow.
pub fn swinging(fittings: &mut Fittings, hung: &Hung) -> Option<Glow> {
    if !hung.fitted || !fittings.kit().has(GLOBE) {
        return None;
    }
    Some(Glow {
        part: GLOBE,
        only: None,
        place: Mat4::from_translation(axes::point(hung.mount)),
        inside: fittings.inside(axes::point(hung.light)),
        swings: true,
    })
}
