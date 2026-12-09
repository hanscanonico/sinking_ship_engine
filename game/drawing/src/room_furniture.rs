//! Which of her boxes are a room's furniture, and what each is, from her ShipLayout alone: the
//! Godot game's rule (ShipSpace.furniture, FurnitureDressing.piece_of) (Unity's
//! `RoomFurniture`). A room's furniture is every box thicker than a wall (WALL_MAX), no named
//! piece of her gear, standing on its floor with its middle inside it, no taller than
//! FURNITURE_HEIGHT — but in a room whose boxes are its own (an engine room, a hold, the shaft
//! tunnel, a chain locker: RoomDressing.kind_of), a hatch's cover (DeckFurniture.is_hatch_cover)
//! and a bath's pool (LinerBath.is_pool). What it is drawn as is read off its height and its
//! footprint, and a table off the room it stands in too. Drawn only: the match reads none of
//! it (D6).

use crate::furniture_kind::FurnitureKind;
use crate::room_kinds;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;

/// A box no thicker than this either way is a wall.
pub const WALL_MAX: f64 = 0.3;

/// A box taller than this on a room's floor is machinery, not furniture.
pub const FURNITURE_HEIGHT: f64 = 1.2;

/// How near a box's foot is to a room's floor to stand on it.
pub(crate) const ON_FLOOR: f64 = 0.05;

/// Heights are read within this: a deck's height in single precision is a hair off its own.
pub const SLIVER: f64 = 0.01;
pub(crate) const BENCH_TOP: f64 = 0.5;
pub(crate) const ARMCHAIR_SIDE: f64 = 0.9;
pub(crate) const SETTEE_DEPTH: f64 = 0.7;
pub(crate) const COUNTER_TOP: f64 = 0.9;
pub(crate) const RANGE_DEPTH: f64 = 1.0;
pub(crate) const APPARATUS_LENGTH: f64 = 2.0;

/// A berth's box: its footprint and its height (RoomDressing.BERTH, CabinDressing.BERTH_RISE).
pub(crate) const BERTH_LENGTH: f64 = 1.9;
pub(crate) const BERTH_WIDTH: f64 = 0.7;
pub(crate) const BERTH_RISE: f64 = 0.44;

/// A table at least this many times as long as it is wide is a mess table's.
pub const LONG: f64 = 2.0;

/// A box in a bath this wide or wider is its pool.
pub(crate) const POOL_WIDTH: f64 = 2.0;

/// How near the deck a box stands on a hatch opening lies, to be its cover.
pub(crate) const HATCH_AT: f64 = 0.1;

/// A seat faces the nearest table within this of its middle; a settee this near its room's
/// side stands back to it.
pub(crate) const SEAT_REACH: f64 = 1.6;
pub(crate) const BACK_REACH: f64 = 0.25;

/// An unnamed room narrower than `room_kinds::CORRIDOR` is a passage; one below her main deck
/// this big a hold.
pub(crate) const HOLD_AREA: f64 = 40.0;

/// One piece of furniture: its box, the room it stands in, what it is, and the way it faces in
/// her plan.
#[derive(Clone, Debug)]
pub struct Piece<'a> {
    pub blocker: &'a ShipBlocker,
    /// Its box's index among her blockers.
    pub index: usize,
    pub room: &'a ShipRoom,
    /// Its room's index among her rooms.
    pub room_index: usize,
    pub kind: FurnitureKind,
    /// The way out of its front, a unit vector of her plan (x, z): a seat's, a desk's; along one
    /// of the box's axes.
    pub facing: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Furnished,
    Own,
    Dining,
    Bath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    Other,
    Smoking,
    Reading,
}

/// RoomDressing.NAMED in its order, each word with what its kind does with the boxes on the
/// floor: furnishes them, keeps them as its own (ENGINE, HOLD, SHAFT, LOCKER), or furnishes them
/// its way (DINING's mess tables, BATH's pool).
const NAMED: &[(&str, Use)] = &[
    ("dining", Use::Dining),
    ("staircase", Use::Furnished),
    ("deck corridor", Use::Furnished),
    ("berths", Use::Furnished),
    ("quarters", Use::Furnished),
    ("cabins", Use::Furnished),
    ("stateroom", Use::Furnished),
    ("printer's room", Use::Furnished),
    ("'s room", Use::Furnished),
    ("s' room", Use::Furnished),
    ("third-class room", Use::Furnished),
    ("hospital", Use::Furnished),
    ("'s mess", Use::Furnished),
    ("s' mess", Use::Furnished),
    ("sitting room", Use::Furnished),
    ("lavatory", Use::Furnished),
    ("pantry", Use::Furnished),
    ("servery", Use::Furnished),
    ("cloak room", Use::Furnished),
    ("darkroom", Use::Furnished),
    ("marconi room", Use::Furnished),
    ("silent room", Use::Furnished),
    ("chart room", Use::Furnished),
    ("navigating room", Use::Furnished),
    ("vestibule", Use::Furnished),
    ("tank room", Use::Furnished),
    ("machinery room", Use::Furnished),
    ("galley", Use::Furnished),
    ("gymnasium", Use::Furnished),
    ("office", Use::Furnished),
    ("shop", Use::Furnished),
    ("surgery", Use::Furnished),
    ("lamp room", Use::Furnished),
    ("linen room", Use::Furnished),
    ("drying room", Use::Furnished),
    ("potato", Use::Furnished),
    ("ash place", Use::Furnished),
    ("instrument room", Use::Furnished),
    ("wardrobe room", Use::Furnished),
    ("bake", Use::Furnished),
    ("bread room", Use::Furnished),
    ("vegetable", Use::Furnished),
    ("larder", Use::Furnished),
    ("knives", Use::Furnished),
    ("cold store", Use::Furnished),
    ("wash place", Use::Furnished),
    ("w.c.", Use::Furnished),
    ("t.r.s.", Use::Furnished),
    ("room marked l", Use::Furnished),
    ("café", Use::Furnished),
    ("restaurant", Use::Furnished),
    ("lounge", Use::Furnished),
    ("smoking", Use::Furnished),
    ("reading", Use::Furnished),
    ("reception", Use::Furnished),
    ("entrance", Use::Furnished),
    ("general room", Use::Furnished),
    ("open space", Use::Furnished),
    ("library", Use::Furnished),
    ("double bottom", Use::Furnished),
    ("side passage", Use::Furnished),
    ("peak tank", Use::Furnished),
    ("passage", Use::Furnished),
    ("ladder", Use::Furnished),
    ("stair", Use::Furnished),
    ("landing", Use::Furnished),
    ("shaft tunnel", Use::Own),
    ("steering gear", Use::Furnished),
    ("chain locker", Use::Own),
    ("car deck", Use::Furnished),
    ("store", Use::Own),
    ("bunker", Use::Own),
    ("coal", Use::Own),
    ("coke", Use::Own),
    ("engine", Use::Own),
    ("stokehold", Use::Own),
    ("dynamo", Use::Own),
    ("hold", Use::Own),
    ("baggage", Use::Own),
    ("mail room", Use::Own),
    ("wheelhouse", Use::Furnished),
    ("corridor", Use::Furnished),
    ("road", Use::Furnished),
    ("bar", Use::Furnished),
    ("saloon", Use::Furnished),
    ("boiler", Use::Furnished),
    ("bath", Use::Bath),
    ("court", Use::Furnished),
];

/// LinerPublic.STYLES in its order, as far as a table's kind reads it.
const STYLES: &[(&str, Style)] = &[
    ("third-class entrance", Style::Other),
    ("third-class smoking", Style::Other),
    ("staircase", Style::Other),
    ("entrance", Style::Other),
    ("smoking", Style::Smoking),
    ("lounge", Style::Other),
    ("reading", Style::Reading),
    ("library", Style::Reading),
];

/// A crew's room sits at mess tables; a working space keeps its stores in stacks.
const CREW: &str = "quarters";
const WORKING: &str = "working";

/// Every piece of furniture of a layout, room by room in her rooms' order.
pub fn of(layout: &ShipLayout) -> Vec<Piece<'_>> {
    let boxes: Vec<usize> = layout
        .blockers
        .iter()
        .enumerate()
        .filter(|(_, b)| b.shape == BlockerShape::Box && !is_wall(b))
        .map(|(index, _)| index)
        .collect();
    let mut found = Vec::new();
    let mut taken = vec![false; layout.blockers.len()];
    for (room_index, room) in layout.rooms.iter().enumerate() {
        let use_ = use_of(layout, room, &boxes);
        if use_ == Use::Own {
            continue;
        }
        let mut pieces = Vec::new();
        for &index in &boxes {
            let blocker = &layout.blockers[index];
            if taken[index]
                || blocker.top - blocker.bottom > FURNITURE_HEIGHT
                || !blocker.name.is_empty()
                || !stands(blocker, room)
                || is_hatch_cover(layout, blocker)
                || (use_ == Use::Bath && blocker.area.size.x.min(blocker.area.size.y) >= POOL_WIDTH)
            {
                continue;
            }
            taken[index] = true;
            pieces.push(Piece {
                blocker,
                index,
                room,
                room_index,
                kind: kind_of(blocker, room, use_ == Use::Dining),
                facing: Vec2::new(0.0, 0.0),
            });
        }
        let facings: Vec<Vec2> = pieces.iter().map(|p| facing_of(p, &pieces)).collect();
        for (piece, facing) in pieces.iter_mut().zip(facings) {
            piece.facing = facing;
        }
        found.extend(pieces);
    }
    found
}

/// Whether a blocker is a wall: a box no thicker than WALL_MAX either way.
pub fn is_wall(blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Box && blocker.area.size.x.min(blocker.area.size.y) <= WALL_MAX
}

/// What a box of a room is, by its height and its footprint, and a table by its room (in a
/// dining saloon when dining).
pub(crate) fn kind_of(blocker: &ShipBlocker, room: &ShipRoom, dining: bool) -> FurnitureKind {
    let height = blocker.top - blocker.bottom;
    let size = blocker.area.size;
    let longer = size.x.max(size.y);
    let shorter = size.x.min(size.y);
    let named = room.name.to_lowercase();
    if (longer - BERTH_LENGTH).abs() < SLIVER
        && (shorter - BERTH_WIDTH).abs() < SLIVER
        && (height - BERTH_RISE).abs() < SLIVER
    {
        return FurnitureKind::Berth;
    }
    if height <= BENCH_TOP + SLIVER {
        if longer <= ARMCHAIR_SIDE {
            return FurnitureKind::Armchair;
        }
        return if shorter >= SETTEE_DEPTH {
            FurnitureKind::Settee
        } else {
            FurnitureKind::Bench
        };
    }
    if height < COUNTER_TOP - SLIVER {
        if (dining || named.contains(CREW)) && longer >= LONG * shorter {
            return FurnitureKind::MessTable;
        }
        return match style_of(&named) {
            Style::Smoking => FurnitureKind::CardTable,
            Style::Reading => FurnitureKind::WritingDesk,
            Style::Other => FurnitureKind::Table,
        };
    }
    if longer <= APPARATUS_LENGTH {
        return if named.contains(WORKING) {
            FurnitureKind::Stores
        } else {
            FurnitureKind::Apparatus
        };
    }
    if shorter >= RANGE_DEPTH {
        FurnitureKind::Range
    } else {
        FurnitureKind::Counter
    }
}

/// Whether a box stands on a room's floor with its middle inside it.
fn stands(blocker: &ShipBlocker, room: &ShipRoom) -> bool {
    (blocker.bottom - room.floor_height).abs() < ON_FLOOR
        && room.area.has_point(blocker.area.get_center())
}

fn use_of(layout: &ShipLayout, room: &ShipRoom, boxes: &[usize]) -> Use {
    let named = room
        .name
        .to_lowercase()
        .replace("officer", "")
        .replace("engineer", "");
    for &(word, use_) in NAMED {
        if named.contains(word) {
            return use_;
        }
    }

    // A room her data names for none of them: an engine room by its machinery, a hold by its
    // size below her main deck.
    for &index in boxes {
        let blocker = &layout.blockers[index];
        if blocker.top - blocker.bottom > FURNITURE_HEIGHT && stands(blocker, room) {
            return Use::Own;
        }
    }
    let size = room.area.size;
    if size.x.min(size.y) < room_kinds::CORRIDOR {
        return Use::Furnished;
    }
    if room.floor_height < 0.0 && size.x * size.y >= HOLD_AREA {
        Use::Own
    } else {
        Use::Furnished
    }
}

/// Whether a room's seats are in leather: a smoking room's (FurnitureDressing._coverings).
pub(crate) fn leathered(room: &ShipRoom) -> bool {
    style_of(&room.name.to_lowercase()) == Style::Smoking
}

fn style_of(named: &str) -> Style {
    STYLES
        .iter()
        .find(|(word, _)| named.contains(word))
        .map_or(Style::Other, |&(_, style)| style)
}

/// Whether a box stands over one of her structure's hatch openings, at its deck: the hatch's cover.
fn is_hatch_cover(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let Some(structure) = &layout.structure else {
        return false;
    };
    let area = blocker.area.grow(SLIVER);
    structure.openings.iter().any(|opening| {
        opening.kind == OpeningKind::Hatch
            && (opening.centre.y - blocker.bottom).abs() <= HATCH_AT
            && area.has_point(Vec2::new(opening.centre.x, opening.centre.z))
    })
}

fn is_table(kind: FurnitureKind) -> bool {
    matches!(
        kind,
        FurnitureKind::Table
            | FurnitureKind::CardTable
            | FurnitureKind::WritingDesk
            | FurnitureKind::MessTable
    )
}

/// The way a piece faces (FurnitureDressing.facing_of, front_of): a settee with its back to its
/// room's side within BACK_REACH, across its length; else a seat toward the nearest table within
/// SEAT_REACH; else away from its room's nearest side. A writing desk faces out of the long side
/// that has more of the room before it; anything else across its length.
fn facing_of(piece: &Piece, pieces: &[Piece]) -> Vec2 {
    let area = piece.blocker.area;
    let sides = piece.room.area;
    let middle = area.get_center();
    let along_x = area.size.x >= area.size.y;
    let across = if along_x {
        Vec2::new(0.0, 1.0)
    } else {
        Vec2::new(1.0, 0.0)
    };
    if piece.kind == FurnitureKind::WritingDesk {
        let half = across.dot(area.size).abs() * 0.5;
        let ahead = side_off(sides, middle + across * half, across);
        let behind = side_off(sides, middle - across * half, -across);
        return if ahead >= behind { across } else { -across };
    }
    if piece.kind != FurnitureKind::Settee && piece.kind != FurnitureKind::Armchair {
        return across;
    }
    let settee = piece.kind == FurnitureKind::Settee;
    let ways: Vec<Vec2> = if settee {
        vec![across, -across]
    } else {
        vec![
            Vec2::new(1.0, 0.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(0.0, -1.0),
        ]
    };
    if settee {
        for &way in &ways {
            let back = middle - way * (way.dot(area.size).abs() * 0.5);
            if side_off(sides, back, -way) <= BACK_REACH {
                return way;
            }
        }
    }
    let mut nearest = f64::INFINITY;
    let mut toward = Vec2::new(0.0, 0.0);
    for other in pieces {
        if !is_table(other.kind) {
            continue;
        }
        let apart = other.blocker.area.get_center() - middle;
        if apart.length() < nearest.min(SEAT_REACH) {
            nearest = apart.length();
            toward = apart;
        }
    }
    if toward.x != 0.0 || toward.y != 0.0 {
        let mut best = ways[0];
        for &way in &ways {
            if way.dot(toward) > best.dot(toward) {
                best = way;
            }
        }
        return best;
    }
    let mut away = ways[0];
    let mut closest = f64::INFINITY;
    for &way in &ways {
        let back = middle - way * (way.dot(area.size).abs() * 0.5);
        let off = side_off(sides, back, -way);
        if off < closest {
            closest = off;
            away = way;
        }
    }
    away
}

/// How far a point stands from a rectangle's edge the way a unit vector points.
fn side_off(sides: Rect2, point: Vec2, outward: Vec2) -> f64 {
    if outward.x > 0.0 {
        return sides.end().x - point.x;
    }
    if outward.x < 0.0 {
        return point.x - sides.position.x;
    }
    if outward.y > 0.0 {
        sides.end().y - point.y
    } else {
        point.y - sides.position.y
    }
}
