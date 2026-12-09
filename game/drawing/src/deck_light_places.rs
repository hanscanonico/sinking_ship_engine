//! Where the lights on her open decks go (Unity's `DeckLightPlaces`; the Godot game's
//! DeckLights), placed by rules on her layout and never by hand: a caged lamp over every door
//! out onto an open deck — a doorway (`door_fittings::doorways`) with one of her cells on its
//! one side and the sky over the deck on the other —, on the wall over the door's head; a red
//! sidelight in its screen board on the port wall of every helm and a green one on its
//! starboard wall, each as far forward as it stands on the wall clear of her glass; and a
//! white stern light on her taffrail. Each light's power is read at a point behind it
//! (BEHIND): the cell it is wired from. Drawn only: the match reads none of it (D6).
//!
//! **Client glue.** None of its own: `deck_lights` reads it.

use crate::door_fittings::{self, Doorway};
use crate::lamp_places;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Door,
    Port,
    Starboard,
    Stern,
}

/// A light: what it is, where it stands on its face (a lamp's mounting face, a screen's middle
/// on its wall, a lantern's foot on the rail), the way out of that face (ship space, unit), the
/// middle of what glows, and the point its power is read at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub kind: Kind,
    pub mount: Vec3,
    pub out: Vec3,
    pub glass: Vec3,
    pub behind: Vec3,
}

/// The power of a light is read this far behind its face, and this high over the floor there.
pub const BEHIND: f64 = 0.3;
pub const BEHIND_UP: f64 = 1.0;

/// A door is lit only where the deck before it lies open to the sky this far out from it.
pub const SKY_OUT: f64 = 1.2;

/// A door lamp's mounting face's middle over the door's head, and how far round it its base
/// and guard reach on the wall.
pub(crate) const OVER_HEAD: f64 = 0.17;
pub const LAMP_RADIUS: f64 = 0.09;

/// A sidelight: its screen board (size and depth), its lantern (size, its middle's height over
/// the screen's), its cap, its glass on the lantern's face. The stern light is the same lantern
/// without its board, on a plinth on the rail.
pub(crate) const SCREEN: Vec2 = Vec2::new(0.4, 0.34);
pub(crate) const SCREEN_DEPTH: f64 = 0.02;
pub const LANTERN: Vec3 = Vec3::new(0.16, 0.2, 0.06);
pub(crate) const LANTERN_LIFT: f64 = -0.02;
pub(crate) const LANTERN_CAP: Vec3 = Vec3::new(0.2, 0.025, 0.075);
pub const LANTERN_GLASS: Vec3 = Vec3::new(0.11, 0.13, 0.01);
pub const LANTERN_DEPTH: f64 = SCREEN_DEPTH + LANTERN.z + LANTERN_GLASS.z;
pub(crate) const STERN_PLINTH: f64 = 0.04;

/// A sidelight's screen's top so far under its wall's head, so far clear of the wall's ends and
/// of her glass, tried so far at a time aft from as far forward as it can.
pub(crate) const SIDELIGHT_UNDER: f64 = 0.1;
pub(crate) const SIDELIGHT_MARGIN: f64 = 0.15;
pub(crate) const SIDELIGHT_STEP: f64 = 0.1;

/// A helm with no wheelhouse aboard: a room on her highest room floor smaller than this, no
/// narrower than a corridor.
pub(crate) const HELM_AREA: f64 = 15.0;

/// A wall is a box no thicker than this and at least so high; one stands along a room's side
/// within WALL_NEAR of it.
pub(crate) const WALL_THICK: f64 = 0.3;
pub(crate) const WALL_LOWEST: f64 = 1.7;
pub(crate) const WALL_NEAR: f64 = 0.35;

const SLIVER: f64 = 0.01;

/// A deck this near a door's sill is the deck it opens onto.
pub(crate) const DECK_NEAR: f64 = 0.05;

/// How far out from a door across a covered deck its open side is looked for, a step at a time.
pub(crate) const COVERED_OUT: f64 = 6.0;
pub(crate) const COVERED_STEP: f64 = 0.25;

/// Every light on a layout's open decks; none for a layout without her cells.
pub fn all(layout: &ShipLayout, railing_height: f64) -> Vec<Light> {
    let mut found = Vec::new();
    let Some(structure) = layout.structure.clone() else {
        return found;
    };

    let cells = CellMap::new(structure);
    for doorway in door_fittings::doorways(layout) {
        door_lamp(layout, &cells, &doorway, &mut found);
    }

    for room in &layout.rooms {
        if is_helm(layout, room) {
            sidelight(layout, &cells, room, -1.0, &mut found);
            sidelight(layout, &cells, room, 1.0, &mut found);
        }
    }

    stern(layout, railing_height, &mut found);
    found
}

/// Whether a room is a helm: named a wheelhouse or a pilothouse, or, with none aboard, a small
/// room on her highest room floor.
pub(crate) fn is_helm(layout: &ShipLayout, room: &ShipRoom) -> bool {
    if room.crawl_space {
        return false;
    }

    if named(room) {
        return true;
    }

    let mut top = f64::NEG_INFINITY;
    for other in &layout.rooms {
        if named(other) {
            return false;
        }

        if !other.crawl_space {
            top = f64::max(top, other.floor_height);
        }
    }

    let size = room.area.size;
    room.floor_height >= top
        && size.x * size.y < HELM_AREA
        && f64::min(size.x, size.y) >= crate::room_kinds::CORRIDOR
}

fn named(room: &ShipRoom) -> bool {
    let name = room.name.to_lowercase();
    name.contains("wheelhouse") || name.contains("pilothouse")
}

/// A lamp over a doorway with one of her cells on its one side and on its other a deck under the
/// open sky, or a covered deck that opens out to the sky or the sea (`covered`), on the wall over
/// its head on the outer face.
fn door_lamp(layout: &ShipLayout, cells: &CellMap, doorway: &Doorway, found: &mut Vec<Light>) {
    let middle = (doorway.from + doorway.to) * 0.5;
    let body = doorway.sill + BEHIND_UP;
    for side in [-1.0, 1.0] {
        let face = if side < 0.0 {
            doorway.low
        } else {
            doorway.high
        };
        let back = if side < 0.0 {
            doorway.high
        } else {
            doorway.low
        };
        let outside = doorway.point(middle, face + (side * BEHIND), body);
        let inside = doorway.point(middle, back - (side * BEHIND), body);
        if cells.cell_at(outside) != CellMap::NONE || cells.cell_at(inside) == CellMap::NONE {
            continue;
        }

        let outward = if doorway.along_x {
            Vec3::new(0.0, 0.0, side)
        } else {
            Vec3::new(side, 0.0, 0.0)
        };
        if !deck_before(
            layout,
            doorway.point(middle, face + (side * BEHIND), doorway.sill),
        ) || (!open_to_the_sky(
            layout,
            doorway.point(middle, face + (side * SKY_OUT), doorway.sill),
            doorway.sill,
        ) && !covered(
            layout,
            cells,
            doorway.point(middle, face + (side * BEHIND), body),
            outward,
            doorway.sill,
        )) {
            return;
        }

        // On the wall over the door, all round its base: OVER_HEAD over its head, or in the
        // middle of a wall too low for that that still bears it.
        let top = wall_over(
            layout,
            doorway.point(middle, face - (side * SLIVER), doorway.head + SLIVER),
        );
        let height = if top >= doorway.head + OVER_HEAD + LAMP_RADIUS {
            doorway.head + OVER_HEAD
        } else {
            (doorway.head + top) * 0.5
        };
        if top - doorway.head < 2.0 * LAMP_RADIUS {
            return;
        }

        let mount = doorway.point(middle, face, height);
        found.push(Light {
            kind: Kind::Door,
            mount,
            out: outward,
            glass: mount + (outward * lamp_places::LAMP_OUT),
            behind: inside,
        });
        return;
    }
}

/// A room's sidelight on its side's wall (-1 port, its least z; 1 starboard): as far forward as
/// it stands on a wall clear of her glass with the sky behind it.
fn sidelight(
    layout: &ShipLayout,
    cells: &CellMap,
    room: &ShipRoom,
    side: f64,
    found: &mut Vec<Light>,
) {
    let edge = if side < 0.0 {
        room.area.position.y
    } else {
        room.area.end().y
    };
    let outward = Vec3::new(0.0, 0.0, side);
    let mut walls: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|blocker| {
            let area = blocker.area;
            blocker.shape == BlockerShape::Box
                && area.size.y <= WALL_THICK
                && area.size.x > area.size.y
                && blocker.top - blocker.bottom >= WALL_LOWEST
                && (blocker.bottom - room.floor_height).abs() < WALL_NEAR
                && (area.get_center().y - edge).abs() <= WALL_NEAR
                && area.position.x < room.area.end().x
                && area.end().x > room.area.position.x
        })
        .collect();

    // Foremost first: C#'s sort is unstable, so ties are kept in her blockers' order here.
    walls.sort_by(|a, b| b.area.end().x.total_cmp(&a.area.end().x));
    let structure = layout.structure.as_ref().expect("her cells");
    for wall in walls {
        let z = if side < 0.0 {
            wall.area.position.y
        } else {
            wall.area.end().y
        };
        let middle = wall.top - SIDELIGHT_UNDER - (SCREEN.y * 0.5);
        let least = f64::max(wall.area.position.x, room.area.position.x)
            + SIDELIGHT_MARGIN
            + (SCREEN.x * 0.5);
        let mut along =
            f64::min(wall.area.end().x, room.area.end().x) - SIDELIGHT_MARGIN - (SCREEN.x * 0.5);
        while along >= least {
            let at = Vec3::new(along, middle, z);
            if cells.cell_at(at + (outward * BEHIND)) != CellMap::NONE
                || !clear_of_glass(structure, at, side)
            {
                along -= SIDELIGHT_STEP;
                continue;
            }

            let glass = at
                + Vec3::new(
                    0.0,
                    LANTERN_LIFT,
                    side * (LANTERN_DEPTH - (LANTERN_GLASS.z * 0.5)),
                );
            let behind = Vec3::new(along, room.floor_height + BEHIND_UP, edge - (side * BEHIND));
            found.push(Light {
                kind: if side < 0.0 {
                    Kind::Port
                } else {
                    Kind::Starboard
                },
                mount: at,
                out: outward,
                glass,
                behind,
            });
            return;
        }
    }
}

/// Whether a screen board at a point of a wall facing a side stands SIDELIGHT_MARGIN clear of
/// every pane of her glass in that wall.
pub fn clear_of_glass(structure: &ShipStructure, at: Vec3, _side: f64) -> bool {
    for opening in &structure.openings {
        if (opening.kind != OpeningKind::Window && opening.kind != OpeningKind::Porthole)
            || opening.facing() != 2
        {
            continue;
        }

        if (opening.centre.z - at.z).abs() > WALL_THICK + SIDELIGHT_MARGIN {
            continue;
        }

        let apart_x = (opening.centre.x - at.x).abs();
        let apart_y = (opening.centre.y - at.y).abs();
        if apart_x < (SCREEN.x + opening.size.x) * 0.5 + SIDELIGHT_MARGIN
            && apart_y < (SCREEN.y + opening.size.y) * 0.5 + SIDELIGHT_MARGIN
        {
            return false;
        }
    }

    true
}

/// The stern light on her taffrail: the railing across her decks' aft end across her middle
/// line, standing on its rail at her middle line, facing aft, wired from her aftmost cell with
/// rooms in it.
fn stern(layout: &ShipLayout, railing_height: f64, found: &mut Vec<Light>) {
    let end = layout
        .platforms
        .iter()
        .map(|platform| platform.area.position.x)
        .fold(f64::INFINITY, f64::min);
    for railing in &layout.railings {
        if (railing.from.x - end).abs() > SLIVER
            || (railing.to.x - end).abs() > SLIVER
            || f64::min(railing.from.y, railing.to.y) > 0.0
            || f64::max(railing.from.y, railing.to.y) <= 0.0
        {
            continue;
        }

        let deck = layout.platforms[railing.platform as usize].height;
        let mount = Vec3::new(end, deck + railing_height, 0.0);
        let outward = Vec3::new(-1.0, 0.0, 0.0);
        let glass = mount
            + Vec3::new(
                -((LANTERN.z + LANTERN_GLASS.z) * 0.5),
                STERN_PLINTH + (LANTERN.y * 0.5),
                0.0,
            );

        // Wired from her aftmost cell with rooms in it: the space right under her taffrail is
        // often a tank or a store with none.
        let mut behind = Vec3::new(end + BEHIND, deck - BEHIND, 0.0);
        let mut aft = f64::INFINITY;
        for cell in &layout.structure.as_ref().expect("her cells").cells {
            if !cell.rooms.is_empty() && cell.low.x < aft {
                aft = cell.low.x;
                behind = (cell.low + cell.high) * 0.5;
            }
        }

        found.push(Light {
            kind: Kind::Stern,
            mount,
            out: outward,
            glass,
            behind,
        });
        return;
    }
}

/// Whether a covered deck before a door opens out, straight on from it within COVERED_OUT, to
/// the open sky or past its edge to the sea, through none of her cells and no wall at a body's
/// height (#282).
pub fn covered(layout: &ShipLayout, cells: &CellMap, from: Vec3, outward: Vec3, deck: f64) -> bool {
    let mut onward = COVERED_STEP;
    while onward <= COVERED_OUT + 1e-9 {
        let at = from + (outward * onward);
        if cells.cell_at(at) != CellMap::NONE {
            return false;
        }

        for blocker in &layout.blockers {
            if blocker.bottom <= at.y
                && blocker.top > at.y
                && blocker.area.has_point(Vec2::new(at.x, at.z))
            {
                return false;
            }
        }

        if open_to_the_sky(layout, at, deck) || !over(layout, at, deck) {
            return true;
        }

        onward += COVERED_STEP;
    }

    false
}

/// Whether any deck of hers stands under a ship point no higher than a deck's height.
fn over(layout: &ShipLayout, point: Vec3, deck: f64) -> bool {
    layout
        .platforms
        .iter()
        .any(|platform| platform.height <= deck + SLIVER && platform.contains(point.x, point.z))
}

/// Whether no deck stands over a ship point higher than a deck's height.
pub fn open_to_the_sky(layout: &ShipLayout, point: Vec3, deck: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|platform| platform.height > deck + SLIVER && platform.contains(point.x, point.z))
}

/// Whether a deck of hers lies at a point's height under it: a door out onto a deck, not a gap
/// in the walls along her side with the sea beyond it.
pub fn deck_before(layout: &ShipLayout, point: Vec3) -> bool {
    layout.platforms.iter().any(|platform| {
        (platform.height - point.y).abs() < DECK_NEAR && platform.contains(point.x, point.z)
    })
}

/// How high the wall over a point of a doorway's head reaches.
fn wall_over(layout: &ShipLayout, point: Vec3) -> f64 {
    let mut top = point.y;
    for blocker in &layout.blockers {
        if blocker.shape == BlockerShape::Box
            && blocker.bottom <= point.y
            && blocker.top > top
            && blocker.area.has_point(Vec2::new(point.x, point.z))
        {
            top = blocker.top;
        }
    }

    top
}
