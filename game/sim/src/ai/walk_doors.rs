//! The walk graph's doorways, their depths, and the portals through them (WayThrough).

use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_pieces::WalkPieces;
use crate::ai::way_through::{Doorway, WayThrough};
use crate::brawl_rules::BrawlRules;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_room;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

pub struct WalkDoors {
    layout: Arc<ShipLayout>,
    surfaces: Shared<Surfaces>,
    /// A body's width: how far out through a doorway the zone it gives onto is read.
    lead: f64,
    radius: f64,
    step: f64,
    /// Per room, the gaps a body fits through, crawling if it must.
    doors: Arc<Vec<Vec<ship_room::Door>>>,
    /// Per door, a stair in front: the zone out is read where the feet walk (`feet`), not level.
    by_stairs: Arc<Vec<Vec<bool>>>,
    /// Per bulkhead door, the half of its depth nearer the room it leads out of, held as that room's.
    depth_areas: Arc<Vec<Rect2>>,
    depth_rooms: Arc<Vec<i32>>,
    /// A doorway leads into the piece a body's width inside it stands in.
    pub pieces: Option<Shared<WalkPieces>>,
}

impl WalkDoors {
    pub const NONE: i32 = -1;

    pub const ON_A_RAMP: i32 = -2;

    /// Metres along her length per stretch her stairs are sorted into (`by_stairs_of`).
    pub const STRETCH: f64 = 4.0;

    pub fn new(
        layout: Arc<ShipLayout>,
        surfaces: Shared<Surfaces>,
        rules: Arc<BrawlRules>,
    ) -> Self {
        let lead = rules.body_radius * 2.0;
        let mut stairs: IndexMap<i32, Vec<Rect2>> = IndexMap::new();
        for ramp in &layout.ramps {
            let first = Self::stretch_of(ramp.area.position.x);
            let last = Self::stretch_of(ramp.area.end().x);
            for stretch in first..last + 1 {
                stairs.entry(stretch).or_default().push(ramp.area);
            }
        }

        let mut doors = Vec::with_capacity(layout.rooms.len());
        let mut by_stairs = Vec::with_capacity(layout.rooms.len());
        for room in &layout.rooms {
            let found = room.doors(
                &mut surfaces.borrow_mut(),
                rules.crawl_height,
                rules.step_height,
            );
            let mut wide = Vec::new();
            let mut stood = Vec::new();
            for door in found {
                if door.width() >= rules.body_radius * 2.0 {
                    stood.push(Self::by_stairs_of(&door, &stairs, lead));
                    wide.push(door);
                }
            }

            doors.push(wide);
            by_stairs.push(stood);
        }

        WalkDoors {
            layout,
            surfaces,
            lead,
            radius: rules.body_radius,
            step: rules.step_height,
            doors: Arc::new(doors),
            by_stairs: Arc::new(by_stairs),
            depth_areas: Arc::default(),
            depth_rooms: Arc::default(),
            pieces: None,
        }
    }

    /// Over another Surfaces of the same layout; its graph hands it its pieces (built_like).
    pub fn over(&self, surfaces: Shared<Surfaces>) -> Self {
        WalkDoors {
            layout: Arc::clone(&self.layout),
            surfaces,
            lead: self.lead,
            radius: self.radius,
            step: self.step,
            doors: Arc::clone(&self.doors),
            by_stairs: Arc::clone(&self.by_stairs),
            depth_areas: Arc::clone(&self.depth_areas),
            depth_rooms: Arc::clone(&self.depth_rooms),
            pieces: None,
        }
    }

    fn by_stairs_of(door: &ship_room::Door, stairs: &IndexMap<i32, Vec<Rect2>>, lead: f64) -> bool {
        let mut past = Rect2::new(door.from, Vec2::ZERO).expand(door.to);
        past = past
            .expand(door.from + (door.outward * lead))
            .expand(door.to + (door.outward * lead));
        let first = Self::stretch_of(past.position.x);
        let last = Self::stretch_of(past.end().x);
        for stretch in first..last + 1 {
            let Some(areas) = stairs.get(&stretch) else {
                continue;
            };

            for area in areas {
                if area.intersects(past, true) {
                    return true;
                }
            }
        }

        false
    }

    fn stretch_of(x: f64) -> i32 {
        SimMath::floor_to_int(x / Self::STRETCH)
    }

    /// Before any portal, so a body there has a way on; each door read against those before it.
    pub fn find_depths(graph: &mut WalkGraph) {
        let rooms = graph.doors().doors.len();
        for room in 0..rooms {
            for at in 0..graph.doors().doors[room].len() {
                let found = {
                    let doors = graph.doors();
                    let door = &doors.doors[room][at];
                    let other = doors.gives_onto(graph, room as i32, door, at);
                    if other == Self::NONE || graph.room_of(other) == Self::NONE {
                        None
                    } else {
                        let axis = if door.outward.y == 0.0 { 0 } else { 1 };
                        let past = doors.layout.rooms[graph.room_of(other) as usize].area;
                        let edge = if door.outward[axis] > 0.0 {
                            past.position[axis]
                        } else {
                            past.end()[axis]
                        };
                        let depth = (edge - door.middle()[axis]) * door.outward[axis];
                        if depth <= WalkGraph::EDGE {
                            None
                        } else {
                            let half = door.from + (door.outward * depth * 0.5);
                            Some(
                                Rect2::new(door.from, Vec2::ZERO)
                                    .expand(door.to)
                                    .expand(half),
                            )
                        }
                    }
                };

                if let Some(area) = found {
                    let doors = graph.doors_mut();
                    Arc::make_mut(&mut doors.depth_areas).push(area);
                    Arc::make_mut(&mut doors.depth_rooms).push(room as i32);
                }
            }
        }
    }

    /// The room whose half of a door's depth (`find_depths`) holds the point, or NONE.
    pub fn depth_room(&self, point: Vec2, height: f64) -> i32 {
        for (index, area) in self.depth_areas.iter().enumerate() {
            let room = self.depth_rooms[index];
            let level =
                SimMath::abs(height - self.layout.rooms[room as usize].floor_height) <= self.step;
            if level && area.has_point(point) {
                return room;
            }
        }

        Self::NONE
    }

    /// Per door and lane, out and back in from an open deck; none whose room end is in no piece.
    pub fn portals(&self, graph: &WalkGraph, rules: &Arc<BrawlRules>) -> Vec<walk_graph::Portal> {
        let mut found = Vec::new();
        let pieces = self.pieces.as_ref().expect("the graph's pieces");
        for (room, doors) in self.doors.iter().enumerate() {
            let room = room as i32;
            let floor_height = self.layout.rooms[room as usize].floor_height;
            for (at, door) in doors.iter().enumerate() {
                let lanes = self.lanes(graph, room, door, at);
                for lane in lanes.chunks(3) {
                    let other = lane[0] as i32;
                    let low = lane[1];
                    let high = lane[2];
                    let deck = graph.room_of(other) == Self::NONE;
                    let ways = if deck { 2 } else { 1 };
                    // On a stair only where its zone is the room's: none walks there from below.
                    let begins = |point: Vec3, surface: i32, outward: Vec2| {
                        if !self.surfaces.borrow().is_ramp(surface) {
                            return true;
                        }

                        let zone = graph.zone_at(point, surface);
                        if outward != door.outward {
                            return zone == other;
                        }

                        zone != Self::NONE && graph.room_of(zone) == room
                    };
                    let doorway = Doorway {
                        surfaces: &self.surfaces,
                        rules,
                        door,
                        floor_height,
                        begins: Some(&begins),
                    };
                    let offs = WayThrough::crossings(&doorway, low, high, ways);
                    for (way, &off) in offs.iter().enumerate() {
                        if off.is_nan() {
                            continue;
                        }

                        let at = WayThrough::across(door, off, floor_height);
                        let mine =
                            pieces
                                .borrow()
                                .zone_in(room, Vec2::new(at.x, at.z), -door.outward);
                        if mine == Self::NONE {
                            continue;
                        }

                        let ends = if way == 0 {
                            Vec2i::new(mine, other)
                        } else {
                            Vec2i::new(other, mine)
                        };
                        let outward = if way == 0 {
                            door.outward
                        } else {
                            -door.outward
                        };
                        let wide = 2.0 * SimMath::min(off - low, high - off);
                        found.push(walk_graph::Portal::new(
                            ends,
                            at,
                            at,
                            outward,
                            wide,
                            Self::NONE,
                        ));
                    }
                }
            }
        }

        found
    }

    /// From its middle to where a body still fits.
    fn strides_across(&self, door: &ship_room::Door) -> i32 {
        SimMath::floor_to_int(
            SimMath::max((door.width() * 0.5) - self.radius, 0.0) / WayThrough::STRIDE,
        )
    }

    /// Read at its middle, then outward past nothing or a ramp: a wide door can open by a stair.
    fn gives_onto(&self, graph: &WalkGraph, room: i32, door: &ship_room::Door, at: usize) -> i32 {
        let floor_height = self.layout.rooms[room as usize].floor_height;
        let steps = self.strides_across(door);
        for index in 0..(steps * 2) + 1 {
            let off = WayThrough::STRIDE
                * SimMath::ceil_to_int(index as f64 * 0.5) as f64
                * (if index % 2 == 1 { 1.0 } else { -1.0 });
            let other = self.onto(graph, room, door, at, off, floor_height);
            if other != Self::NONE && other != Self::ON_A_RAMP {
                return if graph.room_of(other) == room {
                    Self::NONE
                } else {
                    other
                };
            }
        }

        Self::NONE
    }

    /// Per run of one zone outside (a stair splits it) and one piece inside: its zone, its offsets.
    fn lanes(&self, graph: &WalkGraph, room: i32, door: &ship_room::Door, at: usize) -> Vec<f64> {
        let floor_height = self.layout.rooms[room as usize].floor_height;
        let steps = self.strides_across(door);
        let pieces = self.pieces.as_ref().expect("the graph's pieces").borrow();
        let mut onto = Vec::new();
        for index in -steps..steps + 1 {
            let off = index as f64 * WayThrough::STRIDE;
            let on_line = WayThrough::across(door, off, floor_height);
            let mine = pieces.zone_in(room, Vec2::new(on_line.x, on_line.z), -door.outward);
            onto.push((self.onto(graph, room, door, at, off, floor_height), mine));
        }

        let mut lanes = Vec::new();
        let half = door.width() * 0.5;
        let gap = WayThrough::STRIDE * 0.5;
        let mut first = 0usize;
        for index in 1..onto.len() + 1 {
            if index < onto.len() && onto[index] == onto[first] {
                continue;
            }

            let (zone, mine) = onto[first];
            let leads = zone != Self::ON_A_RAMP && zone != Self::NONE && mine != Self::NONE;
            if leads && graph.room_of(zone) != room {
                let low = if first == 0 {
                    -half
                } else {
                    ((first as i32 - steps) as f64 * WayThrough::STRIDE) - gap
                };
                let last = index - 1;
                let high = if index == onto.len() {
                    half
                } else {
                    ((last as i32 - steps) as f64 * WayThrough::STRIDE) + gap
                };
                lanes.push(zone as f64);
                lanes.push(low);
                lanes.push(high);
            }

            first = index;
        }

        lanes
    }

    /// By a stair the feet walk out a step at a time: up it, not onto the deck inside its solid.
    fn onto(
        &self,
        graph: &WalkGraph,
        room: i32,
        door: &ship_room::Door,
        at_door: usize,
        off: f64,
        floor_height: f64,
    ) -> i32 {
        let at = WayThrough::across(door, off, floor_height);
        let mut outside = Vec3::ZERO;
        let mut surface = Surfaces::NONE;
        let stairs = self.by_stairs[room as usize][at_door];
        for lead in [self.lead, self.radius] {
            let beyond = Vec2::new(at.x, at.z) + (door.outward * lead);
            let height = if stairs {
                self.feet(at, beyond)
            } else {
                floor_height
            };
            outside = Vec3::new(beyond.x, height, beyond.y);
            surface = self
                .surfaces
                .borrow()
                .under(outside, self.step, Surfaces::NONE);
            if surface != Surfaces::NONE {
                break;
            }
        }

        if surface == Surfaces::NONE {
            return Self::NONE;
        }

        if self.surfaces.borrow().is_ramp(surface) {
            return Self::ON_A_RAMP;
        }

        graph.zone_at(outside, surface)
    }

    /// As BotFooting.FeetAt walks them; off every surface, the height they had there.
    fn feet(&self, from: Vec3, to: Vec2) -> f64 {
        let start = Vec2::new(from.x, from.z);
        let samples = SimMath::max_i32(1, SimMath::ceil_to_int(start.distance_to(to) / self.step));
        let mut feet = from.y;
        let surfaces = self.surfaces.borrow();
        for index in 1..samples + 1 {
            let at = start.lerp(to, index as f64 / samples as f64);
            let point = Vec3::new(at.x, feet, at.y);
            let surface = surfaces.under(point, self.step, Surfaces::NONE);
            if surface == Surfaces::NONE {
                break;
            }

            feet = surfaces.height_at(surface, point);
        }

        feet
    }
}
