//! The walls of the rooms no other family dresses (`room_dressing`); flat or high, so drawn only.

use crate::cabin_fittings::{COAT, PICTURE};
use crate::fittings::{Fittings, Kit};
use crate::furniture_kind::FurnitureKind;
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
pub const SWITCHBOARD: &str = "switchboard";
pub const BRINE_COIL: &str = "brine_coil";

/// As made in tools/models/furnishings.py.
pub const SHELF_HALF: f64 = 0.5;
pub const SHELF_TOP: f64 = 0.4;
pub const SWITCHBOARD_HALF: f64 = 0.5;
pub const SWITCHBOARD_TOP: f64 = 2.0;
pub const BRINE_WIDE: f64 = 1.0;
pub const BRINE_HIGH: f64 = 0.5;
/// The band's top under the deckhead, and the least height of its foot over the floor.
pub const BRINE_UNDER: f64 = 0.05;
pub const BRINE_LEAST_FOOT: f64 = 1.7;
const BRINE_STEP: f64 = 0.1;
const BRINE_LEAST: f64 = 0.5;

/// Shelves are not among them: hung only where the kit holds them.
const PARTS: [&str; 4] = [MIRROR, PICTURE, COAT, NOTICES];

/// The public rooms' mirror, scaled down for a washroom.
pub(crate) const MIRROR_SCALE: f32 = 0.5;
pub(crate) const MIRROR_MIDDLE: f64 = 1.6;
pub(crate) const BARBERS_MIRROR: f32 = 0.6;
/// A basin's or a bench's middle is this far off its wall at most.
const PIECE_OFF: f64 = 0.4;

pub const TOWEL_RAIL: &str = "towel_rail";
pub const TOOL_BOARD: &str = "tool_board";

/// As made in tools/models/workrooms.py, their pivots at the foot.
pub const TOWEL_HALF: f64 = 0.31;
pub const TOWEL_TOP: f64 = 0.62;
pub const TOOLS_HALF: f64 = 0.5;
pub const TOOLS_TOP: f64 = 0.7;
const TOWEL_FOOT: f64 = 0.7;
const TOOLS_FOOT: f64 = 1.15;

/// Its board over a head's height.
pub(crate) const SHELF_FOOT: f64 = 1.6;

pub(crate) const PITCH: f64 = 0.4;
pub(crate) const END_CLEAR: f64 = 0.2;
pub(crate) const APART: f64 = 0.3;

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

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

/// Whatever her looks say; a door's leaves lie open over the rectangles given, at their sills.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dressed {
    /// Where her people eat: their notices and their coats.
    Mess,
    /// A sitting room: pictures and a glass, no notice and no seaman's coat (ADR 0412).
    Sitting,
    Bar,
    /// A bathroom or a lavatory.
    Washroom,
    /// Where jars stand on a shelf: a pantry, a surgery, a store.
    Store,
    /// A crew's or an officer's cabin.
    Cabin,
    /// A barber's shop: a mirror over each basin.
    Barber,
    /// Tools on a board over each bench.
    Workshop,
    /// Her main switchboard's platform: its panels side by side down its longest clear wall.
    Switchboard,
}

/// A room kept cold by her brine, its pipes banded round its walls under the deckhead (ADR 0266).
pub fn piped(kind: RoomKind, room: &ShipRoom) -> bool {
    matches!(kind, RoomKind::Hold | RoomKind::Service)
        && !room.crawl_space
        && room_kinds::says(&room.name, Says::Cold)
}

/// None where another family dresses it.
pub fn dressed(kind: RoomKind, room: &ShipRoom) -> Option<Dressed> {
    let name = room.name.as_str();
    let says = |what| room_kinds::says(name, what);
    match kind {
        RoomKind::Saloon if room_kinds::is_bar(name) => Some(Dressed::Bar),
        RoomKind::Saloon if says(Says::Mess) => Some(Dressed::Mess),
        RoomKind::Saloon if says(Says::Promenade) => None,
        RoomKind::Saloon => Some(Dressed::Sitting),
        RoomKind::Bath if !says(Says::TurkishBath) && !says(Says::SwimmingBath) => {
            Some(Dressed::Washroom)
        }
        RoomKind::Service => {
            if says(Says::Galley)
                || says(Says::Gymnasium)
                || says(Says::Cold)
                || crate::service_fittings::is_office(room)
            {
                None
            } else if says(Says::Washing) {
                Some(Dressed::Washroom)
            } else if says(Says::Barber) {
                Some(Dressed::Barber)
            } else if says(Says::Workshop) || says(Says::Carpenter) {
                Some(Dressed::Workshop)
            } else if says(Says::Jars) {
                Some(Dressed::Store)
            } else {
                None
            }
        }
        RoomKind::Cabin if !says(Says::Stateroom) => Some(Dressed::Cabin),
        RoomKind::Engine if says(Says::Switchboard) => Some(Dressed::Switchboard),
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

/// Its foot over a basin's splashback.
fn mirror(scale: f32) -> WallPart {
    let by = f64::from(scale);
    let below = crate::public_fittings::MIRROR_HEIGHT - crate::public_fittings::MIRROR_LOW;
    let above = crate::public_fittings::MIRROR_TOP - crate::public_fittings::MIRROR_HEIGHT;
    WallPart {
        part: MIRROR,
        height: MIRROR_MIDDLE,
        half: crate::public_fittings::MIRROR_HALF * by,
        low: MIRROR_MIDDLE - below * by,
        high: MIRROR_MIDDLE + above * by,
        scale: GVec3::splat(scale),
    }
}

fn towels() -> WallPart {
    WallPart {
        part: TOWEL_RAIL,
        height: TOWEL_FOOT,
        half: TOWEL_HALF,
        low: TOWEL_FOOT,
        high: TOWEL_FOOT + TOWEL_TOP,
        scale: GVec3::ONE,
    }
}

fn tools() -> WallPart {
    WallPart {
        part: TOOL_BOARD,
        height: TOOLS_FOOT,
        half: TOOLS_HALF,
        low: TOOLS_FOOT,
        high: TOOLS_FOOT + TOOLS_TOP,
        scale: GVec3::ONE,
    }
}

fn panel() -> WallPart {
    WallPart {
        part: SWITCHBOARD,
        height: 0.0,
        half: SWITCHBOARD_HALF,
        low: 0.0,
        high: SWITCHBOARD_TOP,
        scale: GVec3::ONE,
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

#[derive(Clone, Copy)]
struct Taken {
    room: usize,
    side: usize,
    from: f64,
    to: f64,
}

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
        let cold: Vec<usize> = kinds
            .iter()
            .enumerate()
            .filter_map(|(index, &kind)| piped(kind, &layout.rooms[index]).then_some(index))
            .collect();
        if rooms.is_empty() && cold.is_empty() {
            return;
        }
        self.find_glass();
        for room in cold {
            let glass = self.glass_of(room);
            self.brine(room, &glass);
        }
        for (room, dressed) in rooms {
            let glass = self.glass_of(room);
            match dressed {
                Dressed::Mess => {
                    self.hang(room, notices(), 1, &glass);
                    self.hang(room, picture(), 2, &glass);
                    self.hang(room, coat(), 1, &glass);
                }
                Dressed::Sitting => {
                    self.hang(room, mirror(BARBERS_MIRROR), 1, &glass);
                    self.hang(room, picture(), 3, &glass);
                }
                Dressed::Bar => {
                    self.hang(room, shelf(), 2, &glass);
                    self.hang(room, picture(), 1, &glass);
                }
                Dressed::Washroom => {
                    let basin = FurnitureKind::WashBasin;
                    if self.hang_over(basin, mirror(MIRROR_SCALE), room, &glass) == 0 {
                        self.hang(room, mirror(MIRROR_SCALE), 1, &glass);
                    }
                    self.hang(room, towels(), 1, &glass);
                }
                Dressed::Store => {
                    self.hang(room, shelf(), 2, &glass);
                }
                Dressed::Cabin => {
                    self.hang(room, picture(), 1, &glass);
                    self.hang(room, coat(), 1, &glass);
                }
                Dressed::Barber => {
                    let basin = FurnitureKind::WashBasin;
                    self.hang_over(basin, mirror(BARBERS_MIRROR), room, &glass);
                    self.hang(room, shelf(), 1, &glass);
                    self.hang(room, towels(), 1, &glass);
                }
                Dressed::Workshop => {
                    self.hang_over(FurnitureKind::WorkBench, tools(), room, &glass);
                }
                Dressed::Switchboard => self.switchboard(room, &glass),
            }
        }
    }

    /// One over every piece of a kind that stands against the room's walls; how many were hung.
    fn hang_over(
        &mut self,
        kind: FurnitureKind,
        part: WallPart,
        room: usize,
        glass: &[Pane],
    ) -> usize {
        let layout = Arc::clone(&self.layout);
        let within = &layout.rooms[room];
        let pieces = layout.blockers.iter().filter(|blocker| {
            blocker.name == kind.name()
                && (blocker.bottom - within.floor_height).abs() < 0.1
                && within.area.grow(0.05).encloses(blocker.area)
        });
        let mut hung = 0;
        for piece in pieces {
            let middle = piece.area.get_center();
            for wall in self.walls.of(room) {
                let along = if wall.along_x() { middle.x } else { middle.y };
                let off = (middle - wall.on_plan(along, 0.0)).dot(wall.normal());
                if along < wall.from || along > wall.to || !(0.0..=PIECE_OFF).contains(&off) {
                    continue;
                }
                if self.wall_part(part, &wall, along, glass) {
                    hung += 1;
                    self.taken.push(Taken {
                        room,
                        side: wall.side,
                        from: along - part.half,
                        to: along + part.half,
                    });
                    break;
                }
            }
        }
        hung
    }

    /// Panels side by side, a metre each, down the wall that takes the most of them.
    fn switchboard(&mut self, room: usize, glass: &[Pane]) {
        let part = panel();
        let wide = part.half * 2.0;
        let mut best: Option<(Wall, Vec<f64>)> = None;
        for wall in self.walls.of(room) {
            let count = ((wall.length() - 2.0 * END_CLEAR) / wide).floor();
            let first = wall.middle() - (count - 1.0) * part.half;
            let mut run = Vec::new();
            let mut longest = Vec::new();
            for index in 0..count as usize {
                let along = first + index as f64 * wide;
                let fits = self.head_over(&wall, along) >= part.high + 0.05
                    && self.clear(
                        &wall,
                        along - part.half..along + part.half,
                        part.low..part.high,
                        glass,
                        crate::wall_dresser::GLASS_CLEAR,
                    );
                if fits {
                    run.push(along);
                    if run.len() > longest.len() {
                        longest.clone_from(&run);
                    }
                } else {
                    run.clear();
                }
            }
            if best
                .as_ref()
                .is_none_or(|(_, most)| longest.len() > most.len())
            {
                best = Some((wall, longest));
            }
        }
        let Some((wall, run)) = best else {
            return;
        };
        for along in run {
            self.wall_part(part, &wall, along, glass);
        }
    }

    /// Each clear stretch of wall shared by whole lengths of pipe, just under its deckhead.
    fn brine(&mut self, room: usize, glass: &[Pane]) {
        for wall in self.walls.of(room) {
            let steps = (wall.length() / BRINE_STEP).floor() as usize;
            let foot_at = |head: f64| head - BRINE_UNDER - BRINE_HIGH;
            let mut from: Option<(f64, f64)> = None;
            let mut stretches = Vec::new();
            for step in 0..=steps {
                let a = wall.from + step as f64 * BRINE_STEP;
                let foot = if step < steps {
                    foot_at(self.head_over(&wall, a + BRINE_STEP * 0.5))
                } else {
                    f64::NAN
                };
                let clear = foot >= BRINE_LEAST_FOOT
                    && self.clear(
                        &wall,
                        a..a + BRINE_STEP,
                        foot..foot + BRINE_HIGH,
                        glass,
                        crate::wall_dresser::GLASS_CLEAR,
                    );
                let goes_on = clear && from.is_some_and(|(_, at)| (at - foot).abs() < 0.01);
                if goes_on {
                    continue;
                }
                if let Some((start, at)) = from.take() {
                    stretches.push((start, a, at));
                }
                if clear {
                    from = Some((a, foot));
                }
            }
            for (a, b, foot) in stretches {
                if b - a < BRINE_LEAST {
                    continue;
                }
                let count = ((b - a) / BRINE_WIDE).round().max(1.0);
                let wide = (b - a) / count;
                for index in 0..count as usize {
                    self.put(
                        BRINE_COIL,
                        room,
                        wall.at(a + (index as f64 + 0.5) * wide, foot, 0.0),
                        wall.right(),
                        wall.normal(),
                        GVec3::new((wide / BRINE_WIDE) as f32, 1.0, 1.0),
                        true,
                        None,
                    );
                }
            }
        }
    }

    /// Longest wall first, one to a wall.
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

/// The middle first, then out either way in turn.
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
