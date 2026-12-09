//! A lamp's fitting where LampPlaces hangs it: a globe under a deckhead or a caged well-glass.
//! What glows of it is a thing of its own (`Glow`), so ShipLamps can light each as its room is
//! lit, and a globe hangs from a node of its own so it can swing (`swinging`).

use crate::axes;
use crate::fittings::{facing, Coats, Fittings};
pub use crate::lamp_places::Hung;
use crate::paint::Finish;
use glam::{Mat4, Vec3};

pub const GLOBE: &str = "deckhead_light";
pub const CAGED: &str = "bulkhead_light";

/// What glows of a lamp's fitting, for the client to hang under the lamp: the part, its meshes
/// of one finish only, where (in her ship space), and whether it is inside her.
#[derive(Clone, Debug, PartialEq)]
pub struct Glow {
    pub part: &'static str,
    /// Its meshes of this finish only; None for the whole part (a swinging globe).
    pub only: Option<Finish>,
    pub place: Mat4,
    pub inside: bool,
    /// Whether it hangs whole from a node at its mounting face, to swing.
    pub swings: bool,
}

/// Hangs a lamp's fitting and gives what glows of it, or None where the lamp has none.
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

/// Where the caged fitting stands, in her ship space: out of its face — a part's mesh has the
/// wall it stands on behind it —, its cable's way in uppermost on a wall and toward her bow on
/// a deckhead.
pub(crate) fn caged_place(hung: &Hung) -> Mat4 {
    let up = if hung.out.y.abs() > 0.9 {
        crate::axes::BOW
    } else {
        Vec3::Y
    };
    facing(axes::point(hung.mount), axes::point(hung.out), up)
}

/// A globe hung whole — its brass gallery and its opal glass — under a node at its mounting
/// face on the deckhead (the node ShipLamps turns as it swings), rather than set down for
/// good; its glass (Finish::Opal) is what glows. Its gallery casts no shadow: it swings.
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
