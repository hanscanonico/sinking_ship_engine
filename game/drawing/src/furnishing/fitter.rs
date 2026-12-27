//! One room's pieces found their places against its walls, its doors and lanes kept clear.

use super::grid::Grid;
use super::plans::{
    Group, Seat, Spec, BAR_COUNTER, BAR_LONG, BASIN, BATHTUB, BUNK, CLOSET, DORMITORY_AISLE,
    GROUP_REACH, GROUP_STEP, HALL_REACH, HALL_SEATS, HALL_TO_A_SEAT, ISLAND_ENDS, ISLAND_LONG,
    ISLAND_PITCH, ISLAND_ROOM, ISLAND_ROWS, MACHINES, MACHINES_OF_EACH, OFF_A_JOIN, RACK, RANGE,
    RANGE_BAY,
};
use super::text::{as_written, top_written};
use super::{
    one_room, Body, CELL, HEADROOM, MESS_DEPTH, MESS_LENGTHS, PARTITION, PARTITION_DEEP,
    SHORT_FRONT, STEP, TABLE_HEIGHT,
};
use crate::furniture_kind::{FurnitureKind, OVERMANTEL};
use crate::room_furniture::ON_FLOOR;
use crate::room_walls::{RoomWalls, Wall};
use crate::stair_steps::UNDER_A_FLOOR;
use crate::wall_dresser::Pane;
use crate::{room_walls, stair_steps};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Past a doorway's jambs either side, kept clear a lane deep into the room.
const DOOR_SIDE: f64 = 0.1;

/// More than her data's rounding moves a piece (`number`), kept off what must stay free.
const AS_WRITTEN: f64 = 0.001;

/// Past a doorway's jambs grown by `Body::walker`.
const OPENING_IN: f64 = 0.5;

/// A body's middle this near a piece's front can use it.
const IN_REACH: f64 = 0.5;

const KNEES: f64 = 0.1;

/// As thick as most of her own walls.
const PARTITION_THICK: f64 = 0.06;

const PARTITION_HIGH: f64 = 1.8;

/// Between a WC's side and its partition.
const CUBICLE_SIDE: f64 = 0.15;

/// A WC with no cubicle stands well over room_check's CUBICLE off another.
const LONE_CLOSET: f64 = 0.7;

/// A piece placed, with what it keeps clear of the next.
pub(super) struct Placed {
    pub(super) blocker: ShipBlocker,
    pub(super) apart: f64,
    /// Its front a body wide, where no later piece may stand.
    lane: Option<Rect2>,
}

/// Where along a wall a piece may stand, and the lane before it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    area: Rect2,
    lane: Rect2,
    wall: Wall,
    from: f64,
}

impl Spot {
    /// The front room_check asks clear of walls, a hair wider: `RoomWalls::clear` trims a sliver.
    fn checked(&self, spec: &Spec) -> Rect2 {
        let trim = room_walls::SLIVER - AS_WRITTEN;
        let (from, to) = (self.from + trim, self.from + spec.long - trim);
        let far = spec.deep + SHORT_FRONT + AS_WRITTEN;
        self.wall.rect(from, to, spec.deep - AS_WRITTEN, far)
    }
}

/// A doorway's lane into a room, and as much of it as a piece across from it keeps clear.
pub(super) struct Way {
    side: usize,
    /// Into another room or out, not on into more of its own.
    door: bool,
    lane: Rect2,
    facing: Rect2,
    /// Just inside it: where a body stands to use a piece across from it.
    threshold: Vec2,
}

impl Way {
    fn faced(&self, spec: &Spec, spot: &Spot) -> bool {
        spec.faces_door && self.door && spot.wall.side == (self.side + 2) % 4
    }
}

/// One room's pieces found a place one by one, each against a wall, its doors and lanes kept.
pub(super) struct Fitter<'a> {
    pub(super) layout: &'a Arc<ShipLayout>,
    pub(super) room: &'a ShipRoom,
    /// Of its room in her layout.
    pub(super) index: usize,
    pub(super) body: Body,
    runs: Vec<Wall>,
    pub(super) ways: Vec<Way>,
    /// Where its doors' leaves lie open, and before its wall bars.
    doors: Vec<Rect2>,
    /// Seats' spawns on its floor, and its neighbours' bonus spots.
    spots: Vec<Vec2>,
    /// Its own bonus spots, which a piece moves aside, by their index in her layout.
    pub(super) bonuses: Vec<(usize, Vec2)>,
    /// Her stairs up from its floor or down through it.
    pub(super) stairs: Vec<Rect2>,
    /// Her props on its floor: a saloon's tables and chairs.
    props: Vec<Rect2>,
    /// Where a body comes in, spawns or steps off a stair, its ways first.
    pub(super) seeds: Vec<Vec2>,
    pub(super) grid: Grid,
    pub(super) placed: Vec<Placed>,
    /// What stands in its hall's other cells.
    pub(super) beside: Vec<Rect2>,
}

impl<'a> Fitter<'a> {
    pub(super) fn new(
        layout: &'a Arc<ShipLayout>,
        walls: &mut RoomWalls,
        index: usize,
        body: Body,
        leaves: &[(Rect2, f64)],
    ) -> Fitter<'a> {
        let room = &layout.rooms[index];
        let longest_first = |a: &Wall, b: &Wall| {
            b.length()
                .total_cmp(&a.length())
                .then(a.side.cmp(&b.side))
                .then(a.from.total_cmp(&b.from))
        };
        let mut runs = walls.of(index);
        let faces = solid_faces(layout, walls, index, &runs);
        runs.extend(faces);
        let mut runs = flush(runs);
        runs.sort_by(longest_first);
        let mut ways = Vec::new();
        let mut seeds = Vec::new();
        for side in 0..4 {
            let gaps = walls.gaps(index, side).into_iter();
            let parts: Vec<_> = gaps
                .flat_map(|gap| walls.passable(index, side, gap))
                .collect();
            for gap in parts {
                let a = room_walls::on_side(room, side, gap.0 - DOOR_SIDE, 0.0);
                let b = room_walls::on_side(room, side, gap.1 + DOOR_SIDE, body.lane);
                let short = room_walls::on_side(room, side, gap.1 + DOOR_SIDE, SHORT_FRONT);
                let middle = (gap.0 + gap.1) * 0.5;
                let beyond = walls.beyond(index, side, gap);
                let more = usize::try_from(beyond)
                    .is_ok_and(|beyond| one_room(room, &layout.rooms[beyond], gap));
                ways.push(Way {
                    side,
                    door: !more,
                    lane: span(a, b),
                    facing: span(a, short),
                    threshold: room_walls::on_side(room, side, middle, CELL * 0.5),
                });
                seeds.push(room_walls::on_side(room, side, middle, OPENING_IN));
            }
        }
        let doors: Vec<Rect2> = leaves
            .iter()
            .filter(|(leaf, sill)| {
                (sill - room.floor_height).abs() < 0.05 && leaf.intersects(room.area, false)
            })
            .map(|&(leaf, _)| leaf)
            .collect();
        let on_floor = |height: f64| (height - room.floor_height).abs() < 1.0;
        let spawns = layout.spawns.iter().filter(|spawn| on_floor(spawn.y));
        let plan = |at: &sim::vec3::Vec3| Vec2::new(at.x, at.z);
        let near = |at: &Vec2| room.area.grow(body.radius).has_point(*at);
        let about: Vec<(usize, Vec2)> = layout
            .bonus_spots
            .iter()
            .enumerate()
            .filter(|(_, spot)| on_floor(spot.point.y))
            .map(|(index, spot)| (index, plan(&spot.point)))
            .filter(|(_, at)| near(at))
            .collect();
        let own = |at: &Vec2| room.area.has_point(*at);
        let held = about.iter().filter(|(_, at)| !own(at));
        let spots: Vec<Vec2> = spawns
            .map(plan)
            .filter(near)
            .chain(held.map(|&(_, at)| at))
            .collect();
        let bonuses: Vec<(usize, Vec2)> = about.into_iter().filter(|(_, at)| own(at)).collect();
        seeds.extend(spots.iter().copied().filter(|&at| room.area.has_point(at)));
        let stairs = stairs_on(layout, room, body);
        seeds.extend(stairs.iter().flat_map(|stair| stair.ends.iter().copied()));
        let stairs: Vec<Rect2> = stairs.into_iter().map(|stair| stair.area).collect();
        let floor = (room.area, room.floor_height);
        let grid = Grid::new(layout, walls, floor, body, &stairs, &seeds);
        let standing = layout.props.iter().filter(|prop| on_floor(prop.pos.y));
        let props = standing
            .map(|prop| {
                let half = prop.half + Vec2::new(prop.radius, prop.radius);
                Rect2::new(plan(&prop.pos) - half, half * 2.0)
            })
            .filter(|prop| prop.intersects(room.area, false))
            .collect();
        Fitter {
            layout,
            room,
            index,
            body,
            runs,
            ways,
            doors,
            spots,
            bonuses,
            stairs,
            props,
            seeds,
            grid,
            placed: Vec::new(),
            beside: Vec::new(),
        }
    }

    fn standing(&self) -> impl Iterator<Item = Rect2> + '_ {
        let placed = self.placed.iter().map(|piece| piece.blocker.area);
        placed.chain(self.beside.iter().copied())
    }

    /// Where each of its bonuses lies with its pieces and `more` standing; None with no floor left.
    pub(super) fn settled(&self, more: &[Rect2]) -> Option<Vec<(usize, Vec2)>> {
        let pieces: Vec<Rect2> = self.standing().chain(more.iter().copied()).collect();
        let covers = |at: Vec2, by: f64| pieces.iter().any(|piece| piece.grow(by).has_point(at));
        let radius = self.body.radius;
        if !self.bonuses.iter().any(|&(_, at)| covers(at, radius)) {
            return Some(self.bonuses.clone());
        }
        let walker = self.body.walker;
        let grown: Vec<Rect2> = pieces.iter().map(|piece| piece.grow(walker)).collect();
        let regions = self.grid.reach(&grown);
        let thresholds = self.ways.iter().map(|way| self.grid.cell(way.threshold));
        let reached: BTreeSet<usize> = thresholds
            .chain(self.grid.cells.iter().copied())
            .flatten()
            .map(|cell| regions[cell])
            .collect();
        let columns = self.grid.columns;
        let free: Vec<Vec2> = (0..regions.len())
            .filter(|&cell| regions[cell] != usize::MAX && reached.contains(&regions[cell]))
            .map(|cell| self.grid.middle(cell % columns, cell / columns))
            .filter(|&at| self.room.area.has_point(at) && !covers(at, radius + AS_WRITTEN))
            .collect();
        let nearest = |to: Vec2| {
            let by = |a: &Vec2, b: &Vec2| {
                a.distance_squared_to(to)
                    .total_cmp(&b.distance_squared_to(to))
            };
            let at = free.iter().copied().min_by(by)?;
            Some(Vec2::new(as_written(at.x), as_written(at.y)))
        };
        self.bonuses
            .iter()
            .map(|&(index, at)| {
                let at = if covers(at, radius) { nearest(at)? } else { at };
                Some((index, at))
            })
            .collect()
    }

    /// A bath, the longest that leaves a basin a place, else the longest; with its basin.
    pub(super) fn bathroom(&mut self, walls: &mut RoomWalls) -> bool {
        let tight = Spec {
            faces_door: true,
            ..BATHTUB
        };
        let mut alone = None;
        for spec in std::iter::once(BATHTUB).chain(tight.cuts()) {
            let Some(spot) = self.find(walls, &spec) else {
                continue;
            };
            self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
            if self.place_up_to(walls, BASIN) == 1 {
                return true;
            }
            alone = alone.or(Some((spec, spot)));
            self.placed.pop();
        }
        let Some((spec, spot)) = alone else {
            return false;
        };
        self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
        true
    }

    /// Ranges standing free along a galley wide enough to walk round them, in rows across it.
    pub(super) fn islands(&mut self, walls: &mut RoomWalls) {
        let area = self.room.area;
        let wide = area.size.x.min(area.size.y);
        if wide < ISLAND_ROOM {
            return;
        }
        let along_x = area.size.x >= area.size.y;
        let (low, high, across) = if along_x {
            (area.position.x, area.end().x, area.get_center().y)
        } else {
            (area.position.y, area.end().y, area.get_center().x)
        };
        let bays =
            RANGE_BAY * ((high - low - ISLAND_ENDS * 2.0).min(ISLAND_LONG) / RANGE_BAY).floor();
        let (low, high) = (low + ISLAND_ENDS, high - ISLAND_ENDS);
        let side = if along_x { 0 } else { 3 };
        let floor = self.room.floor_height;
        let runs = std::mem::take(&mut self.runs);
        let room = runs.first().map_or(0, |run| run.room);
        let rows = (((wide - ISLAND_ENDS) / ISLAND_PITCH) as usize).clamp(1, ISLAND_ROWS);
        for row in 0..rows {
            let off = (row as f64 - (rows - 1) as f64 * 0.5) * ISLAND_PITCH;
            let line = across + off - RANGE.deep * 0.5;
            let mut long = bays;
            while long >= RANGE.long - AS_WRITTEN {
                let spec = Spec { long, ..RANGE };
                let centred = ((low + high - long) * 0.5, (low + high + long) * 0.5);
                self.runs = [centred, (low, high)]
                    .into_iter()
                    .map(|(from, to)| Wall {
                        room,
                        floor,
                        side,
                        from,
                        to,
                        half: 0.0,
                        line,
                    })
                    .collect();
                if let Some(spot) = self.find(walls, &spec) {
                    self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
                    break;
                }
                long -= RANGE_BAY;
            }
        }
        self.runs = runs;
    }

    /// A mast or a pillar standing in a piece's front, by the square round it.
    fn masted(&self, lane: Rect2) -> bool {
        let floor = self.room.floor_height;
        self.layout.blockers.iter().any(|round| {
            round.shape != BlockerShape::Box
                && round.bottom < floor + self.body.head
                && round.top > floor + self.body.shin
                && Rect2::new(round.centre, Vec2::ZERO)
                    .grow(round.radius)
                    .intersects(lane, false)
        })
    }

    pub(super) fn hall_seats(&self) -> usize {
        ((self.room.area.get_area() / HALL_TO_A_SEAT) as usize).min(HALL_SEATS)
    }

    pub(super) fn machines(&mut self, walls: &mut RoomWalls) {
        for _ in 0..MACHINES_OF_EACH {
            for spec in MACHINES {
                if self.place_up_to(walls, spec) == 1 && self.runs.len() > 1 {
                    self.runs.swap(0, 1);
                }
            }
        }
    }

    pub(super) fn place_up_to(&mut self, walls: &mut RoomWalls, spec: Spec) -> usize {
        for count in 0..spec.most {
            // A desk nobody can sit at is left out.
            let Some(spot) = self.find_where(walls, &spec, spec.seat.is_some()) else {
                return count;
            };
            let seat = spec
                .seat
                .and_then(|seat| Some((seat, self.seat(walls, &spot, &spec, seat)?)));
            self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
            if let Some((seat, area)) = seat {
                self.place(seat.kind, area, seat.high, STEP, None);
            }
        }
        spec.most
    }

    /// Where a seat stands before a piece at `desk`, her ways and her other pieces left be.
    pub(super) fn seat(
        &mut self,
        walls: &mut RoomWalls,
        desk: &Spot,
        spec: &Spec,
        seat: Seat,
    ) -> Option<Rect2> {
        let middle = desk.from + spec.long * 0.5;
        let (low, high) = (middle - seat.wide * 0.5, middle + seat.wide * 0.5);
        let near = spec.deep + seat.off;
        let far = near + seat.deep;
        let area = desk.wall.rect(low, high, near, far);
        let beyond = desk.wall.rect(low, high, far, far + seat.clear);
        let room = self.room.area.grow(room_walls::SLIVER);
        let floor = self.room.floor_height;
        let kept = self.bare(walls, area, STEP, false)
            && (seat.clear == 0.0
                || room.encloses(beyond)
                    && walls.clear(beyond, floor + self.body.shin, floor + self.body.head))
            && self.leaves_ways(&[desk.area, area]);
        kept.then_some(area)
    }

    /// Whether an area is bare floor; to a hall's piece, where its cells meet is no way through it.
    fn bare(&self, walls: &mut RoomWalls, area: Rect2, apart: f64, hall: bool) -> bool {
        let floor = self.room.floor_height;
        let mut ways = self.ways.iter().filter(|way| way.door || !hall);
        let hair = area.grow(AS_WRITTEN);
        let round = area.grow(self.body.radius);
        let taken = |other: &Placed| {
            let front = other
                .lane
                .map(|lane| near_of(other.blocker.area, lane, SHORT_FRONT));
            other.blocker.area.grow(apart).intersects(area, false)
                || front
                    .is_some_and(|front| front.grow(-room_walls::SLIVER).intersects(area, false))
        };
        let crosses = |other: &Rect2| other.intersects(area, false);
        self.room.area.encloses(area)
            && !ways.any(|way| way.lane.intersects(hair, false))
            && !self.doors.iter().any(|door| door.intersects(hair, false))
            && !self.spots.iter().any(|&at| round.has_point(at))
            && !self.placed.iter().any(taken)
            && !self.stairs.iter().any(crosses)
            && !self.props.iter().any(crosses)
            && walls.clear(area, floor, floor + HEADROOM)
            && floored(self.layout, area, floor)
    }

    /// Whether its ways still lead through and its bonuses have a place, `pieces` standing too.
    fn leaves_ways(&self, pieces: &[Rect2]) -> bool {
        let walker = self.body.walker;
        let standing = self.standing().chain(pieces.iter().copied());
        let grown: Vec<Rect2> = standing.map(|at| at.grow(walker)).collect();
        self.grid.keeps_ways(&grown, &[], &self.stood_at()) && self.settled(pieces).is_some()
    }

    /// Where a body stands to use each of its pieces; a barman's lane is too narrow for the grid.
    fn stood_at(&self) -> Vec<Rect2> {
        let bar = FurnitureKind::BarCounter.name();
        let counters = self.placed.iter().filter(|other| other.blocker.name == bar);
        let counters: Vec<Rect2> = counters.map(|other| other.blocker.area).collect();
        let lanes = self.placed.iter().filter_map(|other| other.lane);
        lanes
            .map(|lane| lane.grow(IN_REACH))
            .filter(|lane| !counters.iter().any(|bar| bar.intersects(*lane, false)))
            .collect()
    }

    /// A rack of bottles and its counter, the longest pair that leaves its ways: whether one stands.
    pub(super) fn bar(&mut self, walls: &mut RoomWalls) -> bool {
        BAR_LONG.into_iter().any(|long| {
            let counter = Seat {
                wide: long,
                ..BAR_COUNTER
            };
            self.place_up_to(walls, Spec { long, ..RACK }.seated(counter)) == 1
        })
    }

    /// Bunks standing free in rows, in pairs back to back, then singly, clear of `others`.
    pub(super) fn rows(&mut self, walls: &mut RoomWalls, most: usize, others: &[Rect2]) {
        let area = self.room.area;
        let steps = |long: f64| (long / CELL) as usize;
        let mut left = most;
        for (abreast, along_x) in [(2, false), (2, true), (1, false), (1, true)] {
            let (size, beside) = if along_x {
                (Vec2::new(BUNK.long, BUNK.deep), Vec2::new(0.0, BUNK.deep))
            } else {
                (Vec2::new(BUNK.deep, BUNK.long), Vec2::new(BUNK.deep, 0.0))
            };
            for row in 0..steps(area.size.y) {
                for column in 0..steps(area.size.x) {
                    let at = area.position + Vec2::new(column as f64, row as f64) * CELL;
                    let bunks: Vec<Rect2> = (0..abreast)
                        .map(|nth| Rect2::new(at + beside * nth as f64, size))
                        .collect();
                    if abreast > left || !self.stand_free(walls, &bunks, others) {
                        continue;
                    }
                    for bunk in bunks {
                        self.place(BUNK.kind, bunk, BUNK.high, DORMITORY_AISLE, None);
                    }
                    left -= abreast;
                }
            }
        }
    }

    /// Whether bunks side by side have an aisle all round them, so none shuts a way.
    fn stand_free(&self, walls: &mut RoomWalls, bunks: &[Rect2], others: &[Rect2]) -> bool {
        let floor = self.room.floor_height;
        let whole = bunks.iter().fold(bunks[0], |all, &bunk| all.merge(bunk));
        let round = whole.grow(DORMITORY_AISLE);
        let meets = |other: &Rect2| other.intersects(round, false);
        let mut lanes = self.ways.iter().filter(|way| way.door).map(|way| way.lane);
        self.room.area.grow(-OFF_A_JOIN).encloses(whole)
            && !lanes.any(|lane| lane.intersects(whole, false))
            && !self.doors.iter().any(|door| door.intersects(whole, false))
            && !(self.spots.iter()).any(|&at| whole.grow(self.body.radius).has_point(at))
            && !self.placed.iter().any(|other| meets(&other.blocker.area))
            && !others.iter().chain(&self.stairs).any(meets)
            && walls.clear(round, floor, floor + HEADROOM)
            && floored(self.layout, whole, floor)
            && self.settled(bunks).is_some()
    }

    /// Tables standing free, spaced along its length, seats round each: how many stand.
    pub(super) fn groups(&mut self, walls: &mut RoomWalls, group: Group, count: usize) -> usize {
        let area = self.room.area;
        let middle = area.get_center();
        (0..count)
            .filter(|&nth| {
                let share = (nth as f64 + 0.5) / count as f64;
                let near = if area.size.x >= area.size.y {
                    Vec2::new(area.position.x + area.size.x * share, middle.y)
                } else {
                    Vec2::new(middle.x, area.position.y + area.size.y * share)
                };
                self.group(walls, &group, near)
            })
            .count()
    }

    /// A table and its seats as near a place as they stand clear of all else.
    pub(super) fn group(&mut self, walls: &mut RoomWalls, group: &Group, near: Vec2) -> bool {
        let hall = group.off_pieces > 0.0;
        let steps = (GROUP_REACH / GROUP_STEP) as i32;
        let mut offs: Vec<Vec2> = (-steps..=steps)
            .flat_map(|x| (-steps..=steps).map(move |z| Vec2::new(x as f64, z as f64) * GROUP_STEP))
            .collect();
        offs.sort_by(|a, b| {
            let (from_a, from_b) = (a.length_squared(), b.length_squared());
            from_a
                .total_cmp(&from_b)
                .then(a.x.total_cmp(&b.x))
                .then(a.y.total_cmp(&b.y))
        });
        let ways = group.ways(self.room.area.size.x >= self.room.area.size.y);
        for off in offs {
            for &way in &ways {
                let laid = group.laid(near + off, way);
                let apart = group.table.apart;
                if !laid.iter().all(|&area| self.bare(walls, area, apart, hall))
                    || !self.stands_off(walls, group, &laid)
                    || !self.leaves_ways(&laid)
                {
                    continue;
                }
                self.place(group.table.kind, laid[0], group.table.high, apart, None);
                for &seat in &laid[1..] {
                    self.place(group.seat.kind, seat, group.seat.high, STEP, None);
                }
                return true;
            }
        }
        false
    }

    /// Whether all of a group keeps as far off her own pieces and her walls as it is to.
    fn stands_off(&self, walls: &mut RoomWalls, group: &Group, laid: &[Rect2]) -> bool {
        let floor = self.room.floor_height;
        let whole = laid.iter().fold(laid[0], |all, &area| all.merge(area));
        let tall = |blocker: &ShipBlocker| blocker.top > floor + HEADROOM - room_walls::SLIVER;
        let low = |blocker: &ShipBlocker| !tall(blocker);
        let (near, round) = (whole.grow(group.off_pieces), whole.grow(group.off_walls));
        let beside = |other: &Rect2| other.intersects(near, false);
        let to = floor + HEADROOM;
        (group.off_pieces == 0.0
            || (!self.props.iter().chain(&self.beside).any(beside)
                && walls.clear_but(near, floor, to, &tall)))
            && (group.off_walls == 0.0 || walls.clear_but(round, floor, to, &low))
    }

    /// A piece on the nearest wall to `at` with room for it there, clear of its windows.
    pub(super) fn stand_by(
        &mut self,
        walls: &mut RoomWalls,
        panes: &[Pane],
        spec: &Spec,
        at: Vec2,
    ) -> bool {
        let floor = self.room.floor_height;
        let fireplace = spec.kind == FurnitureKind::Fireplace;
        let tall = if fireplace { OVERMANTEL } else { spec.high };
        let steps = (HALL_REACH / STEP) as i32;
        let mut spots: Vec<Spot> = Vec::new();
        for wall in self.runs.clone() {
            let middle = if wall.along_x() { at.x } else { at.y };
            let first = middle - spec.long * 0.5;
            let spot = |step: i32| self.spot(wall, first + f64::from(step) * STEP, spec);
            let fits = |spot: &Spot| {
                spot.from >= wall.from && spot.from + spec.long <= wall.to + room_walls::SLIVER
            };
            spots.extend((-steps..=steps).map(spot).filter(fits));
        }
        let off = |spot: &Spot| spot.area.get_center().distance_to(at);
        spots.retain(|spot| off(spot) < HALL_REACH);
        spots.sort_by(|a, b| off(a).total_cmp(&off(b)));
        let glazed = |spot: &Spot| {
            let middle = spot.from + spec.long * 0.5;
            panes.iter().any(|pane| {
                (pane.room, pane.side) == (self.index, spot.wall.side)
                    && (pane.along - middle).abs() < (pane.wide + spec.long) * 0.5 + STEP
                    && pane.centre.y - pane.high * 0.5 < floor + tall
            })
        };
        spots.retain(|spot| !glazed(spot));
        for spot in spots {
            let headed = !fireplace || {
                let middle = spot.area.get_center();
                walls.deckhead(self.room, middle.x, middle.y) > floor + OVERMANTEL
                    && walls.clear(spot.area, floor, floor + OVERMANTEL)
            };
            if headed && self.room_at(walls, &spot, spec) {
                let seat = spec
                    .seat
                    .map(|seat| (seat, self.seat(walls, &spot, spec, seat)));
                if matches!(seat, Some((_, None))) {
                    continue;
                }
                self.place(spec.kind, spot.area, spec.high, spec.apart, Some(spot.lane));
                if let Some((seat, Some(area))) = seat {
                    self.place(seat.kind, area, seat.high, STEP, None);
                }
                return true;
            }
        }
        false
    }

    /// WCs each in a cubicle of its own, or where none fits, one standing well off the rest.
    pub(super) fn closets(&mut self, walls: &mut RoomWalls, most: usize) -> usize {
        let side = PARTITION_THICK + CUBICLE_SIDE;
        let long = CLOSET.long + side * 2.0;
        let lone = Spec {
            most: 1,
            ..CLOSET.apart(LONE_CLOSET)
        };
        let tight = Spec {
            front: Some(SHORT_FRONT),
            faces_door: true,
            ..lone
        };
        'closets: for count in 0..most {
            for deep in PARTITION_DEEP {
                let cubicle = Spec::new(FurnitureKind::WaterCloset, long, deep, 0.0, 1).apart(0.0);
                let Some(Spot { wall, from, .. }) = self.find(walls, &cubicle) else {
                    continue;
                };
                let to = from + long;
                let lane = wall.rect(from, to, CLOSET.deep, deep + self.body.lane);
                let closet = wall.rect(from + side, to - side, 0.0, CLOSET.deep);
                self.place(CLOSET.kind, closet, CLOSET.high, STEP, Some(lane));
                for (a, b) in [(from, from + PARTITION_THICK), (to - PARTITION_THICK, to)] {
                    let partition = wall.rect(a, b, 0.0, deep);
                    self.place_named(PARTITION, partition, PARTITION_HIGH, 0.0, None);
                }
                continue 'closets;
            }
            if self.place_up_to(walls, lone) == 0 && self.place_up_to(walls, tight) == 0 {
                return count;
            }
        }
        most
    }

    /// Mess tables as long as its walls allow, an aisle apart; a bench down each side is the table's.
    pub(super) fn messes(&mut self, walls: &mut RoomWalls) {
        let aisle = self.body.lane;
        'tables: loop {
            for long in MESS_LENGTHS {
                let table = Spec::new(FurnitureKind::MessTable, long, MESS_DEPTH, TABLE_HEIGHT, 1);
                let Some(spot) = self.find(walls, &table.apart(aisle)) else {
                    continue;
                };
                let area = spot.wall.rect(spot.from, spot.from + long, 0.0, MESS_DEPTH);
                self.place(
                    FurnitureKind::MessTable,
                    area,
                    TABLE_HEIGHT,
                    aisle,
                    Some(spot.lane),
                );
                continue 'tables;
            }
            return;
        }
    }

    fn place(
        &mut self,
        kind: FurnitureKind,
        area: Rect2,
        high: f64,
        apart: f64,
        lane: Option<Rect2>,
    ) {
        self.place_named(kind.name(), area, high, apart, lane);
    }

    fn place_named(&mut self, name: &str, area: Rect2, high: f64, apart: f64, lane: Option<Rect2>) {
        let bottom = as_written(self.room.floor_height);
        let blocker = ShipBlocker {
            shape: BlockerShape::Box,
            area: Rect2::from_xywh(
                as_written(area.position.x),
                as_written(area.position.y),
                as_written(area.size.x),
                as_written(area.size.y),
            ),
            bottom,
            top: top_written(bottom, high),
            name: name.to_owned(),
            loose: FurnitureKind::named(name).is_some_and(FurnitureKind::loose),
            ..ShipBlocker::default()
        };
        self.placed.push(Placed {
            blocker,
            apart,
            lane,
        });
    }

    fn find(&mut self, walls: &mut RoomWalls, spec: &Spec) -> Option<Spot> {
        self.find_where(walls, spec, false)
    }

    /// The first place along its walls a piece may stand; `seated`, with a chair before it.
    fn find_where(&mut self, walls: &mut RoomWalls, spec: &Spec, seated: bool) -> Option<Spot> {
        let runs = self.runs.clone();
        for wall in runs {
            let mut from = wall.from;
            while from + spec.long <= wall.to + room_walls::SLIVER {
                let spot = self.spot(wall, from, spec);
                let sat = |fitter: &mut Self, walls: &mut RoomWalls| {
                    spec.seat
                        .is_some_and(|seat| fitter.seat(walls, &spot, spec, seat).is_some())
                };
                if self.room_at(walls, &spot, spec) && (!seated || sat(self, walls)) {
                    return Some(spot);
                }
                from += STEP;
            }
        }
        None
    }

    fn spot(&self, wall: Wall, from: f64, spec: &Spec) -> Spot {
        let to = from + spec.long;
        let lane = spec.deep + spec.front.unwrap_or(self.body.lane);
        Spot {
            area: wall.rect(from, to, 0.0, spec.deep),
            lane: wall.rect(from, to, spec.deep, lane),
            wall,
            from,
        }
    }

    fn room_at(&mut self, walls: &mut RoomWalls, spot: &Spot, spec: &Spec) -> bool {
        let Spot { area, lane, .. } = *spot;
        let (high, apart) = (spec.high, spec.apart);
        let room = self.room.area.grow(room_walls::SLIVER);
        let floor = self.room.floor_height;
        let inner = area.grow(-room_walls::SLIVER);
        let ahead = lane.grow(-room_walls::SLIVER);
        if !room.encloses(area)
            || !room.encloses(lane)
            || self.ways.iter().any(|way| {
                let kept = if way.faced(spec, spot) {
                    way.facing
                } else {
                    way.lane
                };
                kept.intersects(area.grow(AS_WRITTEN), false)
            })
            || self
                .doors
                .iter()
                .any(|door| door.intersects(area.grow(AS_WRITTEN), false))
            || self
                .spots
                .iter()
                .any(|&at| area.grow(self.body.radius).has_point(at))
            || self
                .props
                .iter()
                .any(|prop| prop.intersects(area, false) || prop.intersects(ahead, false))
        {
            return false;
        }
        for other in &self.placed {
            let checked = AS_WRITTEN - room_walls::SLIVER;
            let their_lane = other
                .lane
                .is_some_and(|lane| lane.grow(checked).intersects(area, false));
            if their_lane
                || other
                    .blocker
                    .area
                    .grow(apart.max(other.apart))
                    .intersects(inner, false)
                || other.blocker.area.intersects(ahead, false)
            {
                return false;
            }
        }
        if !walls.clear(
            area.grow(room_walls::SLIVER - 0.001),
            floor,
            floor + HEADROOM.max(high),
        ) || !walls.clear(ahead, floor + self.body.shin, floor + self.body.head)
            || !walls.clear(spot.checked(spec), floor + KNEES, floor + self.body.head)
            || !floored(self.layout, area, floor)
            || self.masted(lane)
            || self
                .stairs
                .iter()
                .any(|stair| stair.intersects(area, false) || stair.intersects(ahead, false))
        {
            return false;
        }
        let walker = self.body.walker;
        let standing = self.standing().chain([area]);
        let grown: Vec<Rect2> = standing.map(|at| at.grow(walker)).collect();
        let faced: Vec<(usize, usize)> = self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| way.faced(spec, spot))
            .filter_map(|(seed, way)| Some((seed, self.grid.open_cell(way.threshold)?)))
            .collect();
        let mut stood = self.stood_at();
        stood.push(lane.grow(IN_REACH));
        self.grid.keeps_ways(&grown, &faced, &stood) && self.settled(&[area]).is_some()
    }
}

/// Runs end to end along one side as one run, at the face of the prouder: a hand's breadth at most.
pub(super) fn flush(mut runs: Vec<Wall>) -> Vec<Wall> {
    const PROUD: f64 = 0.1;
    runs.sort_by(|a, b| a.side.cmp(&b.side).then(a.from.total_cmp(&b.from)));
    let mut whole: Vec<Wall> = Vec::new();
    for run in runs {
        match whole.last_mut() {
            Some(last)
                if last.side == run.side
                    && run.from - last.to < room_walls::SLIVER
                    && (last.half - run.half).abs() < PROUD =>
            {
                last.to = last.to.max(run.to);
                last.half = last.half.max(run.half);
            }
            _ => whole.push(run),
        }
    }
    whole
}

/// A trunk's or casing's upright face along a room's side: a wall to stand a piece against.
pub(super) fn solid_faces(
    layout: &ShipLayout,
    walls: &mut RoomWalls,
    index: usize,
    runs: &[Wall],
) -> Vec<Wall> {
    let room = &layout.rooms[index];
    let (area, floor) = (room.area, room.floor_height);
    let corner = runs.iter().map(|run| run.half).fold(0.03, f64::max);
    let mut faces = Vec::new();
    for found in walls.near(area.grow(room_walls::INSIDE_BY)) {
        let solid = &layout.blockers[found];
        let plan = solid.area;
        if solid.shape != BlockerShape::Box
            || room_walls::is_wall(solid)
            || solid.bottom > floor + 0.05
            || solid.top < floor + HEADROOM
        {
            continue;
        }
        for side in 0..4usize {
            let (line, into) = match side {
                0 => (area.position.y, plan.end().y - area.position.y),
                1 => (area.end().x, area.end().x - plan.position.x),
                2 => (area.end().y, area.end().y - plan.position.y),
                _ => (area.position.x, plan.end().x - area.position.x),
            };
            if into.abs() > room_walls::INSIDE_BY {
                continue;
            }
            let (low, high, from, to) = if side.is_multiple_of(2) {
                (area.position.x, area.end().x, plan.position.x, plan.end().x)
            } else {
                (area.position.y, area.end().y, plan.position.y, plan.end().y)
            };
            let (from, to) = (from.max(low + corner), to.min(high - corner));
            if to - from > room_walls::SLIVER {
                faces.push(Wall {
                    room: index,
                    floor,
                    side,
                    from,
                    to,
                    half: into.max(0.0),
                    line,
                });
            }
        }
    }
    faces
}

/// A stair a room's floor meets: its plan, shut to a walker, and where a body steps on or off it.
pub(super) struct Stair {
    area: Rect2,
    ends: Vec<Vec2>,
}

pub(super) fn stairs_on(layout: &ShipLayout, room: &ShipRoom, body: Body) -> Vec<Stair> {
    let floor = room.floor_height;
    let off = body.walker + CELL * 1.5;
    let near = room.area.grow(off);
    let stair = |ramp: &ShipRamp| {
        // A boiler room's ladder passes under four rooms: what of it is near this floor counts.
        let area = stair_steps::plan_between(ramp, floor - UNDER_A_FLOOR, floor + body.head)?;
        let meets = ramp.base() < floor + body.head
            && ramp.start_height.max(ramp.end_height) > floor - ON_FLOOR
            && area.intersects(near, false);
        if !meets {
            return None;
        }
        let (low, high, middle) = (ramp.area.position, ramp.area.end(), ramp.area.get_center());
        let ends = [(ramp.start_height, true), (ramp.end_height, false)]
            .into_iter()
            .filter(|(height, _)| (height - floor).abs() < ON_FLOOR)
            .map(|(_, start)| match (ramp.axis, start) {
                (RampAxis::X, true) => Vec2::new(low.x - off, middle.y),
                (RampAxis::X, false) => Vec2::new(high.x + off, middle.y),
                (RampAxis::Z, true) => Vec2::new(middle.x, low.y - off),
                (RampAxis::Z, false) => Vec2::new(middle.x, high.y + off),
            })
            .collect();
        Some(Stair { area, ends })
    };
    layout.ramps.iter().filter_map(stair).collect()
}

/// As much of a piece's lane as lies within `deep` of the piece.
pub(super) fn near_of(piece: Rect2, lane: Rect2, deep: f64) -> Rect2 {
    let reach = piece.grow(deep);
    let from = Vec2::new(
        lane.position.x.max(reach.position.x),
        lane.position.y.max(reach.position.y),
    );
    let to = Vec2::new(
        lane.end().x.min(reach.end().x),
        lane.end().y.min(reach.end().y),
    );
    span(from, to)
}

pub(super) fn span(a: Vec2, b: Vec2) -> Rect2 {
    Rect2::new(Vec2::new(a.x.min(b.x), a.y.min(b.y)), Vec2::ZERO)
        .expand(Vec2::new(a.x.max(b.x), a.y.max(b.y)))
}

/// Whether her floor at its height lies under all of an area.
pub(super) fn floored(layout: &ShipLayout, area: Rect2, floor: f64) -> bool {
    let mut covered = 0.0;
    for platform in &layout.platforms {
        if (platform.height - floor).abs() >= 0.05 || !platform.area.intersects(area, false) {
            continue;
        }
        let low = Vec2::new(
            area.position.x.max(platform.area.position.x),
            area.position.y.max(platform.area.position.y),
        );
        let high = Vec2::new(
            area.end().x.min(platform.area.end().x),
            area.end().y.min(platform.area.end().y),
        );
        covered += (high.x - low.x).max(0.0) * (high.y - low.y).max(0.0);
    }
    covered >= area.get_area() - 0.001
}
