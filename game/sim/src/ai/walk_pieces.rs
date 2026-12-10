//! The pieces a room's floor falls into for a body: a room is one zone only while a body could
//! walk its floor from any of its ways to any other (a boiler block across a stokehold cuts it in
//! two). Asked of Surfaces once, as the graph is built, before any crate or railing moves.

use crate::ai::bot_floor_way::BotFloorWay;
use crate::ai::walk_graph;
use crate::brawl_rules::BrawlRules;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::surfaces::ObstacleBody;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A room's grid: the side of its squares, its origin and width and depth in squares, and per square its piece — its zone, once the room is split — or -1.
#[derive(Clone, Debug)]
struct Grid {
    pub side: f64,
    pub origin: Vec2,
    pub width: i32,
    pub depth: i32,
    pub pieces: Vec<i32>,
}

/// A way into a room: a point and the way in from it, none (zero) off a flight's end.
#[derive(Clone, Debug)]
struct Way {
    pub from: Vec2,
    pub inward: Vec2,
}

impl Way {
    pub fn new(from: Vec2, inward: Vec2) -> Self {
        Way { from, inward }
    }
}

/// Each room's pieces: BotFloorWay's squares a snug body stands on, touching eight ways, never
/// across a corner. The piece its first way lands in keeps the room's index; each other piece a
/// way lands in is a zone after the rooms. Split over Cell, a room is read again over Fine.
pub struct WalkPieces {
    layout: Arc<ShipLayout>,
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
    radius: f64,
    lead: f64,
    /// The first zone after the rooms: the pieces' zones are numbered from it.
    first: i32,
    /// Per piece zone, from _first on, the room it is a piece of.
    rooms: Arc<Vec<i32>>,
    /// Per room split, its grid, in the rooms' order.
    grid_of: Arc<BTreeMap<i32, Grid>>,
}

impl WalkPieces {
    /// The side of a square a room's floor is first read over: BotFloorWay's.
    pub const CELL: f64 = BotFloorWay::CELL;

    /// The side of a square a room the first read splits is read over again.
    pub const FINE: f64 = BotFloorWay::CELL * 0.5;

    /// How far from a point its piece is looked for, when no body could stand at it: a body against a wall stands nearer it than a square's middle a body could stand on.
    pub const REACH: f64 = 0.75;

    /// What a square a body stands on stands on (Stands): a floor, or a stair's end.
    pub const ON_FLOOR: i32 = 1;

    pub const ON_STAIR: i32 = 2;

    /// The pieces of every room of a layout whose ways land in more than one.
    pub fn new(
        layout: Arc<ShipLayout>,
        surfaces: Shared<Surfaces>,
        rules: Arc<BrawlRules>,
    ) -> Self {
        let first = layout.rooms.len() as i32;
        let mut pieces = WalkPieces {
            radius: rules.body_radius * BotFloorWay::SNUG,
            lead: rules.body_radius * 2.0,
            first,
            rooms: Arc::default(),
            grid_of: Arc::default(),
            layout,
            surfaces,
            rules,
        };
        let ends = pieces.flight_ends();
        for room in 0..first {
            let ways = pieces.ways(room, &ends);
            if ways.len() < 2 {
                continue;
            }

            let coarse = pieces.read(room, Self::CELL);
            if pieces.landings(&coarse, &ways).len() < 2 {
                continue;
            }

            let mut fine = pieces.read(room, Self::FINE);
            let landed = pieces.landings(&fine, &ways);
            if landed.len() < 2 {
                continue;
            }

            // The piece of the first way keeps the room; each other piece a way lands in is a
            // zone of its own, in the order its first way comes; the rest are the room's.
            let mut zone_of: IndexMap<i32, i32> = IndexMap::new();
            for &piece in &landed {
                if zone_of.is_empty() {
                    zone_of.insert(piece, room);
                } else {
                    zone_of.insert(piece, first + pieces.rooms.len() as i32);
                    Arc::make_mut(&mut pieces.rooms).push(room);
                }
            }

            for square in fine.pieces.iter_mut() {
                if *square >= 0 {
                    *square = zone_of.get(square).copied().unwrap_or(room);
                } else {
                    *square = -1;
                }
            }

            Arc::make_mut(&mut pieces.grid_of).insert(room, fine);
        }

        pieces
    }

    /// The same pieces, read over another Surfaces of the same layout and never honoured, as they were read over this one's — glued as this one was (WalkGraph::built_like).
    pub fn over(&self, surfaces: Shared<Surfaces>) -> Self {
        WalkPieces {
            layout: Arc::clone(&self.layout),
            surfaces,
            rules: Arc::clone(&self.rules),
            radius: self.radius,
            lead: self.lead,
            first: self.first,
            rooms: Arc::clone(&self.rooms),
            grid_of: Arc::clone(&self.grid_of),
        }
    }

    /// How many zones the pieces add after the rooms.
    pub fn extra(&self) -> i32 {
        self.rooms.len() as i32
    }

    /// The room a zone is a piece of: itself for a room's own index.
    pub fn room_of(&self, zone: i32) -> i32 {
        if zone < self.first {
            return zone;
        }

        self.rooms[(zone - self.first) as usize]
    }

    /// The zone of the piece of a room a body at a point (x/z) stands in: the room's own where it is not split, or no square near the point is one a body stands on.
    pub fn zone(&self, room: i32, point: Vec2) -> i32 {
        let Some(grid) = self.grid_of.get(&room) else {
            return room;
        };

        let piece = Self::piece_at(grid, point, Self::REACH);
        if piece < 0 {
            room
        } else {
            piece
        }
    }

    /// The zone of the piece a body walking in from a point on a room's edge first stands in
    /// (WalkedIn), else is pushed aside onto (WalkedBeside): the room's own where it is not split;
    /// -1 where it is and the body stands in none.
    pub fn zone_in(&self, room: i32, from: Vec2, inward: Vec2) -> i32 {
        let Some(grid) = self.grid_of.get(&room) else {
            return room;
        };

        let piece = self.walked_in(grid, from, inward);
        if piece >= 0 {
            piece
        } else {
            self.walked_beside(grid, from, inward)
        }
    }

    /// Puts back into its room's own zone each piece of a split room that no route from start
    /// reaches, moving its portals' and ramps' ends there: a sealed pocket is the layout's to open
    /// (NoSealedRoom). True when any piece was put back.
    pub fn glue(
        &mut self,
        portals: &mut [walk_graph::Portal],
        ramp_zones: &mut [Vec<i32>],
        start: i32,
        zone_count: i32,
    ) -> bool {
        let mut glued = false;
        loop {
            let reached = Self::reached(portals, start, zone_count);

            // Per piece put back, the room it goes back into.
            let mut back: IndexMap<i32, i32> = IndexMap::new();

            // Per room still split, the pieces of it still apart from its own zone.
            let mut whole_rooms = Vec::new();
            let mut whole_pieces = Vec::new();
            for (&room, grid) in self.grid_of.iter() {
                let mut apart: Vec<i32> = Vec::new();
                for &zone in &grid.pieces {
                    if zone >= self.first && !apart.contains(&zone) {
                        apart.push(zone);
                    }
                }

                whole_rooms.push(room);
                whole_pieces.push(apart);
            }

            for (at, &room) in whole_rooms.iter().enumerate() {
                let mut kept = 0;
                for &zone in &whole_pieces[at] {
                    if reached[zone as usize] == 0 {
                        back.insert(zone, room);
                    } else if reached[room as usize] == 0 && kept == 0 {
                        back.insert(zone, room);
                        kept += 1;
                    }
                }
            }

            if back.is_empty() {
                return glued;
            }

            glued = true;
            let moved = |zone: i32| back.get(&zone).copied().unwrap_or(zone);
            for portal in portals.iter_mut() {
                portal.from_zone = moved(portal.from_zone);
                portal.to_zone = moved(portal.to_zone);
            }

            for zones in ramp_zones.iter_mut() {
                for zone in zones.iter_mut() {
                    *zone = moved(*zone);
                }
            }

            let grid_of = Arc::make_mut(&mut self.grid_of);
            for room in whole_rooms {
                let grid = grid_of.get_mut(&room).expect("a split room's grid");
                let mut split = false;
                for square in grid.pieces.iter_mut() {
                    *square = moved(*square);
                    split = split || *square >= self.first;
                }

                if !split {
                    grid_of.remove(&room);
                }
            }
        }
    }

    /// Per zone of zoneCount, 1 where a route from start along the portals reaches it.
    fn reached(portals: &[walk_graph::Portal], start: i32, zone_count: i32) -> Vec<u8> {
        let mut out_of: Vec<Vec<i32>> = vec![Vec::new(); zone_count as usize];
        for portal in portals {
            out_of[portal.from_zone as usize].push(portal.to_zone);
        }

        let mut reached = vec![0u8; zone_count as usize];
        reached[start as usize] = 1;
        let mut open = vec![start];
        while let Some(zone) = open.pop() {
            for &next in &out_of[zone as usize] {
                if reached[next as usize] == 0 {
                    reached[next as usize] = 1;
                    open.push(next);
                }
            }
        }

        reached
    }

    /// The pieces of a room over squares of a side, on BotFloorWay's grid: per square its piece,
    /// -1 where no body stands. A piece wholly on a stair is none: a body on a stair is in the zone
    /// of the end it is nearer (WalkGraph.ZoneAt).
    fn read(&self, room: i32, side: f64) -> Grid {
        let data = &self.layout.rooms[room as usize];
        let area = data.area;
        let height = data.floor_height;
        let origin = (area.position / side).floor() * side;
        let width = SimMath::max_i32(1, SimMath::ceil_to_int((area.end().x - origin.x) / side));
        let depth = SimMath::max_i32(1, SimMath::ceil_to_int((area.end().y - origin.y) / side));
        let size = (width * depth) as usize;
        let mut pieces = vec![-1i32; size];
        let stands = self.stands_grid(origin, width, depth, side, height, area);
        let mut count = 0i32;

        // Per piece, 1 where a square of it is on the room's floor.
        let mut floored: Vec<u8> = Vec::new();
        for first in 0..size {
            if stands[first] == 0 || pieces[first] >= 0 {
                continue;
            }

            pieces[first] = count;
            floored.push(0);
            let mut open = vec![first as i32];
            while let Some(at) = open.pop() {
                if stands[at as usize] as i32 == Self::ON_FLOOR {
                    floored[count as usize] = 1;
                }

                let x = at % width;
                let z = at / width;
                for dz in -1..2 {
                    for dx in -1..2 {
                        let nx = x + dx;
                        let nz = z + dz;
                        if (dx == 0 && dz == 0) || nx < 0 || nz < 0 || nx >= width || nz >= depth {
                            continue;
                        }

                        let next = ((nz * width) + nx) as usize;
                        if stands[next] == 0 || pieces[next] >= 0 {
                            continue;
                        }

                        // Never across a corner: both squares it passes between stand too.
                        if dx != 0
                            && dz != 0
                            && (stands[((z * width) + nx) as usize] == 0
                                || stands[((nz * width) + x) as usize] == 0)
                        {
                            continue;
                        }

                        pieces[next] = count;
                        open.push(next as i32);
                    }
                }
            }

            count += 1;
        }

        for piece in pieces.iter_mut() {
            if *piece >= 0 && floored[*piece as usize] == 0 {
                *piece = -1;
            }
        }

        Grid {
            side,
            origin,
            width,
            depth,
            pieces,
        }
    }

    /// The pieces the ways land in over a grid, each once, in the order of the first way to land in it: through a doorway, where a body walking in from its middle first stands (WalkedIn); off a flight's end, the piece at the point a body's width on past it, or the nearest within Reach (PieceAt).
    fn landings(&self, grid: &Grid, ways: &[Way]) -> Vec<i32> {
        let mut landed = Vec::new();
        for way in ways {
            let piece = if way.inward.is_zero_approx() {
                Self::piece_at(grid, way.from, Self::REACH)
            } else {
                self.walked_in(grid, way.from, way.inward)
            };

            if piece >= 0 && !landed.contains(&piece) {
                landed.push(piece);
            }
        }

        landed
    }

    /// The piece a body walking in from a point first stands in, read every half square along its
    /// middle up to a body's width in; -1 for none. Not the nearest piece a body's width in, which
    /// can lie past a wall (Titanic's grand staircase, C deck: a partition 0.72 m in from a door).
    fn walked_in(&self, grid: &Grid, from: Vec2, inward: Vec2) -> i32 {
        let side = grid.side;
        let step = side * 0.5;
        let mut along = step * 0.5;
        while along <= self.lead {
            let at = ((from + (inward * along) - grid.origin) / side).floor();
            let x = at.x as i32;
            let z = at.y as i32;
            if x >= 0 && z >= 0 && x < grid.width && z < grid.depth {
                let piece = grid.pieces[((z * grid.width) + x) as usize];
                if piece >= 0 {
                    return piece;
                }
            }

            along += step;
        }

        -1
    }

    /// The piece of the nearest square within a body's radius of a walk in from a point, nearest
    /// the doorway first, up to a body's width in: where a body on no square is pushed. -1 for
    /// none. Every square stands a radius clear of walls, so none this near is past one.
    fn walked_beside(&self, grid: &Grid, from: Vec2, inward: Vec2) -> i32 {
        let step = grid.side * 0.5;
        let mut along = step * 0.5;
        while along <= self.lead {
            let beside = Self::piece_at(grid, from + (inward * along), self.radius);
            if beside >= 0 {
                return beside;
            }

            along += step;
        }

        -1
    }

    /// The piece of a grid at a point, or the nearest one within so far of it; -1 where none is.
    /// C# defaults: within = Reach.
    fn piece_at(grid: &Grid, point: Vec2, within: f64) -> i32 {
        let side = grid.side;
        let origin = grid.origin;
        let at = ((point - origin) / side).floor();
        let reach = SimMath::ceil_to_int(within / side);
        let mut best = -1;
        let mut best_distance = f64::INFINITY;
        for dz in -reach..reach + 1 {
            for dx in -reach..reach + 1 {
                let x = at.x as i32 + dx;
                let z = at.y as i32 + dz;
                if x < 0 || z < 0 || x >= grid.width || z >= grid.depth {
                    continue;
                }

                let piece = grid.pieces[((z * grid.width) + x) as usize];
                if piece < 0 {
                    continue;
                }

                let middle =
                    origin + ((Vec2::new(x as f64, z as f64) + Vec2::new(0.5, 0.5)) * side);
                let distance = middle.distance_squared_to(point);
                if distance < best_distance && distance <= within * within {
                    best = piece;
                    best_distance = distance;
                }
            }
        }

        best
    }

    /// The ways into a room, each a point and the way in from it: the middle of each doorway a body fits, in through it; and a body's width on past each end of a flight that lands on its floor in it, with none (zero).
    fn ways(&self, room: i32, ends: &[Vec3]) -> Vec<Way> {
        let mut ways = Vec::new();
        let data = &self.layout.rooms[room as usize];
        let doors = data.doors(
            &mut self.surfaces.borrow_mut(),
            self.rules.crawl_height,
            self.rules.step_height,
        );
        for door in &doors {
            if door.width() >= self.rules.body_radius * 2.0 {
                ways.push(Way::new(door.middle(), -door.outward));
            }
        }

        for end in ends {
            let flat = Vec2::new(end.x, end.z);
            if SimMath::abs(end.y - data.floor_height) <= self.rules.step_height
                && data.area.has_point(flat)
            {
                ways.push(Way::new(flat, Vec2::ZERO));
            }
        }

        ways
    }

    /// Where a body stands stepping off each end of each flight, a body's width on past it.
    fn flight_ends(&self) -> Vec<Vec3> {
        let mut ends = Vec::new();
        for ramp in &self.layout.ramps {
            for end in 0..2 {
                let at = ramp.end_point(end);
                let other = ramp.end_point(1 - end);
                let outward = Vec2::new(at.x - other.x, at.z - other.z).normalized() * self.lead;
                ends.push(Vec3::new(at.x + outward.x, at.y, at.z + outward.y));
            }
        }

        ends
    }

    /// Per square of the grid from an origin, so many squares wide and deep, each side across, where its middle lies in an area and a body could stand with its feet there at a height, what it stands on (Stands), else 0.
    fn stands_grid(
        &self,
        origin: Vec2,
        width: i32,
        depth: i32,
        side: f64,
        height: f64,
        within: Rect2,
    ) -> Vec<u8> {
        let mut stands = vec![0u8; (width * depth) as usize];
        let surfaces = self.surfaces.borrow();
        for (index, stand) in stands.iter_mut().enumerate() {
            let index = index as i32;
            let middle = origin
                + ((Vec2::new((index % width) as f64, (index / width) as f64)
                    + Vec2::new(0.5, 0.5))
                    * side);
            if within.has_point(middle) {
                *stand = self.stands(&surfaces, Vec3::new(middle.x, height, middle.y)) as u8;
            }
        }

        stands
    }

    /// What a body with its feet at a point would stand on: OnFloor within a step of its height,
    /// OnStair on a stair's end; 0 on neither or where held back (BotFloorWay.Stands), on a stair
    /// by the floor's railings along its sides by its head too (Surfaces.RailContacts).
    fn stands(&self, surfaces: &Surfaces, point: Vec3) -> i32 {
        let rules = &self.rules;
        let surface = surfaces.under(point, rules.step_height, Surfaces::NONE);
        if surface == Surfaces::NONE {
            return 0;
        }

        let feet = Vec3::new(point.x, surfaces.height_at(surface, point), point.z);
        if surfaces.any_obstacle(&ObstacleBody {
            ship_point: feet,
            radius: self.radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: rules.crawl_height,
            crawl_reach: -1.0,
            there: false,
        }) {
            return 0;
        }

        if surfaces.any_rail(
            feet,
            self.radius,
            surface,
            rules.step_height,
            rules.railing_height,
        ) {
            return 0;
        }

        if surfaces.is_ramp(surface) {
            Self::ON_STAIR
        } else {
            Self::ON_FLOOR
        }
    }
}
