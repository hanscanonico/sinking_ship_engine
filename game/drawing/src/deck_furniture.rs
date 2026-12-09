//! What each low box on her open decks is, by the Godot game's rule (DeckFurniture.piece_of)
//! (Unity's `DeckFurniture`): a box her data names a hatch, or one over a hatch opening of her
//! structure in the deck it stands on, is the hatch's coaming under its tarpaulin; then, by its
//! shape, a box no wider either way than POST_SIDE is a post — a towing hook's —, one no taller
//! than LOCKER_TOP and no deeper than LOCKER_DEPTH a bench, or past BENCH_LONGEST a seat locker,
//! and any other a skylight. A box is on an open deck when its middle is in none of her cells
//! (ShipDrawing.Indoors, C1's: given here), no deck rests on it (a casing, which her body
//! draws), it is no wall (a side WALL_MAX thin or thinner), no taller than
//! ShipDrawing.GearHeight, no room's furniture (RoomFurniture), no boat (BoatFittings), and no
//! piece of her gear (GearFittings).

use crate::axes;
use glam::Vec3 as GVec3;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Hatch,
    Skylight,
    Locker,
    Bench,
    Post,
}

/// The name of a box that is a hatch's coaming though no opening of her structure lies under it.
pub(crate) const HATCH_NAME: &str = "hatch";
pub const WALL_MAX: f64 = 0.3;
pub const POST_SIDE: f64 = 0.7;
pub(crate) const LOCKER_TOP: f64 = 0.5;
pub(crate) const LOCKER_DEPTH: f64 = 0.7;
pub(crate) const BENCH_LONGEST: f64 = 2.0;
pub const SLIVER: f64 = 0.01;

/// How near the deck a box stands on a hatch opening lies, to be its hatch.
pub(crate) const HATCH_AT: f64 = 0.1;

/// How far behind a bench's or a locker's long side a box has to stand to be its back.
pub(crate) const BACK_REACH: f64 = 0.05;

/// A box on an open deck, what it is, and which way its front faces (a unit vector of her plan).
#[derive(Clone, Debug)]
pub struct Found<'a> {
    pub blocker: &'a ShipBlocker,
    /// Its index among her blockers.
    pub index: usize,
    pub piece: Piece,
    pub facing: Vec2,
}

/// Every box on her open decks and what it is, sorted indoors or out by the sorting given.
pub fn of<'a>(layout: &'a ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Found<'a>> {
    let mut found = Vec::new();
    let mut furnished: Option<Vec<bool>> = None;
    for (index, blocker) in layout.blockers.iter().enumerate() {
        if blocker.shape != BlockerShape::Box {
            continue;
        }
        if blocker.name == HATCH_NAME {
            found.push(Found {
                blocker,
                index,
                piece: Piece::Hatch,
                facing: Vec2::new(1.0, 0.0),
            });
            continue;
        }
        let area = blocker.area;
        let height = blocker.top - blocker.bottom;
        if !blocker.name.is_empty()
            || area.size.x.min(area.size.y) <= WALL_MAX
            || height > crate::ship_drawing::GEAR_HEIGHT as f64
            || height <= 0.0
        {
            continue;
        }
        let furnished =
            furnished.get_or_insert_with(|| crate::furniture_fittings::furnished(layout));
        let middle = area.get_center();
        if let Some(indoors) = indoors {
            if indoors(axes::point_of(
                middle.x,
                (blocker.bottom + blocker.top) * 0.5,
                middle.y,
            )) {
                continue;
            }
        }
        if furnished[index]
            || deck_on(layout, blocker)
            || crate::boat_fittings::is_boat(layout, blocker)
        {
            continue;
        }
        let piece = piece_of(layout, blocker);
        let facing = if piece == Piece::Bench || piece == Piece::Locker {
            -back_of(layout, blocker)
        } else {
            Vec2::new(1.0, 0.0)
        };
        found.push(Found {
            blocker,
            index,
            piece,
            facing,
        });
    }
    found
}

/// What a box on an open deck is: a hatch over one of her hatch openings, else by its shape.
pub fn piece_of(layout: &ShipLayout, blocker: &ShipBlocker) -> Piece {
    match &layout.structure {
        Some(structure) if blocker.name != HATCH_NAME && !over_a_hatch(structure, blocker) => {}
        _ => return Piece::Hatch,
    }
    let size = blocker.area.size;
    if size.x.max(size.y) <= POST_SIDE {
        return Piece::Post;
    }
    if blocker.top - blocker.bottom <= LOCKER_TOP + SLIVER && size.x.min(size.y) <= LOCKER_DEPTH {
        return if size.x.max(size.y) <= BENCH_LONGEST {
            Piece::Bench
        } else {
            Piece::Locker
        };
    }
    Piece::Skylight
}

/// Whether a deck rests on a box's top, over more of it than a sliver: its top level with the
/// box's (the Godot game's ShipSpace.deck_on), or its underside — her deck's thickness under
/// its height —, as the Titanic's raised roofs over her lounge and her smoking room stand on
/// their casings.
pub fn deck_on(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    layout.platforms.iter().any(|platform| {
        let rests = (platform.height - blocker.top).abs() < 1e-4
            || (platform.height - layout.deck_thickness - blocker.top).abs() < 1e-4;
        rests && platform.area.grow(-SLIVER).intersects(blocker.area, false)
    })
}

/// Whether one of her hatch openings lies under a box, in the deck it stands on.
pub(crate) fn over_a_hatch(structure: &ShipStructure, blocker: &ShipBlocker) -> bool {
    let area = blocker.area.grow(SLIVER);
    structure.openings.iter().any(|opening| {
        opening.kind == OpeningKind::Hatch
            && (opening.centre.y - blocker.bottom).abs() <= HATCH_AT
            && area.has_point(Vec2::new(opening.centre.x, opening.centre.z))
    })
}

/// The way a bench's or a locker's back lies, a unit vector of her plan: toward a box standing
/// as tall as it just behind one of its long sides; else, standing clear, toward her centre
/// line where it lies along her, or aft where it lies across her.
pub(crate) fn back_of(layout: &ShipLayout, blocker: &ShipBlocker) -> Vec2 {
    let area = blocker.area;
    let along_x = area.size.x >= area.size.y;
    let across = if along_x {
        Vec2::new(0.0, 1.0)
    } else {
        Vec2::new(1.0, 0.0)
    };
    let middle = area.get_center();
    let depth = if along_x { area.size.y } else { area.size.x };
    for side in [-1.0, 1.0] {
        let behind = middle + across * (side * (depth * 0.5 + BACK_REACH));
        for other in &layout.blockers {
            if std::ptr::eq(other, blocker) || other.shape != BlockerShape::Box {
                continue;
            }
            if other.bottom <= blocker.bottom + SLIVER
                && other.top >= blocker.top
                && other.area.has_point(behind)
            {
                return across * side;
            }
        }
    }
    if !along_x {
        return Vec2::new(-1.0, 0.0);
    }
    Vec2::new(0.0, if middle.y > 0.0 { -1.0 } else { 1.0 })
}
