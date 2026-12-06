//! A lamp's fitting where LampPlaces hangs it: the opal globe in its brass gallery under a
//! deckhead, or the caged well-glass fitting — standing out of a wall, or turned down from a
//! deckhead (Unity's `LampFittings`). Its base, its glass and its guard are set down for good
//! (Fittings); what glows of it — the globe, or the bulb — is a thing of its own under the
//! lamp, so ShipLamps can light each as its room is lit. A globe hangs whole, gallery and
//! glass, from a node of its own at its mounting face, so ShipLamps can swing it (`swinging`).
//!
//! **Client glue.** Unity cloned the glowing meshes (`Fittings.Loose`) under the lamp's
//! node, off the shadows, their excluder copies on where inside; here `hang` and `swinging`
//! give what the client hangs so (`Glow`). `LampPlaces.Hung` is C3's: what is read of it is
//! `Hung` here.

use crate::fittings::{facing, Coats, Fittings};
use crate::paint::Finish;
use glam::{Mat4, Vec3};

pub const GLOBE: &str = "deckhead_light";
pub const CAGED: &str = "bulkhead_light";

/// What is read of a lamp LampPlaces hangs (C3's `LampPlaces.Hung`), in her ship space.
///
/// TODO(C3): a stand-in. Unity's `LampPlaces.Hung` holds `Light`, `Mount` and `Out` as sim
/// `Vec3`s (doubles), `Globe`, `Fitted`, and also `Bulbs` and `Reach` (a lamp carrying more
/// than one bulb, `Carrying`), which LampFittings never reads. Once C3's `lamp_places::Hung`
/// lands, take it here (converting its points with `axes::point`) and drop this struct.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hung {
    /// Whether it is a globe under a deckhead, else a caged fitting.
    pub globe: bool,
    /// Whether it has a fitting at all.
    pub fitted: bool,
    /// Its mounting face's middle, and the way out of that face.
    pub mount: Vec3,
    pub out: Vec3,
    /// Where its light is.
    pub light: Vec3,
}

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

    // The caged fitting stands out of its face — a part's mesh has the wall it stands on
    // behind it —, its cable's way in uppermost on a wall and toward her bow on a deckhead.
    let up = if hung.out.y.abs() > 0.9 {
        crate::axes::BOW
    } else {
        Vec3::Y
    };
    let place = facing(hung.mount, hung.out, up);
    let inside = fittings.inside(hung.light);
    fittings.add_coated(part, place, inside, Coats::but(glows));
    Some(Glow {
        part,
        only: Some(glows),
        place,
        inside,
        swings: false,
    })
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
        place: Mat4::from_translation(hung.mount),
        inside: fittings.inside(hung.light),
        swings: true,
    })
}
