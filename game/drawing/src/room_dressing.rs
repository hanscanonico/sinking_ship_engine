//! The walls of the rooms no other family dresses, on a ship whose looks say so (`room_dressing`):
//! a mess's or a bar's notices and pictures, a bathroom's or a lavatory's mirror, a store's shelves
//! over a head, a crew's or an officer's cabin's picture and coat. Flat or high, so drawn only.

use crate::cabin_fittings::{COAT, PICTURE};
use crate::fittings::{Fittings, Kit};
use crate::public_fittings::{MIRROR, NOTICES};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use crate::room_walls::Wall;
use crate::survey::Survey;
use crate::wall_dresser::{Pane, WallDresser, WallPart};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_room::ShipRoom;
use std::sync::Arc;

pub use crate::wall_dresser::Placed;

pub const WALL_SHELF: &str = "wall_shelf";

/// A shelf on its brackets as made (tools/models/furnishings.py): its reach either side of its
/// pivot, how high its tins stand over it.
pub const SHELF_HALF: f64 = 0.5;
pub const SHELF_TOP: f64 = 0.4;

/// The parts a kit must hold for these rooms to be dressed; their shelves only where it holds them.
const PARTS: [&str; 4] = [MIRROR, PICTURE, COAT, NOTICES];

/// A washroom's mirror: the public rooms' drawn at this scale, its middle at MIRROR_MIDDLE.
pub(crate) const MIRROR_SCALE: f32 = 0.5;
pub(crate) const MIRROR_MIDDLE: f64 = 1.6;

/// A shelf's brackets' foot over the floor: its board over a head's height.
pub(crate) const SHELF_FOOT: f64 = 1.6;

/// How far apart along a wall the spots tried for a piece stand, how far a piece keeps from a
/// wall's ends and from another piece on it.
pub(crate) const PITCH: f64 = 0.4;
pub(crate) const END_CLEAR: f64 = 0.2;
pub(crate) const APART: f64 = 0.3;

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

/// Whether a layout's rooms are dressed here: her looks say so.
pub fn dresses(survey: &Survey) -> bool {
    crate::ship_looks::of(&survey.layout().resource_name).room_dressing
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) || !dresses(fittings.survey()) {
        return;
    }
    let layout = fittings.shared();
    let placed = {
        let indoors = fittings.indoors();
        let sorting = indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool);
        placements(
            fittings.survey(),
            sorting,
            Some(fittings.leaves()),
            Some(fittings.leaves_at()),
        )
    };
    for placed in placed {
        let room = &layout.rooms[placed.room];
        let middle = room.area.get_center();
        let inside = fittings.inside(crate::axes::point_of(
            middle.x,
            room.floor_height + 1.0,
            middle.y,
        ));
        if fittings.kit().has(placed.part) {
            fittings.add(placed.part, placed.place, inside);
        }
    }
}

/// Every part these rooms are dressed in, each with its place, whatever her looks say; a door's
/// leaves lie open over the rectangles given, at their sills.
pub fn placements(
    survey: &Survey,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
    leaves: Option<&[Rect2]>,
    leaves_at: Option<&[f64]>,
) -> Vec<Placed> {
    let mut rooms = PlainRooms {
        work: WallDresser::new(survey, indoors, leaves, leaves_at),
        taken: Vec::new(),
    };
    rooms.dress();
    rooms.work.placed
}

/// What a room is dressed as here, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dressed {
    /// A mess, a bar, a sitting room: a notice board, two pictures and a coat.
    Mess,
    /// A bathroom or a lavatory: a mirror and a coat.
    Washroom,
    /// A store, a pantry, a shop: two shelves over a head.
    Store,
    /// A crew's or an officer's cabin: a picture and a coat.
    Cabin,
}

/// What a room of a kind is dressed as here: none where another family dresses it.
pub fn dressed(kind: RoomKind, room: &ShipRoom) -> Option<Dressed> {
    let name = room.name.as_str();
    let says = |what| room_kinds::says(name, what);
    match kind {
        RoomKind::Saloon => Some(Dressed::Mess),
        RoomKind::Bath if !says(Says::TurkishBath) && !says(Says::SwimmingBath) => {
            Some(Dressed::Washroom)
        }
        RoomKind::Service => {
            if says(Says::Galley)
                || says(Says::Gymnasium)
                || crate::service_fittings::is_office(room)
            {
                None
            } else if says(Says::Washing) {
                Some(Dressed::Washroom)
            } else {
                Some(Dressed::Store)
            }
        }
        RoomKind::Cabin if !says(Says::Stateroom) => Some(Dressed::Cabin),
        _ => None,
    }
}

fn picture() -> WallPart {
    WallPart {
        part: PICTURE,
        height: crate::cabin_fittings::PICTURE_HEIGHT,
        half: crate::cabin_fittings::PICTURE_HALF,
        low: 1.3,
        high: 1.7,
        scale: GVec3::ONE,
    }
}

fn coat() -> WallPart {
    WallPart {
        part: COAT,
        height: 0.0,
        half: crate::cabin_fittings::COAT_HALF,
        low: 0.9,
        high: 1.8,
        scale: GVec3::ONE,
    }
}

fn notices() -> WallPart {
    WallPart {
        part: NOTICES,
        height: crate::public_fittings::NOTICES_HEIGHT,
        half: crate::public_fittings::NOTICES_HALF,
        low: 1.15,
        high: 1.75,
        scale: GVec3::ONE,
    }
}

fn mirror() -> WallPart {
    let scale = MIRROR_SCALE as f64;
    let below = crate::public_fittings::MIRROR_HEIGHT - crate::public_fittings::MIRROR_LOW;
    let above = crate::public_fittings::MIRROR_TOP - crate::public_fittings::MIRROR_HEIGHT;
    WallPart {
        part: MIRROR,
        height: MIRROR_MIDDLE,
        half: crate::public_fittings::MIRROR_HALF * scale,
        low: MIRROR_MIDDLE - below * scale,
        high: MIRROR_MIDDLE + above * scale,
        scale: GVec3::splat(MIRROR_SCALE),
    }
}

fn shelf() -> WallPart {
    WallPart {
        part: WALL_SHELF,
        height: SHELF_FOOT,
        half: SHELF_HALF,
        low: SHELF_FOOT,
        high: SHELF_FOOT + SHELF_TOP,
        scale: GVec3::ONE,
    }
}

/// A stretch of a room's wall a piece of this family's takes: its room, its side, from and to
/// along it.
#[derive(Clone, Copy)]
struct Taken {
    room: usize,
    side: usize,
    from: f64,
    to: f64,
}

/// The work of dressing one layout's plain rooms, and the stretches of their walls already taken.
struct PlainRooms<'s> {
    work: WallDresser<'s>,
    taken: Vec<Taken>,
}

impl<'s> std::ops::Deref for PlainRooms<'s> {
    type Target = WallDresser<'s>;
    fn deref(&self) -> &WallDresser<'s> {
        &self.work
    }
}

impl std::ops::DerefMut for PlainRooms<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.work
    }
}

impl PlainRooms<'_> {
    fn dress(&mut self) {
        let kinds = self.survey.kinds();
        let layout = Arc::clone(&self.layout);
        let rooms: Vec<(usize, Dressed)> = kinds
            .iter()
            .enumerate()
            .filter_map(|(index, &kind)| dressed(kind, &layout.rooms[index]).map(|d| (index, d)))
            .collect();
        if rooms.is_empty() {
            return;
        }
        self.find_glass();
        for (room, dressed) in rooms {
            let glass = self.glass_of(room);
            match dressed {
                Dressed::Mess => {
                    self.hang(room, notices(), 1, &glass);
                    self.hang(room, picture(), 2, &glass);
                    self.hang(room, coat(), 1, &glass);
                }
                Dressed::Washroom => {
                    self.hang(room, mirror(), 1, &glass);
                    self.hang(room, coat(), 1, &glass);
                }
                Dressed::Store => {
                    self.hang(room, shelf(), 2, &glass);
                }
                Dressed::Cabin => {
                    self.hang(room, picture(), 1, &glass);
                    self.hang(room, coat(), 1, &glass);
                }
            }
        }
    }

    /// So many of a part on a room's walls, longest first, one of it to a wall: at the first spot
    /// out from a wall's middle with nothing before it, its deckhead clear and no piece beside it.
    fn hang(&mut self, room: usize, part: WallPart, count: usize, glass: &[Pane]) {
        let mut walls: Vec<Wall> = self.walls.of(room);
        walls.sort_by(|a, b| b.length().total_cmp(&a.length()));
        let mut hung = 0;
        for wall in walls {
            if hung == count {
                return;
            }
            for along in spots(&wall, part.half) {
                let (a, b) = (along - part.half, along + part.half);
                let beside = self.taken.iter().any(|t| {
                    t.room == room && t.side == wall.side && a < t.to + APART && b > t.from - APART
                });
                if beside || self.head_over(&wall, along) < part.high + 0.05 {
                    continue;
                }
                if self.wall_part(part, &wall, along, glass) {
                    self.taken.push(Taken {
                        room,
                        side: wall.side,
                        from: a,
                        to: b,
                    });
                    hung += 1;
                    break;
                }
            }
        }
    }
}

/// The spots along a wall a piece reaching so far either side of its pivot is tried at: its
/// middle, then PITCH out either way in turn, END_CLEAR from its ends.
fn spots(wall: &Wall, half: f64) -> Vec<f64> {
    let from = wall.from + END_CLEAR + half;
    let to = wall.to - END_CLEAR - half;
    if to < from {
        return Vec::new();
    }
    let middle = (from + to) * 0.5;
    let mut found = vec![middle];
    let mut step = 1.0;
    while middle - step * PITCH >= from || middle + step * PITCH <= to {
        for at in [middle - step * PITCH, middle + step * PITCH] {
            if (from..=to).contains(&at) {
                found.push(at);
            }
        }
        step += 1.0;
    }
    found
}
