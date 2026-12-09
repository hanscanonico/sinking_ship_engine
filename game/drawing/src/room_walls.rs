//! The full walls round her rooms (Unity's `RoomWalls`).
//!
//! Rooms are named by their index in her layout, blockers and platforms likewise: Unity kept
//! them by reference. What it remembers (each room's runs, its kinds, the blockers seen in a
//! search) makes most of its questions `&mut self`.

use crate::room_kind::RoomKind;
use crate::room_kinds;
use sim::rect2::Rect2;
use sim::room_index::RoomIndex;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// A wall is no thicker than this (ShipSpace.WALL_MAX); one this tall is a full wall
/// whatever its deckhead.
pub const WALL_MAX: f64 = 0.3;
pub const FULL_WALL: f64 = 1.9;

/// How far inside a room's edge a point is in it, and what counts as the same height.
pub const INSIDE_BY: f64 = 0.02;
pub const SLIVER: f64 = 0.01;

/// The headroom of a room no deck covers, and a head's height: under it nothing stands proud
/// of a wall more than a wall fitting.
pub const OPEN_ROOM: f64 = 2.5;
pub const HEADROOM: f64 = 1.85;

/// A gap this wide between a side's walls is a doorway, and a point this far past a side is
/// beyond it.
pub const DOORWAY: f64 = 0.6;
pub const PAST: f64 = 0.3;

/// The side of the squares her blockers are filed in.
const CELL: f64 = 4.0;

/// How far past an area Roofing looks for slabs: past Ceiling's own reach round a point.
const SLAB_REACH: f64 = 0.1;

/// A side's way out of its room, by number (ShipSpace.OUTWARD): low z, high x, high z, low x.
pub const OUTWARD: [Vec2; 4] = [
    Vec2::new(0.0, -1.0),
    Vec2::new(1.0, 0.0),
    Vec2::new(0.0, 1.0),
    Vec2::new(-1.0, 0.0),
];

/// What roofs a room over a point of it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Roof {
    Open,
    Deck,
    Slab,
}

/// One run of full walls along a side of a room, seen from inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    /// Its room, by index, and that room's floor.
    pub room: usize,
    pub floor: f64,
    /// Which side: 0 low z, 1 high x, 2 high z, 3 low x; a side along x is even.
    pub side: usize,
    /// Along the side, in her plan's coordinate along it, from and to; half the wall's thickness.
    pub from: f64,
    pub to: f64,
    pub half: f64,
    /// The side's line, the room's edge it stands on.
    pub line: f64,
}

impl Wall {
    pub fn middle(&self) -> f64 {
        (self.from + self.to) * 0.5
    }

    pub fn length(&self) -> f64 {
        self.to - self.from
    }

    /// The way into the room off its face.
    pub fn normal(&self) -> Vec2 {
        -OUTWARD[self.side]
    }

    /// The way along it a part set on it takes as its across, so it stands turned and not
    /// mirrored: up crossed with Normal.
    pub fn right(&self) -> Vec2 {
        let normal = self.normal();
        Vec2::new(normal.y, -normal.x)
    }

    pub fn along_x(&self) -> bool {
        self.side.is_multiple_of(2)
    }

    /// The point of her plan so far along it and so far into the room off its line.
    pub fn on_plan(&self, along: f64, depth: f64) -> Vec2 {
        let point = if self.along_x() {
            Vec2::new(along, self.line)
        } else {
            Vec2::new(self.line, along)
        };
        point - OUTWARD[self.side] * depth
    }

    /// The point of her ship space so far along it, so high over its floor, and so far out of
    /// its face into the room.
    pub fn at(&self, along: f64, height: f64, off: f64) -> Vec3 {
        let point = self.on_plan(along, self.half + off);
        Vec3::new(point.x, self.floor + height, point.y)
    }

    /// The rectangle of her plan from a to b along it and from near to far out of its face.
    pub fn rect(&self, a: f64, b: f64, near: f64, far: f64) -> Rect2 {
        let low = self.on_plan(a, self.half + near);
        let high = self.on_plan(b, self.half + far);
        Rect2::new(Vec2::new(low.x.min(high.x), low.y.min(high.y)), Vec2::ZERO)
            .expand(Vec2::new(low.x.max(high.x), low.y.max(high.y)))
    }

    /// Where along it its end by another side is (RoomDressing.Wall.end_by): the end nearer
    /// that side.
    pub fn end_by(&self, side: usize) -> f64 {
        let low = if self.side % 2 == 1 { 0 } else { 3 };
        if side == low {
            self.from
        } else {
            self.to
        }
    }
}

/// The full walls round her rooms, as what dresses a room's walls reads them (the Godot game's
/// ShipSpace.wall_runs and RoomDressing.Wall): along each side of a room, each run of walls
/// that stand on its floor from it up to its deckhead, unbroken but by a sliver; the gaps
/// between them a doorway wide, and the room through each; how high a room's deckhead is
/// over a point, and whether a stair or anything else stands in a stretch of it. Read from
/// her data alone, her blockers filed by where they stand so a liner's two thousand rooms
/// are read in moments. A copy shares what any copy works out, with a search of its own, so
/// each family dressing her on its own worker reads one filing (`Survey`). Drawn only (D6).
#[derive(Clone)]
pub struct RoomWalls {
    filing: Arc<Filing>,
    seen: Vec<i32>,
    asked: i32,
}

/// What every copy of a layout's RoomWalls shares: her blockers and platforms filed, and each
/// room's runs and every room's kind as first worked out, by whichever copy asks first.
struct Filing {
    layout: Arc<ShipLayout>,
    filed: HashMap<i64, Vec<usize>>,
    /// Her platforms, by index, filed as her blockers are.
    decks: HashMap<i64, Vec<usize>>,
    rooms: RoomIndex,
    runs: Vec<OnceLock<Vec<Wall>>>,
    kinds: OnceLock<Vec<RoomKind>>,
}

impl RoomWalls {
    pub fn new(layout: Arc<ShipLayout>) -> RoomWalls {
        let mut filed: HashMap<i64, Vec<usize>> = HashMap::new();
        for (index, blocker) in layout.blockers.iter().enumerate() {
            for key in keys(plan_of(blocker)) {
                filed.entry(key).or_default().push(index);
            }
        }
        let mut decks: HashMap<i64, Vec<usize>> = HashMap::new();
        for (index, platform) in layout.platforms.iter().enumerate() {
            for key in keys(platform.area) {
                decks.entry(key).or_default().push(index);
            }
        }
        RoomWalls {
            seen: vec![0; layout.blockers.len()],
            asked: 0,
            filing: Arc::new(Filing {
                rooms: RoomIndex::new(Arc::clone(&layout)),
                runs: (0..layout.rooms.len()).map(|_| OnceLock::new()).collect(),
                kinds: OnceLock::new(),
                layout,
                filed,
                decks,
            }),
        }
    }

    pub fn layout(&self) -> &Arc<ShipLayout> {
        &self.filing.layout
    }

    /// Every room's kind, a narrow room a passage or a cuddy by its doorways (RoomKinds).
    pub fn kinds(&mut self) -> &[RoomKind] {
        if self.filing.kinds.get().is_none() {
            let layout = Arc::clone(&self.filing.layout);
            let mut doorways = |room: usize| self.doorways(room);
            let kinds = room_kinds::of(&layout, Some(&mut doorways));
            let _ = self.filing.kinds.set(kinds);
        }
        self.filing.kinds.get().map_or(&[], Vec::as_slice)
    }

    /// Every room's kind, if a copy has worked them out (`kinds`).
    pub fn worked_out_kinds(&self) -> Option<&[RoomKind]> {
        self.filing.kinds.get().map(Vec::as_slice)
    }

    /// Her blockers whose plan comes within an area, each once, by index.
    pub fn near(&mut self, area: Rect2) -> Vec<usize> {
        self.asked += 1;
        let mut found = Vec::new();
        for key in keys(area) {
            let Some(held) = self.filing.filed.get(&key) else {
                continue;
            };
            for &index in held {
                if self.seen[index] == self.asked {
                    continue;
                }
                self.seen[index] = self.asked;
                if plan_of(&self.filing.layout.blockers[index]).intersects(area, true) {
                    found.push(index);
                }
            }
        }
        found
    }

    /// A room's full walls, run by run, side by side (ShipSpace.wall_runs).
    pub fn of(&mut self, room: usize) -> Vec<Wall> {
        if let Some(kept) = self.filing.runs[room].get() {
            return kept.clone();
        }
        let layout = Arc::clone(&self.filing.layout);
        let of = &layout.rooms[room];
        let mut runs = Vec::new();
        let area = of.area;
        let near = self.near(area.grow(INSIDE_BY));
        let walls: Vec<&ShipBlocker> = near
            .into_iter()
            .map(|index| &layout.blockers[index])
            .filter(|blocker| self.full_wall_of(blocker, of))
            .collect();

        for side in 0..4usize {
            let along_x = side.is_multiple_of(2);
            let line = line_of(of, side);
            let low = if along_x {
                area.position.x
            } else {
                area.position.y
            };
            let high = if along_x { area.end().x } else { area.end().y };
            let mut pieces: Vec<(f64, f64, f64)> = Vec::new();
            for blocker in &walls {
                let bx = blocker.area;
                let across_low = if along_x {
                    bx.position.y
                } else {
                    bx.position.x
                };
                let across_high = if along_x { bx.end().y } else { bx.end().x };
                if across_high - across_low > WALL_MAX
                    || line < across_low - SLIVER
                    || line > across_high + SLIVER
                {
                    continue;
                }
                let from = if along_x {
                    bx.position.x
                } else {
                    bx.position.y
                };
                let to = if along_x { bx.end().x } else { bx.end().y };
                pieces.push((
                    from.max(low),
                    to.min(high),
                    (across_high - across_low) * 0.5,
                ));
            }
            pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f64, f64, f64)> = Vec::new();
            for (from, to, half) in pieces {
                if to - from < SLIVER {
                    continue;
                }
                match merged.last_mut() {
                    Some(last) if from <= last.1 + SLIVER => {
                        *last = (last.0, last.1.max(to), last.2.min(half));
                    }
                    _ => merged.push((from, to, half)),
                }
            }
            for (from, to, half) in merged {
                let start = from.max(low + half);
                let end = to.min(high - half);
                if end - start > SLIVER {
                    runs.push(Wall {
                        room,
                        floor: of.floor_height,
                        side,
                        from: start,
                        to: end,
                        half,
                        line,
                    });
                }
            }
        }
        self.filing.runs[room].get_or_init(|| runs).clone()
    }

    /// The gaps along a side of a room between its full walls, a doorway wide at least
    /// (RoomDressing._gaps).
    pub fn gaps(&mut self, room: usize, side: usize) -> Vec<(f64, f64)> {
        let area = self.filing.layout.rooms[room].area;
        let along_x = side.is_multiple_of(2);
        let low = if along_x {
            area.position.x
        } else {
            area.position.y
        };
        let high = if along_x { area.end().x } else { area.end().y };
        let mut edges = vec![low + 0.1];
        for run in self.of(room) {
            if run.side == side {
                edges.push(run.from);
                edges.push(run.to);
            }
        }
        edges.push(high - 0.1);
        edges.sort_by(f64::total_cmp);
        let mut gaps = Vec::new();
        let mut index = 0;
        while index + 1 < edges.len() {
            if edges[index + 1] - edges[index] >= DOORWAY {
                gaps.push((edges[index], edges[index + 1]));
            }
            index += 2;
        }
        gaps
    }

    /// The room through a gap along a side of a room, by its index; -1 where none is or a
    /// wall stands across the way (RoomDressing._beyond).
    pub fn beyond(&mut self, room: usize, side: usize, gap: (f64, f64)) -> i32 {
        let layout = Arc::clone(&self.filing.layout);
        let of = &layout.rooms[room];
        let middle = (gap.0 + gap.1) * 0.5;
        let here = on_side(of, side, middle, PAST);
        let past = on_side(of, side, middle, -PAST);
        if self.walled_between(here, past, of.floor_height, of.floor_height + FULL_WALL) {
            return -1;
        }
        self.filing
            .rooms
            .room_around(Vec3::new(past.x, of.floor_height + 1.0, past.y), 0.12)
    }

    /// How many of a room's gaps lead into another room: its doorways.
    pub fn doorways(&mut self, room: usize) -> i32 {
        let mut count = 0;
        for side in 0..4 {
            for gap in self.gaps(room, side) {
                if self.beyond(room, side, gap) != -1 {
                    count += 1;
                }
            }
        }
        count
    }

    /// The height of a room's deckhead over a point (ShipSpace.ceiling): the lowest deck or
    /// slab over its floor there, or OpenRoom over it.
    pub fn ceiling(&mut self, room: &ShipRoom, x: f64, z: f64) -> f64 {
        self.roof(room, x, z).0
    }

    /// The underside of what roofs a room over a point: a deck's its thickness under it, a
    /// slab's its bottom; NaN where nothing roofs it.
    pub fn deckhead(&mut self, room: &ShipRoom, x: f64, z: f64) -> f64 {
        match self.roof(room, x, z) {
            (_, Roof::Open) => f64::NAN,
            (height, Roof::Deck) => height - crate::ship_drawing::DECK_THICKNESS as f64,
            (height, Roof::Slab) => height,
        }
    }

    /// The lowest deck or slab over a room's floor at a point, and which it is.
    fn roof(&mut self, room: &ShipRoom, x: f64, z: f64) -> (f64, Roof) {
        // Allocating nothing: RoomSpace asks it at every step of every look a point of her
        // drawing takes across a room, millions of times for a Titanic (#298). The lowest of
        // what roofs the point either way, so the order they are met in is no matter.
        let mut height = room.floor_height + OPEN_ROOM;
        let mut roofed = false;
        let mut roof = Roof::Open;
        let point = Vec2::new(x, z);
        if let Some(decks) = self
            .filing
            .decks
            .get(&key((x / CELL).floor(), (z / CELL).floor()))
        {
            for &deck in decks {
                let platform = &self.filing.layout.platforms[deck];
                if platform.height > room.floor_height + 0.5
                    && platform.contains(x, z)
                    && (!roofed || platform.height < height)
                {
                    height = platform.height;
                    roofed = true;
                    roof = Roof::Deck;
                }
            }
        }

        let near = Rect2::new(point, Vec2::ZERO).grow(0.05);
        self.asked += 1;
        let x1 = (near.end().x / CELL).floor() as i32;
        let z0 = (near.position.y / CELL).floor() as i32;
        let z1 = (near.end().y / CELL).floor() as i32;
        for column in (near.position.x / CELL).floor() as i32..=x1 {
            for row in z0..=z1 {
                let Some(held) = self.filing.filed.get(&key(column as f64, row as f64)) else {
                    continue;
                };
                for &index in held {
                    if self.seen[index] == self.asked {
                        continue;
                    }
                    self.seen[index] = self.asked;
                    let slab = &self.filing.layout.blockers[index];
                    if plan_of(slab).intersects(near, true)
                        && slab.shape == BlockerShape::Box
                        && slab.top - slab.bottom <= WALL_MAX
                        && !is_wall(slab)
                        && slab.bottom > room.floor_height + SLIVER
                        && slab.bottom < height
                        && slab.area.grow(INSIDE_BY).has_point(point)
                    {
                        height = slab.bottom;
                        roof = Roof::Slab;
                    }
                }
            }
        }
        (height, roof)
    }

    /// What can roof a room anywhere over an area of its plan, for CeilingAmong: every deck
    /// over its floor (as Ceiling takes one) that reaches into the area, edges and all, and
    /// every slab under one that comes within SlabReach of it — all Ceiling would find for
    /// a point of the area, and more. By index, added to decks and slabs.
    pub fn roofing(
        &mut self,
        room: &ShipRoom,
        area: Rect2,
        decks: &mut Vec<usize>,
        slabs: &mut Vec<usize>,
    ) {
        let over = room.floor_height + 0.5;
        for (index, platform) in self.filing.layout.platforms.iter().enumerate() {
            if platform.height > over && platform.area.intersects(area, true) {
                decks.push(index);
            }
        }
        for index in self.near(area.grow(SLAB_REACH)) {
            let slab = &self.filing.layout.blockers[index];
            if slab.shape == BlockerShape::Box
                && slab.top - slab.bottom <= WALL_MAX
                && !is_wall(slab)
                && slab.bottom > room.floor_height + SLIVER
            {
                slabs.push(index);
            }
        }
    }

    /// Whether an area reaches over a stair standing between two heights
    /// (RoomDressing.over_a_ramp).
    pub fn over_a_ramp(&self, area: Rect2, low: f64, high: f64) -> bool {
        self.filing.layout.ramps.iter().any(|ramp| {
            let top = ramp.start_height.max(ramp.end_height);
            ramp.area.intersects(area, false) && ramp.base() < high && top > low
        })
    }

    /// Whether nothing but floor stands in an area between two heights: no blocker and no
    /// stair between them (ShipSpace.clear, which counts a stair on any deck, but its deck).
    pub fn clear(&mut self, area: Rect2, bottom: f64, top: f64) -> bool {
        let layout = Arc::clone(&self.filing.layout);
        for index in self.near(area) {
            let blocker = &layout.blockers[index];
            if blocker.top <= bottom + SLIVER || blocker.bottom >= top - SLIVER {
                continue;
            }
            if blocker.shape == BlockerShape::Box {
                if area.grow(-SLIVER).intersects(blocker.area, false) {
                    return false;
                }
            } else {
                let nearest = Vec2::new(
                    area.position.x.max(blocker.centre.x.min(area.end().x)),
                    area.position.y.max(blocker.centre.y.min(area.end().y)),
                );
                if (nearest - blocker.centre).length() < blocker.radius {
                    return false;
                }
            }
        }
        !layout.ramps.iter().any(|ramp| {
            area.intersects(ramp.area, false)
                && ramp.base() < top
                && ramp.start_height.max(ramp.end_height) > bottom
        })
    }

    /// The boxes thicker than a wall standing at a height over a room's floor with their
    /// middles in it, by index.
    pub fn boxes_at(&mut self, room: &ShipRoom, over: f64) -> Vec<usize> {
        let layout = Arc::clone(&self.filing.layout);
        self.near(room.area)
            .into_iter()
            .filter(|&index| {
                let blocker = &layout.blockers[index];
                blocker.shape == BlockerShape::Box
                    && !is_wall(blocker)
                    && (blocker.bottom - (room.floor_height + over)).abs() < 0.005 + SLIVER
                    && room.area.has_point(blocker.area.get_center())
            })
            .collect()
    }

    /// Whether a wall standing from one height to another stands between two points of her plan.
    fn walled_between(&mut self, from: Vec2, to: Vec2, bottom: f64, top: f64) -> bool {
        let between = Rect2::new(from, Vec2::ZERO).expand(to).grow(0.001);
        let layout = Arc::clone(&self.filing.layout);
        self.near(between).into_iter().any(|index| {
            let blocker = &layout.blockers[index];
            is_wall(blocker)
                && blocker.area.intersects(between, false)
                && blocker.bottom <= bottom + SLIVER
                && blocker.top >= top
        })
    }

    /// Whether a blocker is one of a room's full walls: a wall on its floor by it, up to its
    /// deckhead or a full wall's height (ShipSpace._full_wall_of).
    fn full_wall_of(&mut self, blocker: &ShipBlocker, room: &ShipRoom) -> bool {
        if !is_wall(blocker)
            || (blocker.bottom - room.floor_height).abs() >= 0.05
            || !blocker.area.grow(INSIDE_BY).intersects(room.area, false)
        {
            return false;
        }
        if blocker.top - blocker.bottom > FULL_WALL {
            return true;
        }
        let inner = room.area.grow(-INSIDE_BY);
        let centre = blocker.area.get_center();
        let at = Vec2::new(
            inner.position.x.max(centre.x.min(inner.end().x)),
            inner.position.y.max(centre.y.min(inner.end().y)),
        );
        blocker.top >= self.ceiling(room, at.x, at.y) - SLIVER
    }
}

/// Whether a blocker is a wall: a box no thicker than WallMax either way.
pub fn is_wall(blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Box && blocker.area.size.x.min(blocker.area.size.y) <= WALL_MAX
}

/// A room's deckhead over a point of an area, as Ceiling works it out, from what Roofing
/// found for that area (by index into her layout): the same lowest of the same decks and
/// slabs, without looking them up (RoomSpace asks it millions of times for a Titanic, #298).
pub fn ceiling_among(
    layout: &ShipLayout,
    room: &ShipRoom,
    x: f64,
    z: f64,
    decks: &[usize],
    slabs: &[usize],
) -> f64 {
    let mut height = room.floor_height + OPEN_ROOM;
    let mut roofed = false;
    for &deck in decks {
        let platform = &layout.platforms[deck];
        if platform.contains(x, z) && (!roofed || platform.height < height) {
            height = platform.height;
            roofed = true;
        }
    }
    if slabs.is_empty() {
        return height;
    }
    let point = Vec2::new(x, z);
    let near = Rect2::new(point, Vec2::ZERO).grow(0.05);
    for &index in slabs {
        let slab = &layout.blockers[index];
        if plan_of(slab).intersects(near, true)
            && slab.bottom < height
            && slab.area.grow(INSIDE_BY).has_point(point)
        {
            height = slab.bottom;
        }
    }
    height
}

/// The point of her plan so far along a side of a room and so far into it off its line
/// (ShipSpace.on_side).
pub fn on_side(room: &ShipRoom, side: usize, along: f64, depth: f64) -> Vec2 {
    let line = line_of(room, side);
    let point = if side.is_multiple_of(2) {
        Vec2::new(along, line)
    } else {
        Vec2::new(line, along)
    };
    point - OUTWARD[side] * depth
}

/// A side's line: the room's edge it stands on.
pub fn line_of(room: &ShipRoom, side: usize) -> f64 {
    let area = room.area;
    match side {
        0 => area.position.y,
        1 => area.end().x,
        2 => area.end().y,
        _ => area.position.x,
    }
}

/// A blocker's plan: a box's area, a cylinder's square round it.
fn plan_of(blocker: &ShipBlocker) -> Rect2 {
    if blocker.shape == BlockerShape::Box {
        return blocker.area;
    }
    Rect2::new(
        blocker.centre - Vec2::new(blocker.radius, blocker.radius),
        Vec2::new(blocker.radius * 2.0, blocker.radius * 2.0),
    )
}

/// The key a square of her plan is filed under, as Keys gives it.
fn key(column: f64, row: f64) -> i64 {
    ((column as i32 as i64) << 32) ^ (row as i32 as u32 as i64)
}

fn keys(area: Rect2) -> Vec<i64> {
    let x0 = (area.position.x / CELL).floor() as i32;
    let x1 = (area.end().x / CELL).floor() as i32;
    let z0 = (area.position.y / CELL).floor() as i32;
    let z1 = (area.end().y / CELL).floor() as i32;
    let mut keys = Vec::new();
    for x in x0..=x1 {
        for z in z0..=z1 {
            keys.push(((x as i64) << 32) ^ (z as u32 as i64));
        }
    }
    keys
}
