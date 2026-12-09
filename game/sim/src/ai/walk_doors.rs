//! The walk graph's doorways: per room the gaps in its walls a body fits through, the half of a
//! door's depth through a bulkhead nearer each room, and the portals through them (WayThrough).

use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_pieces::WalkPieces;
use crate::ai::way_through::WayThrough;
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

/// The walk graph's doorways per room, their depths, and the portals through them.
pub struct WalkDoors {
    layout: Arc<ShipLayout>,
    surfaces: Shared<Surfaces>,
    /// A body's width: how far out through a doorway the zone it gives onto is read.
    lead: f64,
    radius: f64,
    step: f64,
    /// Per room, the gaps in its walls wide enough for a body — crawling, crawl height tall, if it must.
    doors: Vec<Vec<ship_room::Door>>,
    /// Per room, per door of it, whether a stair stands in front of it, within a body's width out past its line: through these, the zone a doorway gives onto is read where a walk out takes the feet (Feet); through the rest, at the room's floor height, as a walk out on the level does.
    by_stairs: Vec<Vec<bool>>,
    /// Per door between two rooms whose depth is in neither — a door through a bulkhead, each room stopping at its own wall — the half of that depth nearer the room it leads out of, held as that room's: its floor's area, and the room.
    depth_areas: Vec<Rect2>,
    depth_rooms: Vec<i32>,
    /// The pieces the graph reads its rooms' floors in: a doorway leads into the one a body's width inside it stands in.
    pub pieces: Option<Shared<WalkPieces>>,
}

impl WalkDoors {
    pub const NONE: i32 = -1;

    /// What Onto says of a point on a ramp.
    pub const ON_A_RAMP: i32 = -2;

    /// How long along her length, in metres, the stretches are that her stairs are sorted into to find the doors one comes near (ByStairs).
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
            doors,
            by_stairs,
            depth_areas: Vec::new(),
            depth_rooms: Vec::new(),
            pieces: None,
        }
    }

    /// The same doorways and depths, read over another Surfaces of the same layout and never honoured, as they were found over this one's; its graph hands it its own pieces (WalkGraph::built_like).
    pub fn over(&self, surfaces: Shared<Surfaces>) -> Self {
        WalkDoors {
            layout: Arc::clone(&self.layout),
            surfaces,
            lead: self.lead,
            radius: self.radius,
            step: self.step,
            doors: self.doors.clone(),
            by_stairs: self.by_stairs.clone(),
            depth_areas: self.depth_areas.clone(),
            depth_rooms: self.depth_rooms.clone(),
            pieces: None,
        }
    }

    /// Whether a door is among those a stair stands in front of (_byStairs): one of the stairs' areas, sorted into the stretches they reach, comes within a body's width out past its line.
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

    /// The stretch (Stretch) along her length an x lies in.
    fn stretch_of(x: f64) -> i32 {
        SimMath::floor_to_int(x / Self::STRETCH)
    }

    /// Holds as each room's (DepthRoom) the half nearer it of every door's depth onto another room,
    /// before any portal is found, so a body standing there has a way on. Each door is read against
    /// the depths found before it, so this takes the graph whose doors these are as it adds them.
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
                    doors.depth_areas.push(area);
                    doors.depth_rooms.push(room as i32);
                }
            }
        }
    }

    /// The room whose half of a door's depth (FindDepths) holds a point (x/z) on a floor at a height, or None.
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

    /// A portal out through each of a room's doors per zone it gives onto (Lanes), and back in from
    /// an open deck, nearest the door's middle within the lane (WayThrough.Crossings), as wide as
    /// the lane. A way whose room end stands in no piece (WalkPieces.ZoneIn) is left out.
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
                    let begins = |point: Vec3, surface: i32, outward: Vec2| {
                        self.begins(point, surface, outward, graph, room, door, other)
                    };
                    let offs = WayThrough::crossings(
                        &self.surfaces,
                        rules,
                        door,
                        floor_height,
                        low,
                        high,
                        ways,
                        Some(&begins),
                    );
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

    /// Whether a way out through a door may begin where a body's feet stand on a surface: anywhere
    /// on a floor; on a stair only where its zone (that of the end it is nearer in height) is the
    /// one the way leads out of, as no body walks there from the floor the stair cuts.
    fn begins(
        &self,
        point: Vec3,
        surface: i32,
        outward: Vec2,
        graph: &WalkGraph,
        room: i32,
        door: &ship_room::Door,
        other: i32,
    ) -> bool {
        if !self.surfaces.borrow().is_ramp(surface) {
            return true;
        }

        let zone = graph.zone_at(point, surface);
        if outward != door.outward {
            return zone == other;
        }

        zone != Self::NONE && graph.room_of(zone) == room
    }

    /// The zone a door out of a room gives onto a body's width out: read at its middle, then every
    /// WayThrough.Stride either way within the jambs past points on nothing or a ramp (a wide
    /// doorway can open beside a stair). None where all are, or where it is the room again.
    fn gives_onto(&self, graph: &WalkGraph, room: i32, door: &ship_room::Door, at: usize) -> i32 {
        let floor_height = self.layout.rooms[room as usize].floor_height;
        let steps = SimMath::floor_to_int(
            SimMath::max((door.width() * 0.5) - self.radius, 0.0) / WayThrough::STRIDE,
        );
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

    /// A door's lanes: runs of one zone each in what a body's width out stands on, read every
    /// WayThrough.Stride within the jambs (a ramp or nothing is no zone's, so a stair splits it).
    /// Per run not the room again, from the From end: its zone, then the offsets its lane spans.
    fn lanes(&self, graph: &WalkGraph, room: i32, door: &ship_room::Door, at: usize) -> Vec<f64> {
        let floor_height = self.layout.rooms[room as usize].floor_height;
        let steps = SimMath::floor_to_int(
            SimMath::max((door.width() * 0.5) - self.radius, 0.0) / WayThrough::STRIDE,
        );
        let mut onto = Vec::new();
        for index in -steps..steps + 1 {
            onto.push(self.onto(
                graph,
                room,
                door,
                at,
                index as f64 * WayThrough::STRIDE,
                floor_height,
            ));
        }

        let mut lanes = Vec::new();
        let half = door.width() * 0.5;
        let gap = WayThrough::STRIDE * 0.5;
        let mut first = 0usize;
        for index in 1..onto.len() + 1 {
            if index < onto.len() && onto[index] == onto[first] {
                continue;
            }

            let zone = onto[first];
            if zone != Self::ON_A_RAMP && zone != Self::NONE && graph.room_of(zone) != room {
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

    /// The zone a body's width out through a door at an offset stands in, else a body's radius
    /// out: None on nothing, OnARamp on a ramp. In front of a stair the feet walk out a step at a
    /// time, so a doorway onto a stair's foot leads up it, not onto the deck inside its solid.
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

    /// How high the feet of a walk from a point straight to another (x/z) come, a step at a time, as BotFooting.FeetAt walks them: up a stair from its foot, onto it. Where the walk leaves every surface, the height they had there.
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
