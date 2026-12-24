//! Which of her boxes are a room's furniture, and what each is, from her layout alone.

use crate::furniture_kind::FurnitureKind;
use crate::public_fittings::{self, Style};
use crate::room_kind::RoomKind;
use crate::room_kinds::{self, Says};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;

/// A box no thicker either way is a wall.
pub const WALL_MAX: f64 = 0.3;

/// A box taller on a room's floor is machinery, not furniture.
pub const FURNITURE_HEIGHT: f64 = 1.2;

pub(crate) const ON_FLOOR: f64 = 0.05;

/// A deck's height in single precision is a hair off its own.
pub const SLIVER: f64 = 0.01;
pub(crate) const BENCH_TOP: f64 = 0.5;
pub(crate) const ARMCHAIR_SIDE: f64 = 0.9;
pub(crate) const SETTEE_DEPTH: f64 = 0.7;
pub(crate) const COUNTER_TOP: f64 = 0.9;
pub(crate) const RANGE_DEPTH: f64 = 1.0;
pub(crate) const APPARATUS_LENGTH: f64 = 2.0;

/// RoomDressing.BERTH, CabinDressing.BERTH_RISE.
pub(crate) const BERTH_LENGTH: f64 = 1.9;
pub(crate) const BERTH_WIDTH: f64 = 0.7;
pub(crate) const BERTH_RISE: f64 = 0.44;

/// A berth cut short for a cabin too small for a whole one, down to this.
pub(crate) const SHORT_BERTH: f64 = 1.5;

/// A table at least this many times as long as wide is a mess table.
pub const LONG: f64 = 2.0;

/// A box in a bath this wide or wider is its pool.
pub(crate) const POOL_WIDTH: f64 = 2.0;

/// How near the deck a box on a hatch opening lies, to be its cover.
pub(crate) const HATCH_AT: f64 = 0.1;

/// A seat faces a table within SEAT_REACH; a settee within BACK_REACH of a side backs onto it.
pub(crate) const SEAT_REACH: f64 = 1.6;
pub(crate) const BACK_REACH: f64 = 0.25;

/// Sides this near alike are as near a piece's back as each other.
pub(crate) const WALL_TIE: f64 = 0.05;

/// An unnamed room below her main deck this big is a hold.
pub(crate) const HOLD_AREA: f64 = 40.0;

#[derive(Clone, Debug)]
pub struct Piece<'a> {
    pub blocker: &'a ShipBlocker,
    pub index: usize,
    /// The prop a match has it as (`ShipBlocker::prop`).
    pub loose: Option<usize>,
    pub room: &'a ShipRoom,
    pub room_index: usize,
    pub kind: FurnitureKind,
    /// Out of its front, a unit vector of her plan (x, z) along one of the box's axes.
    pub facing: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Furnished,
    Own,
    Dining,
    Bath,
}

/// RoomDressing.NAMED.
fn use_for(kind: RoomKind) -> Use {
    match kind {
        RoomKind::Engine
        | RoomKind::Hold
        | RoomKind::Shaft
        | RoomKind::Locker
        | RoomKind::Steering => Use::Own,
        RoomKind::Dining => Use::Dining,
        RoomKind::Bath => Use::Bath,
        _ => Use::Furnished,
    }
}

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
        let mut pieces = Vec::new();
        for &index in &boxes {
            let blocker = &layout.blockers[index];
            let named = FurnitureKind::named(&blocker.name);
            let plain = use_ != Use::Own && blocker.name.is_empty() && !is_machine(blocker);
            if taken[index]
                || (named.is_none() && !plain)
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
                loose: usize::try_from(blocker.prop).ok(),
                room,
                room_index,
                kind: named.unwrap_or_else(|| kind_of(blocker, room, use_ == Use::Dining)),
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

pub fn is_wall(blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Box && blocker.area.size.x.min(blocker.area.size.y) <= WALL_MAX
}

/// Too tall for a room's furniture, unless her data names it for a piece of it.
pub(crate) fn is_machine(blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Box
        && !is_wall(blocker)
        && blocker.top - blocker.bottom > FURNITURE_HEIGHT
        && FurnitureKind::named(&blocker.name).is_none()
}

/// By its height and footprint, and a table by its room.
pub(crate) fn kind_of(blocker: &ShipBlocker, room: &ShipRoom, dining: bool) -> FurnitureKind {
    let height = blocker.top - blocker.bottom;
    let size = blocker.area.size;
    let longer = size.x.max(size.y);
    let shorter = size.x.min(size.y);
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
        if (dining || room_kinds::says(&room.name, Says::Crew)) && longer >= LONG * shorter {
            return FurnitureKind::MessTable;
        }
        return match public_fittings::style_named(&room.name) {
            Style::Smoking => FurnitureKind::CardTable,
            Style::Reading => FurnitureKind::WritingDesk,
            _ => FurnitureKind::Table,
        };
    }
    if longer <= APPARATUS_LENGTH {
        return if room_kinds::says(&room.name, Says::Working) {
            FurnitureKind::Stores
        } else if room_kinds::says(&room.name, Says::Gymnasium) {
            FurnitureKind::Apparatus
        } else {
            FurnitureKind::Counter
        };
    }
    if shorter >= RANGE_DEPTH {
        FurnitureKind::Range
    } else {
        FurnitureKind::Counter
    }
}

fn stands(blocker: &ShipBlocker, room: &ShipRoom) -> bool {
    (blocker.bottom - room.floor_height).abs() < ON_FLOOR
        && room.area.has_point(blocker.area.get_center())
}

fn use_of(layout: &ShipLayout, room: &ShipRoom, boxes: &[usize]) -> Use {
    if let Some(kind) = room_kinds::named(&room.name) {
        return use_for(kind);
    }

    // Unnamed: an engine room by its machinery, a hold by its size below her main deck.
    for &index in boxes {
        let blocker = &layout.blockers[index];
        if is_machine(blocker) && stands(blocker, room) {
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

/// FurnitureDressing._coverings.
pub(crate) fn leathered(room: &ShipRoom) -> bool {
    public_fittings::style_named(&room.name) == Style::Smoking
}

/// A café's armchairs are of cane (ADR 0265), and a parlour suite's promenade's (ADR 0412).
pub(crate) fn wickered(room: &ShipRoom) -> bool {
    public_fittings::style_named(&room.name) == Style::Cafe
        || room_kinds::says(&room.name, Says::Promenade)
}

pub(crate) fn is_hatch_cover(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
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

/// A seat toward its table or basin, else away from the nearest side; a desk out of its roomier.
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
    if piece.kind == FurnitureKind::Bunk {
        return out_of_a_bunk(piece, across, pieces);
    }
    if piece.kind.against_a_wall() {
        return out_of_its_wall(piece);
    }
    if piece.kind == FurnitureKind::BarCounter {
        return away_from_its_bottles(middle, across, pieces);
    }
    if piece.kind == FurnitureKind::GrandPiano {
        return toward_its_stool(middle, Vec2::new(across.y, across.x), pieces);
    }
    let seat = [
        FurnitureKind::Settee,
        FurnitureKind::Armchair,
        FurnitureKind::Chair,
        FurnitureKind::BarberChair,
    ];
    if !seat.contains(&piece.kind) {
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
    let barbers = piece.kind == FurnitureKind::BarberChair;
    for other in pieces {
        let faced = if barbers {
            other.kind == FurnitureKind::WashBasin
        } else {
            is_table(other.kind) || (piece.kind == FurnitureKind::Chair && other.kind.played())
        };
        if !faced {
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

/// Over a long side: the one another bunk is not at the back of, else the farther from the wall.
fn out_of_a_bunk(piece: &Piece, across: Vec2, pieces: &[Piece]) -> Vec2 {
    let area = piece.blocker.area;
    let backed = |way: Vec2| {
        let beside = Rect2::new(area.position - way * BACK_REACH, area.size);
        pieces.iter().any(|other| {
            other.kind == FurnitureKind::Bunk
                && other.index != piece.index
                && other.blocker.area.intersects(beside, false)
        })
    };
    let behind = |way: Vec2| {
        let back = area.get_center() - way * (way.dot(area.size).abs() * 0.5);
        side_off(piece.room.area, back, -way)
    };
    if backed(across) {
        across
    } else if backed(-across) || behind(-across) < behind(across) {
        -across
    } else {
        across
    }
}

/// A bar's customers stand on the side of it its nearest rack is not.
fn away_from_its_bottles(middle: Vec2, across: Vec2, pieces: &[Piece]) -> Vec2 {
    let racks = pieces.iter().filter(|p| p.kind == FurnitureKind::StoreRack);
    let nearest = racks
        .map(|rack| rack.blocker.area.get_center() - middle)
        .min_by(|a, b| a.length().total_cmp(&b.length()));
    match nearest {
        Some(rack) if across.dot(rack) > 0.0 => -across,
        _ => across,
    }
}

/// A grand piano's keys are at the end its nearest chair is off, one or other way `along` it.
fn toward_its_stool(middle: Vec2, along: Vec2, pieces: &[Piece]) -> Vec2 {
    let chairs = pieces.iter().filter(|p| p.kind == FurnitureKind::Chair);
    let nearest = chairs
        .map(|chair| chair.blocker.area.get_center() - middle)
        .min_by(|a, b| a.length().total_cmp(&b.length()));
    match nearest {
        Some(chair) if along.dot(chair) < 0.0 => -along,
        _ => along,
    }
}

/// Out of the side nearest its back; of sides tied within WALL_TIE, the likest its model's shape.
fn out_of_its_wall(piece: &Piece) -> Vec2 {
    let area = piece.blocker.area;
    let middle = area.get_center();
    let made = crate::furniture_fittings::made(piece.kind);
    let shape = (made.x / made.y) as f64;
    let ways = [
        Vec2::new(1.0, 0.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(0.0, -1.0),
    ];
    let off = |way: Vec2| {
        let back = middle - way * (way.dot(area.size).abs() * 0.5);
        side_off(piece.room.area, back, -way)
    };
    let nearest = ways
        .iter()
        .map(|&way| off(way))
        .fold(f64::INFINITY, f64::min);
    let mut best = ways[0];
    let mut misfit = f64::INFINITY;
    for way in ways {
        let deep = way.dot(area.size).abs();
        let long = area.size.x + area.size.y - deep;
        let unlike = (long / deep / shape).ln().abs();
        if off(way) <= nearest + WALL_TIE && unlike < misfit {
            misfit = unlike;
            best = way;
        }
    }
    best
}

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
