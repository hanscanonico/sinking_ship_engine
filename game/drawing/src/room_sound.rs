//! How each of her rooms rings, and the way a sound takes through her openings to the ears.

use crate::axes;
use crate::paint::{Lining, ShipPaint};
use crate::room_daylight::{Beyond, RoomDaylight};
use glam::Vec3;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;
use std::sync::Arc;

/// Metres by the way past which a sound is only heard through her plating.
pub const REACH: f32 = 60.0;
/// Metres a way through a deck counts for over its length.
const DECK_WAY: f32 = 2.0;
/// How far outside its box a room still holds what stands in it, metres: a foot on its floor.
const SLACK: f32 = 0.05;

/// The share of a sound a lining swallows at each meeting, about 500 Hz.
fn swallows(paint: ShipPaint) -> f32 {
    use ShipPaint as P;
    match paint {
        P::WallTile | P::FloorTile | P::QuarryTile | P::Chequers => 0.03,
        P::HallLino | P::SmokingLino | P::SecondLino | P::SaloonLino | P::GymLino => 0.04,
        P::Steel | P::Hull | P::FunnelTop | P::HoldWall | P::HoldFloor => 0.05,
        P::Plaster | P::PanelledPlaster | P::Strapwork | P::Timbered => 0.05,
        P::EngineWall | P::EngineFloor | P::Tread => 0.06,
        P::Carpet | P::LoungeCarpet | P::ReceptionCarpet | P::PlainCarpet => 0.35,
        P::Pine | P::HoldLining => 0.11,
        P::OakPanels | P::WhitePanels | P::WalnutPanels | P::InlaidPanels => 0.11,
        _ => 0.09,
    }
}

/// A lift's car.
const CAR: Lining = Lining::new(
    ShipPaint::WalnutPanels,
    ShipPaint::CabinFloor,
    ShipPaint::Ceiling,
    None,
);

/// What stands in a room and hangs on its walls, by its floor's area.
const CONTENTS: f32 = 0.12;
/// Of what goes out by an opening, the share that never comes back.
const LOST: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomShape {
    pub size: Vec3,
    /// Square metres of open window: what its linings, contents and openings swallow.
    pub swallowed: f32,
    /// The mean share its linings alone swallow.
    pub lining: f32,
}

impl RoomShape {
    fn new(size: Vec3, lining: &Lining, openings: f32) -> RoomShape {
        let floor = size.x * size.z;
        let walls = 2.0 * (size.x + size.z) * size.y;
        let soft = floor * (swallows(lining.floor) + swallows(lining.overhead))
            + walls * swallows(lining.wall);
        RoomShape {
            size,
            swallowed: soft + CONTENTS * floor + LOST * openings,
            lining: soft / (2.0 * floor + walls).max(1e-3),
        }
    }

    /// With `water` metres over its floor, which rings as steel does.
    pub fn flooded(&self, water: f32) -> RoomShape {
        let left = (self.size.y - water.max(0.0)).max(0.3);
        let share = (left / self.size.y.max(0.3)).min(1.0);
        RoomShape {
            size: Vec3::new(self.size.x, left, self.size.z),
            swallowed: self.swallowed * (0.4 + 0.6 * share),
            ..*self
        }
    }

    /// Eyring's, seconds to fall by 60 dB.
    pub fn decay(&self) -> f32 {
        let s = self.size;
        let surface = 2.0 * (s.x * s.y + s.y * s.z + s.z * s.x);
        let mean = (self.swallowed / surface.max(1e-3)).clamp(0.01, 0.95);
        0.161 * s.x * s.y * s.z / (-surface * (1.0 - mean).ln()).max(1e-3)
    }
}

/// How a sound comes to the ears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Carried {
    /// In the same room, or both in the open air.
    Straight,
    Round(Round),
    /// By no way open within REACH: through her decks and bulkheads.
    Through,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// Her space: the opening it comes in by.
    pub toward: Vec3,
    /// Metres by the way.
    pub far: f32,
    /// Openings passed.
    pub openings: u32,
    /// 0…1, the least any of them lets through.
    pub open: f32,
}

#[derive(Clone, Copy, Debug)]
struct Way {
    far: f32,
    at: usize,
    from: Vec3,
    first: Option<Vec3>,
    openings: u32,
    open: f32,
}

impl PartialEq for Way {
    fn eq(&self, other: &Way) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Way {}

impl Ord for Way {
    fn cmp(&self, other: &Way) -> Ordering {
        self.far.total_cmp(&other.far).then(self.at.cmp(&other.at))
    }
}

impl PartialOrd for Way {
    fn partial_cmp(&self, other: &Way) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub struct RoomSound {
    rooms: RoomDaylight,
    /// Her rooms' boxes', then her lifts' shafts', each its car's.
    shapes: Vec<RoomShape>,
    /// Per shape, the lifts' gates out of it.
    gates: Vec<Vec<LiftGate>>,
}

/// A lift's gate, out of the room before it or out of its shaft.
#[derive(Clone, Copy, Debug)]
struct LiftGate {
    lift: usize,
    landing: usize,
    middle: Vec3,
    /// The shape it opens on.
    onto: usize,
}

/// A way out of a room or a shaft: `deck`, the metres it counts for over its length.
struct WayOut {
    middle: Vec3,
    deck: f32,
    open: f32,
    beyond: Beyond,
}

/// Where the ears are, with every way open to them; made again as they or she move.
pub struct Listening<'a> {
    of: &'a RoomSound,
    /// None in the open air.
    room: Option<usize>,
    reached: Vec<Option<Way>>,
    /// Where the ways come out into the open air.
    out: Vec<Way>,
}

impl RoomSound {
    pub fn new(layout: &Arc<ShipLayout>) -> RoomSound {
        // Her windows are shut: the sea and the wind through their glass are the beds' to say.
        let rooms = RoomDaylight::new(layout, Vec::new());
        let linings = rooms.linings(layout);
        let mut shapes: Vec<RoomShape> = rooms
            .boxes()
            .iter()
            .enumerate()
            .map(|(at, room)| {
                let openings = rooms.of(at).map(|opening| opening.area()).sum();
                RoomShape::new(room.max - room.min, &linings[at], openings)
            })
            .collect();
        let boxes = shapes.len();
        let mut gates = vec![Vec::new(); boxes + rooms.lifts().len()];
        for (lift, light) in rooms.lifts().iter().enumerate() {
            let shaft = boxes + lift;
            shapes.push(RoomShape::new(light.size(), &CAR, light.gate_area()));
            for (before, landing, middle) in light.ways() {
                let gate = |onto| LiftGate {
                    lift,
                    landing,
                    middle,
                    onto,
                };
                gates[shaft].push(gate(before));
                gates[before].push(gate(shaft));
            }
        }
        RoomSound {
            rooms,
            shapes,
            gates,
        }
    }

    fn ways_out<'a>(&'a self, pose: &'a ShipPose, at: usize) -> impl Iterator<Item = WayOut> + 'a {
        let boxed = at < self.rooms.boxes().len();
        let openings = boxed.then(|| self.rooms.of(at)).into_iter().flatten();
        let openings = openings.map(|opening| WayOut {
            middle: opening.middle(),
            deck: if opening.up.y == 0.0 { DECK_WAY } else { 0.0 },
            open: self.rooms.letting(pose, opening),
            beyond: opening.beyond,
        });
        openings.chain(self.gates[at].iter().map(|gate| WayOut {
            middle: gate.middle,
            deck: 0.0,
            open: self.rooms.lifts()[gate.lift].lets(pose, gate.landing),
            beyond: Beyond::Room(gate.onto),
        }))
    }

    /// A room's box, or a lift's shaft past them all.
    fn room_at(&self, p: Vec3) -> Option<usize> {
        let point = axes::to_sim(p);
        let lifts = self.rooms.lifts();
        if let Some(lift) = lifts.iter().position(|lift| lift.holds(point)) {
            return Some(self.rooms.boxes().len() + lift);
        }
        self.rooms
            .boxes()
            .iter()
            .enumerate()
            .filter(|(_, b)| b.distance(p) <= SLACK)
            .max_by(|(_, a), (_, b)| a.min.y.total_cmp(&b.min.y))
            .map(|(at, _)| at)
    }

    /// `ears` in her space.
    pub fn listen(&self, pose: &ShipPose, ears: Vec3) -> Listening<'_> {
        let room = self.room_at(ears);
        let mut next = BinaryHeap::new();
        match room {
            Some(at) => next.push(Reverse(Way {
                far: 0.0,
                at,
                from: ears,
                first: None,
                openings: 0,
                open: 1.0,
            })),
            None => {
                for opening in self.rooms.openings() {
                    let middle = opening.middle();
                    let far = ears.distance(middle);
                    if opening.beyond != Beyond::Open || far >= REACH {
                        continue;
                    }
                    let open = self.rooms.letting(pose, opening);
                    if open > 0.0 {
                        next.push(Reverse(Way {
                            far,
                            at: opening.room,
                            from: middle,
                            first: Some(middle),
                            openings: 1,
                            open,
                        }));
                    }
                }
            }
        }
        let mut reached: Vec<Option<Way>> = vec![None; self.shapes.len()];
        let mut out = Vec::new();
        while let Some(Reverse(way)) = next.pop() {
            if reached[way.at].is_some() {
                continue;
            }
            reached[way.at] = Some(way);
            for out_by in self.ways_out(pose, way.at) {
                let WayOut { middle, open, .. } = out_by;
                let far = way.far + way.from.distance(middle) + out_by.deck;
                if far >= REACH || open <= 0.0 {
                    continue;
                }
                let on = Way {
                    far,
                    at: way.at,
                    from: middle,
                    first: way.first.or(Some(middle)),
                    openings: way.openings + 1,
                    open: way.open.min(open),
                };
                match out_by.beyond {
                    Beyond::Open => out.push(on),
                    Beyond::Room(at) if reached[at].is_none() => {
                        next.push(Reverse(Way { at, ..on }));
                    }
                    Beyond::Room(_) => {}
                }
            }
        }
        Listening {
            of: self,
            room,
            reached,
            out,
        }
    }
}

impl Listening<'_> {
    pub fn room(&self) -> Option<RoomShape> {
        self.room.map(|at| self.of.shapes[at])
    }

    /// Metres of water over the floor of the ears' room.
    pub fn water(&self, pose: &ShipPose, ears: Vec3) -> f32 {
        let Some(at) = self.room else {
            return 0.0;
        };
        let rooms = &self.of.rooms;
        let floor = match rooms.boxes().get(at) {
            Some(room) => room.min.y,
            None => rooms.lifts()[at - rooms.boxes().len()].foot(),
        };
        let foot = axes::to_sim(Vec3::new(ears.x, floor, ears.z));
        (pose.water_level(axes::to_sim(ears)) - pose.world_height(foot)).max(0.0) as f32
    }

    /// Metres by the way to the open air: 0 in it, None with no way out within REACH.
    pub fn outside(&self) -> Option<f32> {
        if self.room.is_none() {
            return Some(0.0);
        }
        self.out.iter().map(|way| way.far).min_by(f32::total_cmp)
    }

    /// `source` in her space.
    pub fn hear(&self, source: Vec3) -> Carried {
        let at = self.of.room_at(source);
        if at == self.room {
            return Carried::Straight;
        }
        let way = match at {
            Some(at) => self.reached[at],
            None => self.out.iter().copied().min_by(|a, b| {
                let far = |way: &Way| way.far + way.from.distance(source);
                far(a).total_cmp(&far(b))
            }),
        };
        match way {
            Some(Way {
                far,
                from,
                first: Some(toward),
                openings,
                open,
                ..
            }) => Carried::Round(Round {
                toward,
                far: far + from.distance(source),
                openings,
                open,
            }),
            _ => Carried::Through,
        }
    }
}
