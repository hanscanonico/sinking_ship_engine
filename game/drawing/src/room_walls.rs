//! The full walls round her rooms; rooms, blockers and platforms named by layout index.

use crate::furniture_kind::{FurnitureKind, OVERMANTEL};
use crate::her_walls::{is_wall, WALL_MAX};
use crate::maths::root;
use crate::plan_grid::PlanGrid;
use crate::room_kind::RoomKind;
use crate::room_kinds;
use sim::rect2::Rect2;
use sim::room_index::RoomIndex;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub(crate) const FULL_WALL: f64 = 1.9;

pub(crate) const INSIDE_BY: f64 = 0.02;
pub const SLIVER: f64 = 0.01;

/// Under HEADROOM nothing stands proud of a wall more than a wall fitting.
pub const OPEN_ROOM: f64 = 2.5;
pub const HEADROOM: f64 = 1.85;

pub(crate) const DOORWAY: f64 = 0.6;
pub(crate) const PAST: f64 = 0.3;

/// Of a wall, a shorter stretch than this is a post or a notch in it and not its face.
const NOTCH: f64 = 0.3;

/// How far off a room's side the face of a casing along it may be.
const CASED: f64 = 0.1;

/// Along a gap, how often it is looked at for a solid past it.
const FILLED_STEP: f64 = 0.1;

const CELL: f64 = 4.0;

/// Past Ceiling's own reach round a point.
const SLAB_REACH: f64 = 0.1;

/// ShipSpace.OUTWARD: low z, high x, high z, low x.
pub(crate) const OUTWARD: [Vec2; 4] = [
    Vec2::new(0.0, -1.0),
    Vec2::new(1.0, 0.0),
    Vec2::new(0.0, 1.0),
    Vec2::new(-1.0, 0.0),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Roof {
    Open,
    Deck,
    Slab,
}

/// One run of full walls along a side of a room, seen from inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub room: usize,
    pub floor: f64,
    /// 0 low z, 1 high x, 2 high z, 3 low x; a side along x is even.
    pub side: usize,
    pub from: f64,
    pub to: f64,
    pub half: f64,
    /// The room's edge it stands on.
    pub line: f64,
}

impl Wall {
    pub(crate) fn longest_first(a: &Wall, b: &Wall) -> std::cmp::Ordering {
        b.length()
            .total_cmp(&a.length())
            .then(a.side.cmp(&b.side))
            .then(a.from.total_cmp(&b.from))
    }

    pub fn middle(&self) -> f64 {
        (self.from + self.to) * 0.5
    }

    pub fn length(&self) -> f64 {
        self.to - self.from
    }

    /// Into the room off its face.
    pub fn normal(&self) -> Vec2 {
        -OUTWARD[self.side]
    }

    /// Up crossed with Normal, so a part set on it stands turned and not mirrored.
    pub fn right(&self) -> Vec2 {
        let normal = self.normal();
        Vec2::new(normal.y, -normal.x)
    }

    pub fn along_x(&self) -> bool {
        self.side.is_multiple_of(2)
    }

    pub(crate) fn on_plan(&self, along: f64, depth: f64) -> Vec2 {
        let point = if self.along_x() {
            Vec2::new(along, self.line)
        } else {
            Vec2::new(self.line, along)
        };
        point - OUTWARD[self.side] * depth
    }

    /// `off` out of its face into the room.
    pub fn at(&self, along: f64, height: f64, off: f64) -> Vec3 {
        let point = self.on_plan(along, self.half + off);
        Vec3::new(point.x, self.floor + height, point.y)
    }

    pub fn rect(&self, a: f64, b: f64, near: f64, far: f64) -> Rect2 {
        let low = self.on_plan(a, self.half + near);
        let high = self.on_plan(b, self.half + far);
        Rect2::new(Vec2::new(low.x.min(high.x), low.y.min(high.y)), Vec2::ZERO)
            .expand(Vec2::new(low.x.max(high.x), low.y.max(high.y)))
    }

    /// RoomDressing.Wall.end_by.
    pub(crate) fn end_by(&self, side: usize) -> f64 {
        let low = if self.side % 2 == 1 { 0 } else { 3 };
        if side == low {
            self.from
        } else {
            self.to
        }
    }
}

/// Of a room's side, how far its walls run as thick as each other.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stretch {
    from: f64,
    to: f64,
    half: f64,
}

impl Stretch {
    fn length(&self) -> f64 {
        self.to - self.from
    }

    fn as_thick_as(&self, other: &Stretch) -> bool {
        (self.half - other.half).abs() < SLIVER
    }

    fn notched_by(&self, other: &Stretch) -> bool {
        self.length().min(other.length()) < NOTCH
    }
}

/// The walls along a side by the thickest at each place, a post or a notch gone with what it is in.
fn stretches(walls: &[Stretch]) -> Vec<Stretch> {
    let mut edges: Vec<f64> = walls.iter().flat_map(|wall| [wall.from, wall.to]).collect();
    edges.sort_by(f64::total_cmp);
    let between = edges.windows(2).filter_map(|edge| {
        let (from, to) = (edge[0], edge[1]);
        let middle = (from + to) * 0.5;
        let here = walls
            .iter()
            .filter(|wall| wall.from <= middle && middle <= wall.to);
        let half = here.map(|wall| wall.half).reduce(f64::max)?;
        Some(Stretch { from, to, half })
    });
    let even = joined(between, Stretch::as_thick_as);
    joined(even, |a, b| a.as_thick_as(b) || a.notched_by(b))
}

/// Stretches end to end made one where `alike` says so, as thick as the longer.
fn joined(
    each: impl IntoIterator<Item = Stretch>,
    alike: impl Fn(&Stretch, &Stretch) -> bool,
) -> Vec<Stretch> {
    let mut whole: Vec<Stretch> = Vec::new();
    for next in each {
        match whole.last_mut() {
            Some(last) if next.from - last.to < SLIVER && alike(last, &next) => {
                if next.length() > last.length() {
                    last.half = next.half;
                }
                last.to = next.to;
            }
            _ => whole.push(next),
        }
    }
    whole
}

/// A copy shares what any copy works out, with a search of its own (`Survey`).
#[derive(Clone)]
pub struct RoomWalls {
    filing: Arc<Filing>,
    seen: Vec<i32>,
    asked: i32,
}

/// Worked out once, by whichever copy asks first.
struct Filing {
    layout: Arc<ShipLayout>,
    filed: PlanGrid<usize>,
    decks: PlanGrid<usize>,
    rooms: RoomIndex,
    runs: Vec<OnceLock<Vec<Wall>>>,
    kinds: OnceLock<Vec<RoomKind>>,
}

impl RoomWalls {
    pub fn new(layout: Arc<ShipLayout>) -> RoomWalls {
        let mut filed = PlanGrid::new(CELL);
        for (index, blocker) in layout.blockers.iter().enumerate() {
            filed.file(plan_of(blocker), index);
        }
        let mut decks = PlanGrid::new(CELL);
        for (index, platform) in layout.platforms.iter().enumerate() {
            decks.file(platform.area, index);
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

    /// A narrow room a passage or a cuddy by its doorways (RoomKinds).
    pub fn kinds(&mut self) -> &[RoomKind] {
        if self.filing.kinds.get().is_none() {
            let layout = Arc::clone(&self.filing.layout);
            let mut doorways = |room: usize| self.doorways(room);
            let kinds = room_kinds::of(&layout, Some(&mut doorways));
            let _ = self.filing.kinds.set(kinds);
        }
        self.filing.kinds.get().map_or(&[], Vec::as_slice)
    }

    pub(crate) fn worked_out_kinds(&self) -> Option<&[RoomKind]> {
        self.filing.kinds.get().map(Vec::as_slice)
    }

    /// Each once.
    pub fn near(&mut self, area: Rect2) -> Vec<usize> {
        self.asked += 1;
        let mut found = Vec::new();
        for held in self.filing.filed.over(area) {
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

    /// ShipSpace.wall_runs.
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
            let (low, high) = area.span(along_x);
            let mut pieces = Vec::new();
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
                let (from, to) = bx.span(along_x);
                pieces.push(Stretch {
                    from: from.max(low),
                    to: to.min(high),
                    half: (across_high - across_low) * 0.5,
                });
            }
            pieces.retain(|piece| piece.length() >= SLIVER);
            for Stretch { from, to, half } in stretches(&pieces) {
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

    /// The faces of casings along a room's sides, past its walls: too thick to be among them.
    pub fn cased(&mut self, room: usize) -> Vec<Wall> {
        let layout = Arc::clone(&self.filing.layout);
        let of = &layout.rooms[room];
        let walls = self.of(room);
        let mut faces = Vec::new();
        for index in self.near(of.area.grow(CASED)) {
            let solid = &layout.blockers[index];
            let floor = of.floor_height;
            if solid.shape != BlockerShape::Box
                || is_wall(solid)
                || !solid.name.is_empty()
                || solid.bottom > floor + 0.05
                || solid.top < floor + FULL_WALL
            {
                continue;
            }
            for side in 0..4usize {
                let along_x = side.is_multiple_of(2);
                let [along, across] = spans(solid.area, along_x);
                let face = if side == 1 || side == 2 {
                    across.0
                } else {
                    across.1
                };
                if (face - line_of(of, side)).abs() > CASED {
                    continue;
                }
                let [held, _] = spans(of.area, along_x);
                let mut from = along.0.max(held.0);
                let to = along.1.min(held.1);
                let mut free = Vec::new();
                // In the order of their stretches, as `of` gives them.
                for wall in walls.iter().filter(|wall| wall.side == side) {
                    free.push((from, to.min(wall.from - wall.half)));
                    from = from.max(wall.to + wall.half);
                }
                free.push((from, to));
                free.retain(|(from, to)| to - from > NOTCH);
                faces.extend(free.into_iter().map(|(from, to)| Wall {
                    room,
                    floor,
                    side,
                    from,
                    to,
                    half: (across.1 - across.0) * 0.5,
                    line: (across.0 + across.1) * 0.5,
                }));
            }
        }
        faces
    }

    /// The full height's face first met going aft from `at`: a casing's in the room's midst too.
    pub(crate) fn faced_aft(&mut self, room: usize, at: Vec2) -> Option<Wall> {
        let layout = Arc::clone(&self.filing.layout);
        let of = &layout.rooms[room];
        let abreast = of.area.position.y..of.area.end().y;
        if !abreast.contains(&at.y) || at.x < of.area.position.x {
            return None;
        }
        let edge = Vec2::new(of.area.position.x - INSIDE_BY, at.y);
        let way = Rect2::new(edge, Vec2::ZERO).expand(at);
        let met = self.near(way).into_iter();
        let area = met
            .map(|index| &layout.blockers[index])
            .filter(|solid| {
                solid.shape == BlockerShape::Box
                    && solid.name.is_empty()
                    && (solid.bottom - of.floor_height).abs() < 0.05
                    && solid.top - solid.bottom > FULL_WALL
            })
            .map(|solid| solid.area)
            .filter(|area| area.end().x < at.x)
            .max_by(|a, b| a.end().x.total_cmp(&b.end().x))?;
        Some(Wall {
            room,
            floor: of.floor_height,
            side: 3,
            from: area.position.y,
            to: area.end().y,
            half: area.size.x * 0.5,
            line: area.get_center().x,
        })
    }

    /// A doorway wide at least (RoomDressing._gaps).
    pub(crate) fn gaps(&mut self, room: usize, side: usize) -> Vec<(f64, f64)> {
        let area = self.filing.layout.rooms[room].area;
        let along_x = side.is_multiple_of(2);
        let (low, high) = area.span(along_x);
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

    /// -1 where none is or a wall stands across the way (RoomDressing._beyond).
    pub fn beyond(&mut self, room: usize, side: usize, gap: (f64, f64)) -> i32 {
        let layout = Arc::clone(&self.filing.layout);
        let of = &layout.rooms[room];
        let (here, past) = both_sides(of, side, gap);
        if self.walled_between(here, past, of.floor_height, of.floor_height + FULL_WALL) {
            return -1;
        }
        self.filing
            .rooms
            .room_around(Vec3::new(past.x, of.floor_height + 1.0, past.y), 0.12)
    }

    /// Whether a body could pass the gap: no wall across the way, solids past it not filling it.
    pub(crate) fn opens(&mut self, room: usize, side: usize, gap: (f64, f64)) -> bool {
        let layout = Arc::clone(&self.filing.layout);
        let of = &layout.rooms[room];
        let (here, past) = both_sides(of, side, gap);
        let (bottom, top) = (of.floor_height, of.floor_height + FULL_WALL);
        if self.walled_between(here, past, bottom, top) {
            return false;
        }
        let solids = self.solids_past(room, side, gap);
        let mut along = gap.0 + FILLED_STEP * 0.5;
        while along < gap.1 {
            let at = on_side(of, side, along, -PAST);
            if !solids.iter().any(|area| area.grow(0.001).has_point(at)) {
                return true;
            }
            along += FILLED_STEP;
        }
        false
    }

    /// Her trunks and casings standing just past a gap in a room's side, floor to deckhead.
    fn solids_past(&mut self, room: usize, side: usize, gap: (f64, f64)) -> Vec<Rect2> {
        let layout = Arc::clone(&self.filing.layout);
        let of = &layout.rooms[room];
        let across = Rect2::new(on_side(of, side, gap.0, -PAST), Vec2::ZERO)
            .expand(on_side(of, side, gap.1, -PAST))
            .grow(0.001);
        let (bottom, top) = (of.floor_height, of.floor_height + FULL_WALL);
        self.near(across)
            .into_iter()
            .map(|index| &layout.blockers[index])
            .filter(|blocker| {
                blocker.shape == BlockerShape::Box
                    && blocker.bottom <= bottom + SLIVER
                    && blocker.top >= top
            })
            .map(|blocker| blocker.area)
            .filter(|area| area.intersects(across, false))
            .collect()
    }

    /// The parts of a gap a body could pass: a casing's face along the rest of it is a wall.
    pub(crate) fn passable(
        &mut self,
        room: usize,
        side: usize,
        gap: (f64, f64),
    ) -> Vec<(f64, f64)> {
        if !self.opens(room, side, gap) {
            return Vec::new();
        }
        let along_x = side.is_multiple_of(2);
        let mut filled: Vec<(f64, f64)> = self
            .solids_past(room, side, gap)
            .into_iter()
            .map(|area| match along_x {
                true => (area.position.x, area.end().x),
                false => (area.position.y, area.end().y),
            })
            .collect();
        filled.push((gap.1, gap.1));
        filled.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut parts = Vec::new();
        let mut reached = gap.0;
        for (from, to) in filled {
            if from.min(gap.1) - reached >= DOORWAY {
                parts.push((reached, from.min(gap.1)));
            }
            reached = reached.max(to);
        }
        if parts.is_empty() {
            parts.push(gap);
        }
        parts
    }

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

    /// ShipSpace.ceiling: the lowest deck or slab over its floor there, or OpenRoom over it.
    pub fn ceiling(&mut self, room: &ShipRoom, x: f64, z: f64) -> f64 {
        self.roof(room, x, z).0
    }

    /// The underside of what roofs it; NaN where nothing does.
    pub fn deckhead(&mut self, room: &ShipRoom, x: f64, z: f64) -> f64 {
        match self.roof(room, x, z) {
            (_, Roof::Open) => f64::NAN,
            (height, Roof::Deck) => height - crate::her_measures::DECK_THICKNESS as f64,
            (height, Roof::Slab) => height,
        }
    }

    fn roof(&mut self, room: &ShipRoom, x: f64, z: f64) -> (f64, Roof) {
        // Allocates nothing: RoomSpace asks it millions of times for a Titanic.
        let mut height = room.floor_height + OPEN_ROOM;
        let mut roofed = false;
        let mut roof = Roof::Open;
        let point = Vec2::new(x, z);
        for &deck in self.filing.decks.at(x, z) {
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

        let near = Rect2::new(point, Vec2::ZERO).grow(0.05);
        self.asked += 1;
        for held in self.filing.filed.over(near) {
            for &index in held {
                if self.seen[index] == self.asked {
                    continue;
                }
                self.seen[index] = self.asked;
                let slab = &self.filing.layout.blockers[index];
                if plan_of(slab).intersects(near, true)
                    && is_slab_over(slab, room)
                    && slab.bottom < height
                    && slab.area.grow(INSIDE_BY).has_point(point)
                {
                    height = slab.bottom;
                    roof = Roof::Slab;
                }
            }
        }
        (height, roof)
    }

    /// What can roof a room anywhere over an area, for `ceiling_among`.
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
            if is_slab_over(slab, room) {
                slabs.push(index);
            }
        }
    }

    /// RoomDressing.over_a_ramp.
    pub(crate) fn over_a_ramp(&self, area: Rect2, low: f64, high: f64) -> bool {
        self.filing.layout.ramps.iter().any(|ramp| {
            let top = ramp.start_height.max(ramp.end_height);
            ramp.area.intersects(area, false) && ramp.base() < high && top > low
        })
    }

    /// ShipSpace.clear, but a stair counts only between the heights, not on any deck.
    pub fn clear(&mut self, area: Rect2, bottom: f64, top: f64) -> bool {
        self.clear_but(area, bottom, top, &|_| false)
    }

    /// As `clear`, with the blockers `but` names left out.
    pub(crate) fn clear_but(
        &mut self,
        area: Rect2,
        bottom: f64,
        top: f64,
        but: &dyn Fn(&ShipBlocker) -> bool,
    ) -> bool {
        let layout = Arc::clone(&self.filing.layout);
        for index in self.near(area) {
            let blocker = &layout.blockers[index];
            let past = drawn_top(blocker) <= bottom + SLIVER || blocker.bottom >= top - SLIVER;
            if past || but(blocker) {
                continue;
            }
            if stands_in(area, blocker) {
                return false;
            }
        }
        !layout.ramps.iter().any(|ramp| {
            area.intersects(ramp.area, false)
                && ramp.base() < top
                && ramp.start_height.max(ramp.end_height) > bottom
        })
    }

    /// Boxes thicker than a wall standing `over` its floor, their middles in it.
    pub(crate) fn boxes_at(&mut self, room: &ShipRoom, over: f64) -> Vec<usize> {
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

    /// Up to its deckhead or a full wall's height (ShipSpace._full_wall_of).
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

/// Thin, lying, and clear of the room's floor.
fn is_slab_over(slab: &ShipBlocker, room: &ShipRoom) -> bool {
    slab.shape == BlockerShape::Box
        && slab.top - slab.bottom <= WALL_MAX
        && !is_wall(slab)
        && slab.bottom > room.floor_height + SLIVER
}

/// A box's own but for a fireplace's, whose overmantel is over it.
pub(crate) fn drawn_top(blocker: &ShipBlocker) -> f64 {
    if blocker.name == FurnitureKind::Fireplace.name() {
        blocker.bottom + OVERMANTEL
    } else {
        blocker.top
    }
}

/// `ceiling` from what `roofing` found, no lookups: RoomSpace asks it millions of times.
pub(crate) fn ceiling_among(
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

/// ShipSpace.on_side.
pub(crate) fn on_side(room: &ShipRoom, side: usize, along: f64, depth: f64) -> Vec2 {
    let line = line_of(room, side);
    let point = if side.is_multiple_of(2) {
        Vec2::new(along, line)
    } else {
        Vec2::new(line, along)
    };
    point - OUTWARD[side] * depth
}

pub(crate) fn line_of(room: &ShipRoom, side: usize) -> f64 {
    let area = room.area;
    match side {
        0 => area.position.y,
        1 => area.end().x,
        2 => area.end().y,
        _ => area.position.x,
    }
}

/// From and to along a side, then across it.
fn spans(area: Rect2, along_x: bool) -> [(f64, f64); 2] {
    let x = (area.position.x, area.end().x);
    let z = (area.position.y, area.end().y);
    if along_x {
        [x, z]
    } else {
        [z, x]
    }
}

/// Just in and just out of a room, at the middle of a gap in its side.
fn both_sides(of: &ShipRoom, side: usize, gap: (f64, f64)) -> (Vec2, Vec2) {
    let middle = (gap.0 + gap.1) * 0.5;
    (
        on_side(of, side, middle, PAST),
        on_side(of, side, middle, -PAST),
    )
}

/// In plan, a hair off its edge not in it.
pub(crate) fn stands_in(area: Rect2, blocker: &ShipBlocker) -> bool {
    if blocker.shape == BlockerShape::Box {
        return area.grow(-SLIVER).intersects(blocker.area, false);
    }
    let nearest = blocker.centre.clamp(area.position, area.end());
    nearest.distance_to(blocker.centre) < blocker.radius
}

/// Where a floor is asked for under all of `area`.
pub(crate) fn corners_and_middle(area: Rect2) -> [Vec2; 5] {
    [
        area.position,
        area.end(),
        area.get_center(),
        Vec2::new(area.position.x, area.end().y),
        Vec2::new(area.end().x, area.position.y),
    ]
}

pub(crate) fn plan_of(blocker: &ShipBlocker) -> Rect2 {
    if blocker.shape == BlockerShape::Box {
        return blocker.area;
    }
    Rect2::new(
        blocker.centre - Vec2::new(blocker.radius, blocker.radius),
        Vec2::new(blocker.radius * 2.0, blocker.radius * 2.0),
    )
}

/// Wider than any of her doorways, and a step's height: cells so open to each other are one room.
const WIDE_OPEN: f64 = 1.6;
const ONE_STEP: f64 = 0.35;

/// Whether `gap` parts two cells of one room: of one name, or of names that differ in whereabouts.
pub(crate) fn one_room(a: &ShipRoom, b: &ShipRoom, gap: (f64, f64)) -> bool {
    let step = (a.floor_height - b.floor_height).abs();
    let wide = gap.1 - gap.0 > WIDE_OPEN;
    (a.name == b.name && step < 0.05)
        || (wide
            && step < ONE_STEP
            && room_kinds::plain_name(&a.name) == room_kinds::plain_name(&b.name))
}

/// Her rooms whole: the pieces of one name open to each other, largest first.
pub(crate) fn whole_rooms(layout: &ShipLayout, walls: &mut RoomWalls) -> Vec<Vec<usize>> {
    let rooms = &layout.rooms;
    let mut whole_of: Vec<usize> = (0..rooms.len()).collect();
    for (index, room) in rooms.iter().enumerate() {
        for side in 0..4 {
            for gap in walls.gaps(index, side) {
                let beyond = walls.beyond(index, side, gap);
                if beyond < 0 {
                    continue;
                }
                if one_room(room, &rooms[beyond as usize], gap) {
                    let (a, b) = (
                        root(&mut whole_of, index),
                        root(&mut whole_of, beyond as usize),
                    );
                    whole_of[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let mut whole: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..rooms.len() {
        let at = root(&mut whole_of, index);
        whole.entry(at).or_default().push(index);
    }
    whole
        .into_values()
        .map(|mut room| {
            room.sort_by(|&a, &b| {
                rooms[b]
                    .area
                    .get_area()
                    .total_cmp(&rooms[a].area.get_area())
                    .then(a.cmp(&b))
            });
            room
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(from: f64, to: f64, half: f64) -> Stretch {
        Stretch { from, to, half }
    }

    #[test]
    fn a_stub_inside_a_wall_and_a_notch_in_it_leave_its_face() {
        let side = [
            wall(-18.0, -6.15, 0.1),
            wall(-6.25, -6.0, 0.03),
            wall(-6.16, 4.79, 0.1),
            wall(4.66, 4.97, 0.03),
            wall(4.84, 17.0, 0.1),
        ];
        assert_eq!(stretches(&side), [wall(-18.0, 17.0, 0.1)]);
    }

    #[test]
    fn a_wall_that_steps_is_a_run_for_each_face_and_a_post_is_none() {
        let side = [
            wall(0.0, 3.0, 0.03),
            wall(1.0, 1.2, 0.1),
            wall(3.0, 5.0, 0.1),
            wall(6.0, 7.0, 0.1),
        ];
        let faces = [
            wall(0.0, 3.0, 0.03),
            wall(3.0, 5.0, 0.1),
            wall(6.0, 7.0, 0.1),
        ];
        assert_eq!(stretches(&side), faces);
    }
}
