//! Door lamps, sidelights and stern light on her open decks, each powered from the cell behind.

use crate::door_fittings::{self, Doorway};
use crate::lamp_places;
use crate::titanic_fittings::CAB_WALL;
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub kind: Kind,
    /// A lamp's mounting face, a screen's middle on its wall, a lantern's foot on the rail.
    pub mount: Vec3,
    /// Unit, ship space.
    pub out: Vec3,
    pub glass: Vec3,
    /// Where its power is read.
    pub behind: Vec3,
}

/// Power is read this far behind a light's face, and this high over the floor there.
pub const BEHIND: f64 = 0.3;
pub const BEHIND_UP: f64 = 1.0;

/// A door is lit only where the deck before it lies open to the sky this far out from it.
pub const SKY_OUT: f64 = 1.2;

pub(crate) const OVER_HEAD: f64 = 0.17;
pub const LAMP_RADIUS: f64 = 0.09;

/// The stern light is the sidelight's lantern without its board, on a plinth on the rail.
pub(crate) const SCREEN: Vec2 = Vec2::new(0.4, 0.34);
pub(crate) const SCREEN_DEPTH: f64 = 0.02;
pub const LANTERN: Vec3 = Vec3::new(0.16, 0.2, 0.06);
pub(crate) const LANTERN_LIFT: f64 = -0.02;
pub(crate) const LANTERN_CAP: Vec3 = Vec3::new(0.2, 0.025, 0.075);
pub const LANTERN_GLASS: Vec3 = Vec3::new(0.11, 0.13, 0.01);
pub const LANTERN_DEPTH: f64 = SCREEN_DEPTH + LANTERN.z + LANTERN_GLASS.z;
pub(crate) const STERN_PLINTH: f64 = 0.04;

pub(crate) const SIDELIGHT_UNDER: f64 = 0.1;
/// Clear of the wall's ends and of her glass.
pub(crate) const SIDELIGHT_MARGIN: f64 = 0.15;
pub(crate) const SIDELIGHT_STEP: f64 = 0.1;
/// Its middle on a wing cab, over the deck: under the window's sill.
const CAB_LIGHT_UP: f64 = 0.72;

/// With no wheelhouse aboard, a room under this area (m²) on her highest room floor is a helm.
pub(crate) const HELM_AREA: f64 = 15.0;

/// A wall is a box no thicker than this and at least so high, within WALL_NEAR of a room's side.
pub(crate) const WALL_THICK: f64 = 0.3;
pub(crate) const WALL_LOWEST: f64 = 1.7;
pub(crate) const WALL_NEAR: f64 = 0.35;

const SLIVER: f64 = 0.01;

/// A deck this near a door's sill is the deck it opens onto.
pub(crate) const DECK_NEAR: f64 = 0.05;

/// How far out across a covered deck a door's open side is looked for.
pub(crate) const COVERED_OUT: f64 = 6.0;
pub(crate) const COVERED_STEP: f64 = 0.25;

pub fn all(layout: &ShipLayout, railing_height: f64) -> Vec<Light> {
    let Some(structure) = layout.structure.clone() else {
        return Vec::new();
    };

    let cells = CellMap::new(structure);
    let mut found = over_doors(layout, &cells);

    for room in &layout.rooms {
        if is_helm(layout, room) {
            sidelight(layout, &cells, room, -1.0, &mut found);
            sidelight(layout, &cells, room, 1.0, &mut found);
        }
    }

    stern(layout, railing_height, &mut found);
    found
}

pub fn over_doors(layout: &ShipLayout, cells: &CellMap) -> Vec<Light> {
    let mut found = Vec::new();
    for doorway in door_fittings::doorways(layout) {
        door_lamp(layout, cells, &doorway, &mut found);
    }
    found
}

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
    crate::room_kinds::says(&room.name, crate::room_kinds::Says::Bridge)
}

/// Only for a door from her cells out onto a deck open to the sky, or one that opens out to it.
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

        // Midway up a wall too low for OVER_HEAD that still bears its whole base.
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

/// `side` -1 port (least z), 1 starboard; as far forward as it stands clear of her glass.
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
    if let Some(light) = on_wing_cab(layout, side) {
        found.push(light);
        return;
    }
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

            let behind = Vec3::new(along, room.floor_height + BEHIND_UP, edge - (side * BEHIND));
            found.push(lantern(at, side, behind));
            return;
        }
    }
}

fn lantern(mount: Vec3, side: f64, behind: Vec3) -> Light {
    let out = side * (LANTERN_DEPTH - (LANTERN_GLASS.z * 0.5));
    Light {
        kind: if side < 0.0 {
            Kind::Port
        } else {
            Kind::Starboard
        },
        mount,
        out: Vec3::new(0.0, 0.0, side),
        glass: mount + Vec3::new(0.0, LANTERN_LIFT, out),
        behind,
    }
}

/// Under the window in the outer wall of her bridge's cab on that side, where she has one.
fn on_wing_cab(layout: &ShipLayout, side: f64) -> Option<Light> {
    let wall = layout
        .blockers
        .iter()
        .filter(|b| b.name == CAB_WALL && b.area.size.x > b.area.size.y)
        .find(|b| b.area.get_center().y * side > 0.0)?;
    let middle = wall.area.get_center();
    let face = middle.y + side * wall.area.size.y * 0.5;
    let mount = Vec3::new(middle.x, wall.bottom + CAB_LIGHT_UP, face);
    // The bridge is on the mains, and the cab stands in no cell: its power is the wheelhouse's.
    let helm = layout.rooms.iter().find(|room| is_helm(layout, room))?;
    let inside = helm.area.get_center();
    let behind = Vec3::new(inside.x, helm.floor_height + BEHIND_UP, inside.y);
    Some(lantern(mount, side, behind))
}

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

/// On the railing across her decks' aft end, at her middle line, facing aft.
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

        // From her aftmost cell with rooms: right under her taffrail is often a tank or store.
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

fn over(layout: &ShipLayout, point: Vec3, deck: f64) -> bool {
    layout
        .platforms
        .iter()
        .any(|platform| platform.height <= deck + SLIVER && platform.contains(point.x, point.z))
}

pub fn open_to_the_sky(layout: &ShipLayout, point: Vec3, deck: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|platform| platform.height > deck + SLIVER && platform.contains(point.x, point.z))
}

/// A door out onto a deck, not a gap in the walls along her side with the sea beyond it.
pub fn deck_before(layout: &ShipLayout, point: Vec3) -> bool {
    layout.platforms.iter().any(|platform| {
        (platform.height - point.y).abs() < DECK_NEAR && platform.contains(point.x, point.z)
    })
}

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
