//! Day let into her rooms through doorways, panes and deck openings, and bounced (ADR 0045).

use crate::axes;
use crate::door_fittings::{self, Kind};
pub use crate::fittings::Pane;
use crate::grand_stair::{Dome, Grand, Storey, DEEP};
use crate::hull_shape::HullShape;
use crate::lamp_places::Overhead;
use crate::lift_light::LiftLight;
use crate::maths::first_of;
use crate::paint::{Lining, ShipPaint};
use crate::plan_grid::PlanGrid;
use crate::room_lining::{self, RoomLining};
use crate::room_walls;
use crate::ship_drawing::DECK_THICKNESS;
use crate::stair_steps::{plan_between, UNDER_A_FLOOR};
use crate::window_daylight;
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::{CellKind, FloodCell};
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;
use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BinaryHeap};
use std::ops::Range;
use std::sync::Arc;

/// Where no cell of hers says how tall a room is.
const HEADROOM: f32 = 2.6;

/// Floor to the deckhead of the cell over its middle, at least HEADROOM; (min, max).
fn box_of(room: &ShipRoom, cells: &CellMap) -> (Vec3, Vec3) {
    let middle = room.area.get_center();
    let floor = room.floor_height;
    let mut top = floor + HEADROOM as f64;
    let structure = cells.structure();
    let at = |y: f64| {
        let cell = cells.cell_at(sim::vec3::Vec3::new(middle.x, y, middle.y));
        (cell != CellMap::NONE).then(|| &structure.cells[cell as usize])
    };
    let mut over = at(floor + 1.0);
    while let Some(cell) = over {
        top = f64::max(top, cell.high.y);
        // Where her deck steps up, the space under the step is a cell of its own, with no rooms.
        let bare = |cell: &&FloodCell| {
            cell.kind == CellKind::Accommodation && cell.rooms.is_empty() && cell.high.y > top
        };
        over = at(top + 0.1).filter(bare);
    }

    let low = axes::point_of(room.area.position.x, floor, room.area.position.y);
    let high = axes::point_of(
        room.area.position.x + room.area.size.x,
        top,
        room.area.position.y + room.area.size.y,
    );
    (low.min(high), low.max(high))
}

/// A room's box ending this near her shell is taken out to it: her side is its wall (ADR 0200).
const SHELL_NEAR: f32 = 1.5;

/// Her shell's z either side of a box where the box ends just short of it, else the box's own.
fn out_to_her_shell(
    layout: &ShipLayout,
    shape: &HullShape,
    room: usize,
    b: (Vec3, Vec3),
) -> (f32, f32) {
    let (min, max) = b;
    let widest = |way: i32| -> f32 {
        let mut widest = f32::NAN;
        for x in [min.x, (min.x + max.x) * 0.5, max.x] {
            for y in [min.y, max.y] {
                widest = widest.max(shape.breadth(x as f64, y as f64, way) as f32);
            }
        }
        widest
    };
    let floor = layout.rooms[room].floor_height;
    let free = |from: f32, to: f32| -> bool {
        let strip = Rect2::from_xywh(
            min.x as f64,
            from.min(to) as f64,
            (max.x - min.x) as f64,
            (to - from).abs() as f64,
        );
        let rooms = layout.rooms.iter().enumerate();
        !rooms.into_iter().any(|(index, other)| {
            index != room
                && (other.floor_height - floor).abs() < FLOOR_OVER as f64
                && other.area.grow(-0.05).intersects(strip, false)
        })
    };
    let (port, starboard) = (-widest(-1), widest(1));
    let near = |edge: f32, shell: f32| (shell - edge).abs() < SHELL_NEAR && free(edge, shell);
    (
        if port < min.z && near(min.z, port) {
            port
        } else {
            min.z
        },
        if starboard > max.z && near(max.z, starboard) {
            starboard
        } else {
            max.z
        },
    )
}

/// Metres past a room's end its box is taken out over a recess in no room, looked along by steps.
const RECESS_MOST: f32 = 6.0;
const RECESS_STEP: f32 = 0.1;

/// A box's x at each end, taken out to the wall where her deck goes on past the room's own end.
fn out_to_its_ends(
    layout: &ShipLayout,
    cells: &CellMap,
    room: usize,
    (min, max): (Vec3, Vec3),
) -> (f32, f32) {
    let floor = layout.rooms[room].floor_height;
    let area = layout.rooms[room].area;
    let open_at = |x: f32, across: f64| -> bool {
        let at = Vec2::new(x as f64, area.position.y + area.size.y * across);
        let z = at.y;
        let cell = cells.cell_at(sim::vec3::Vec3::new(at.x, floor + SIDE_HEIGHT, z));
        let in_her = cell != CellMap::NONE
            && cells.structure().cells[cell as usize].kind != CellKind::OpenWell;
        let level = |height: f64| (height - floor).abs() < FLOOR_OVER as f64;
        let decked = (layout.platforms.iter())
            .any(|p| (p.height - floor).abs() < COVER_NEAR && p.contains(at.x, z));
        let taken = (layout.rooms.iter().enumerate())
            .any(|(k, r)| k != room && level(r.floor_height) && r.area.has_point(at));
        let walled = layout.blockers.iter().any(|b| {
            room_walls::plan_of(b).grow(0.05).has_point(at)
                && b.bottom < floor + SIDE_HEIGHT
                && b.top > floor + SIDE_HEIGHT
        });
        in_her && decked && !taken && !walled
    };
    // Half its breadth, so a doorway does not take it on into what lies past its wall.
    let open = |x: f32| {
        [0.25, 0.4, 0.5, 0.6, 0.75]
            .into_iter()
            .all(|k| open_at(x, k))
    };
    let reach = |from: f32, way: f32| -> f32 {
        let steps = 1..=(RECESS_MOST / RECESS_STEP) as i32;
        let far = steps.map(|k| k as f32 * RECESS_STEP);
        let far = far.take_while(|d| open(from + way * d)).last();
        from + way * far.unwrap_or(0.0)
    };
    (reach(min.x, -1.0), reach(max.x, 1.0))
}

/// Shoal's MAX_ROOMS.
pub const MOST: usize = 64;
pub const REACH: f32 = 30.0;
pub(crate) const MOST_OPENINGS: usize = 12;

/// Shoal's `rooms::FLOOR_OVER`: a box reaches up to its cell's top, so the higher floor wins.
pub(crate) const FLOOR_OVER: f32 = 1.0;
/// A double bottom's tank top is 1.6 m over its floor.
const DECK_LEAST: f64 = 0.5;
pub(crate) const SIDE: f64 = 0.4;
pub(crate) const SIDE_HEIGHT: f64 = 1.0;
/// Narrower is a pipe.
pub(crate) const VENT_LEAST: f64 = 0.3;
pub(crate) const COVER_NEAR: f64 = 0.1;

/// Metres between two rooms' rectangles that meet: a wall's thickness may part them.
const SEAM_NEAR: f32 = 0.25;
const SEAM_LEAST: f32 = 0.6;
/// How far their floors may differ, and the least height they share.
const SEAM_STEP: f32 = 0.6;
const SEAM_HIGH: f32 = 1.0;
/// Over the floor: what ends lower lets the light over it, what starts higher is a lintel.
const SEAM_WALL: f32 = 1.5;
/// The plan grid's squares, metres.
const SEAM_SQUARE: f64 = 2.0;
/// Metres either side of a seam over which its two rooms' light runs together, and for a short one.
const SEAM_BLEND: f32 = 3.0;
const SEAM_BLEND_LEAST: f32 = 1.0;
/// Metres past its ends a seam still lights: SEAM_BLEND over `rooms.wgsl`'s SEAM_ASIDE.
const SEAM_BESIDE: f32 = 1.0;
/// Metres each way: a stairwell this wide is a seam too, no line across the walls round it.
const WELL_LEAST: f32 = 2.0;
/// What of a dome's opening is its drum, seen from the hall: its glass has a pane of its own.
const DRUM_SEEN: f32 = 0.3;
/// Metres round the eye a room is taken for the eye's, where no room holds it.
const EYE_NEAR: f32 = 3.0;
/// Metres a way through a deck counts for over its length: little is seen through a stairwell.
const DECK_WAY: f32 = 6.0;
/// Nearer the eye than this, metres, a stairwell counts for less: from beside it much is seen.
const DECK_NEAR: f32 = 6.0;
/// The same through a stair's own hole for whose lamps are lit: of the deck past it little shows.
const STAIR_WAY: f32 = 20.0;
/// Metres by the way a room is seen from the eye's (her lamps' reach), fading over its last share.
const SEEN_REACH: f32 = 40.0;
const SEEN_FADE: f32 = 0.25;

/// Luminance, as the paint's picture and tint come to on average.
pub fn albedo(paint: ShipPaint) -> f32 {
    use ShipPaint as P;
    match paint {
        P::Ceiling | P::House | P::Rail => 0.7,
        P::WhitePanels | P::Plaster | P::PanelledPlaster | P::Strapwork => 0.7,
        P::CabinWall => 0.65,
        P::WallTile => 0.75,
        P::HallLino | P::GymLino => 0.55,
        P::Timbered => 0.5,
        P::FloorTile | P::Chequers => 0.45,
        P::Pine => 0.45,
        P::EngineWall => 0.4,
        P::Deck | P::Tread => 0.35,
        P::HoldWall | P::EngineFloor => 0.3,
        P::HoldFloor | P::OakPanels | P::Oak | P::SaloonLino => 0.25,
        P::CabinFloor | P::QuarryTile | P::HoldLining => 0.2,
        P::SmokingLino | P::SecondLino | P::LoungeCarpet => 0.2,
        P::PlainCarpet => 0.15,
        P::WalnutPanels | P::InlaidPanels | P::Mahogany => 0.12,
        P::Steel | P::Hull | P::FunnelTop | P::Carpet => 0.08,
        P::ReceptionCarpet => 0.08,
        _ => 0.3,
    }
}

/// By area.
pub(crate) fn lining_albedo(lining: &Lining, min: Vec3, max: Vec3) -> f32 {
    let s = max - min;
    let floor = s.x * s.z;
    let walls = 2.0 * (s.x + s.z) * s.y;
    let dado = match lining.dado {
        Some(paint) => {
            let low = (room_lining::DADO_HEIGHT as f32 / s.y.max(1e-3)).min(1.0);
            low * albedo(paint) + (1.0 - low) * albedo(lining.wall)
        }
        None => albedo(lining.wall),
    };
    (floor * (albedo(lining.floor) + albedo(lining.overhead)) + walls * dado)
        / (2.0 * floor + walls).max(1e-3)
}

const DECK_STEP: f64 = 0.4;

/// The highest of each point's lowest deck, so a slot up into a casing stays in (ADR 0072).
fn deck_over(layout: &ShipLayout, overhead: &Overhead, room: &ShipRoom) -> f32 {
    let area = room.area;
    let least = room.floor_height + DECK_LEAST;
    let steps = |size: f64| (size / DECK_STEP).ceil().max(1.0) as usize;
    let (across, along) = (steps(area.size.x), steps(area.size.y));
    let mut highest = f64::NEG_INFINITY;
    for i in 0..across {
        for j in 0..along {
            let at = area.position
                + Vec2::new(
                    area.size.x * (i as f64 + 0.5) / across as f64,
                    area.size.y * (j as f64 + 0.5) / along as f64,
                );
            let lowest = overhead
                .platforms_over(at)
                .into_iter()
                .map(|index| &layout.platforms[index as usize])
                .filter(|platform| !platform.in_a_stair() && platform.contains(at.x, at.y))
                .map(|platform| platform.height - DECK_THICKNESS as f64)
                .filter(|&under| under >= least)
                .fold(f64::INFINITY, f64::min);
            highest = highest.max(lowest);
            if highest == f64::INFINITY {
                return f32::INFINITY;
            }
        }
    }
    highest as f32
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomBox {
    pub room: usize,
    pub min: Vec3,
    pub max: Vec3,
    pub albedo: f32,
}

impl RoomBox {
    fn holds(&self, p: Vec3, slack: f32) -> bool {
        p.cmpge(self.min - Vec3::splat(slack)).all() && p.cmple(self.max + Vec3::splat(slack)).all()
    }

    /// 0 inside.
    pub fn distance(&self, p: Vec3) -> f32 {
        (self.min - p).max(p - self.max).max(Vec3::ZERO).length()
    }

    pub fn middle(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    /// Its corner, and its sides along x and z.
    fn floor(&self) -> [Vec3; 3] {
        let size = self.max - self.min;
        [self.min, Vec3::X * size.x, Vec3::Z * size.z]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beyond {
    Open,
    /// An index of the boxes.
    Room(usize),
}

impl Beyond {
    fn room(self) -> Option<usize> {
        match self {
            Beyond::Room(room) => Some(room),
            Beyond::Open => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    Open,
    /// As far as the pose has it shut (`doors_shut`).
    Leaf(String),
    /// An index of the panes: shut by the sea or its room's water over it.
    Pane(usize),
    /// Shut as built, open once the pose has it given way (`opened`).
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// The box it lets light into.
    pub room: usize,
    pub corner: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub beyond: Beyond,
    /// The share it lets through, open.
    pub through: f32,
    pub gate: Gate,
    /// Metres either side over which the two rooms' light runs together: a seam's, no wall round it.
    pub blend: f32,
}

impl Opening {
    fn open(room: usize, beyond: Beyond, [corner, along, up]: [Vec3; 3]) -> Opening {
        Opening {
            room,
            corner,
            along,
            up,
            beyond,
            through: 1.0,
            gate: Gate::Open,
            blend: 0.0,
        }
    }

    pub fn middle(&self) -> Vec3 {
        self.corner + 0.5 * (self.along + self.up)
    }

    pub fn area(&self) -> f32 {
        self.along.cross(self.up).length()
    }

    fn narrowest(&self) -> f32 {
        self.along.length().min(self.up.length())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownRoom {
    pub min: Vec3,
    pub max: Vec3,
    pub albedo: f32,
    /// A lift's car or shaft: what it holds is in none of the rooms it passes.
    pub apart: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShownOpening {
    pub room: usize,
    pub corner: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    /// `None` the open air, else a shown room.
    pub beyond: Option<usize>,
    pub through: f32,
    pub blend: f32,
}

pub struct RoomDaylight {
    boxes: Vec<RoomBox>,
    openings: Vec<Opening>,
    panes: Vec<Pane>,
    /// Per box, the largest first.
    of_box: Vec<Vec<usize>>,
    /// Her layout's rooms, counted.
    rooms: usize,
    lifts: Vec<LiftLight>,
}

/// A box reached: the metres to it, where the way comes into it, the least let through on it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Way {
    far: f32,
    at: usize,
    from: Vec3,
    open: f32,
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

/// Her boxes in the order they are found: rooms and wells, landings, stairs' trunks, domes.
struct Found<'a> {
    layout: &'a ShipLayout,
    structure: &'a ShipStructure,
    cells: CellMap,
    boxes: Vec<RoomBox>,
    /// (the room under it, its box).
    wells: Vec<(usize, usize)>,
    landings: Range<usize>,
    /// Boxes before the domes'.
    decks: usize,
    /// (its hall, its box).
    domes: Vec<(usize, usize)>,
}

/// In a cell of hers that is no open well.
fn housed(cells: &CellMap, structure: &ShipStructure, at: sim::vec3::Vec3) -> bool {
    let cell = cells.cell_at(at);
    cell != CellMap::NONE && structure.cells[cell as usize].kind != CellKind::OpenWell
}

/// An opening level with a deck, seen from the room on either side of it.
fn both_ways(
    (below, above): (Beyond, Beyond),
    place: [Vec3; 3],
    gate: &Gate,
    blend: f32,
) -> impl Iterator<Item = Opening> + '_ {
    let ways = [(below, above), (above, below)].into_iter();
    ways.filter(|(here, there)| here != there)
        .filter_map(move |(here, there)| {
            Some(Opening {
                gate: gate.clone(),
                blend,
                ..Opening::open(here.room()?, there, place)
            })
        })
}

impl<'a> Found<'a> {
    fn of(layout: &'a Arc<ShipLayout>, structure: &'a Arc<ShipStructure>) -> Found<'a> {
        let cells = CellMap::new(Arc::clone(structure));
        let linings = RoomLining::new(Arc::clone(layout), None);
        let overhead = Overhead::new(layout);
        let shape = HullShape::of(layout);
        let mut boxes = Vec::new();
        for (index, room) in layout.rooms.iter().enumerate() {
            let middle = room.area.get_center();
            let at = sim::vec3::Vec3::new(middle.x, room.floor_height + SIDE_HEIGHT, middle.y);
            if !housed(&cells, structure, at) {
                continue;
            }
            let (mut min, mut max) = box_of(room, &cells);
            max.y = max.y.min(deck_over(layout, &overhead, room));
            (min.z, max.z) = out_to_her_shell(layout, &shape, index, (min, max));
            (min.x, max.x) = out_to_its_ends(layout, &cells, index, (min, max));
            boxes.push(RoomBox {
                room: index,
                min,
                max,
                albedo: lining_albedo(&linings.of_room(index, &cells), min, max),
            });
        }
        let wells = wells(layout, &mut boxes);
        let halls = boxes.len();
        let grand = Grand::of(layout);
        for storey in &grand.storeys {
            boxes.extend(past_its_hall(storey, &boxes));
        }
        let landed = boxes.len();
        let in_her = |p: Vec3| housed(&cells, structure, axes::to_sim(p));
        for (index, ramp) in layout.ramps.iter().enumerate() {
            if !grand.ramp(index) {
                boxes.extend(trunks(layout, ramp, &boxes[..landed], &in_her));
            }
        }
        let decks = boxes.len();
        let mut domes = Vec::new();
        for dome in &grand.domes {
            if let Some((hall, under)) = under_glass(dome, &boxes) {
                domes.push((hall, boxes.len()));
                boxes.push(under);
            }
        }
        Found {
            layout,
            structure,
            cells,
            boxes,
            wells,
            landings: halls..landed,
            decks,
            domes,
        }
    }

    /// A room a deck higher first, as the lit pass looks a room up; None: in her, in no room.
    fn side_of(&self, p: Vec3) -> Option<Beyond> {
        let held = self
            .boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.holds(p, 0.02))
            .min_by(|a, b| {
                let higher = b.1.min.y - a.1.min.y;
                if higher.abs() > FLOOR_OVER {
                    higher.total_cmp(&0.0)
                } else {
                    (a.1.middle() - p)
                        .length_squared()
                        .total_cmp(&(b.1.middle() - p).length_squared())
                }
            })
            .map(|(k, _)| k);
        if let Some(k) = held {
            return Some(Beyond::Room(k));
        }
        (!housed(&self.cells, self.structure, axes::to_sim(p))).then_some(Beyond::Open)
    }

    /// What is just under a point of a deck, and just over it.
    fn sides_of_deck(&self, at: Vec3) -> Option<(Beyond, Beyond)> {
        let below = self.side_of(at - Vec3::Y * SIDE as f32)?;
        let above = self.side_of(at + Vec3::Y * SIDE as f32)?;
        Some((below, above))
    }

    /// A doorway's gap, on the face far from each room it opens.
    fn doorways(&self, openings: &mut Vec<Opening>) {
        for doorway in door_fittings::doorways(self.layout) {
            let middle = (doorway.from + doorway.to) * 0.5;
            let height = doorway.sill + SIDE_HEIGHT;
            let low = axes::point(doorway.point(middle, doorway.low - SIDE, height));
            let high = axes::point(doorway.point(middle, doorway.high + SIDE, height));
            let gate = match doorway.kind {
                Kind::Watertight => {
                    leaf_of(self.structure, &doorway).map_or(Gate::Open, Gate::Leaf)
                }
                _ => Gate::Open,
            };
            let (Some(a), Some(b)) = (self.side_of(low), self.side_of(high)) else {
                continue;
            };
            for (here, there, face) in [(a, b, doorway.high), (b, a, doorway.low)] {
                let Some(room) = here.room() else {
                    continue;
                };
                if there == here {
                    continue;
                }
                let mut corner = axes::point(doorway.point(doorway.from, face, doorway.sill));
                let along = axes::point(doorway.point(doorway.to, face, doorway.sill)) - corner;
                // A gap through several decks lets light only over the height its rooms share.
                let mut low = corner.y;
                let mut high = corner.y + (doorway.head - doorway.sill) as f32;
                for k in [Some(room), there.room()].into_iter().flatten() {
                    low = low.max(self.boxes[k].min.y);
                    high = high.min(self.boxes[k].max.y);
                }
                if high <= low {
                    continue;
                }
                corner.y = low;
                openings.push(Opening {
                    gate: gate.clone(),
                    ..Opening::open(room, there, [corner, along, Vec3::Y * (high - low)])
                });
            }
        }
    }

    /// Down each well, by the openings found round it so far.
    fn down_wells(&self, openings: &mut Vec<Opening>) {
        for &(under, well) in &self.wells {
            let floor = self.boxes[well].floor();
            let [_, along, up] = floor;
            // Lit by the rooms round it, each by its side of it: light is carried one room on alone.
            let round = openings.iter().filter(|o| o.room == well);
            let round: Vec<(Beyond, f32)> = round.map(|o| (o.beyond, o.area())).collect();
            let sides: f32 = round.iter().map(|(_, area)| area).sum();
            let mut ways = vec![(well, Beyond::Room(under), 1.0)];
            ways.extend(round.iter().map(|&(k, area)| (under, k, area / sides)));
            if round.is_empty() {
                ways.push((under, Beyond::Room(well), 1.0));
            }
            openings.extend(ways.into_iter().map(|(room, beyond, through)| Opening {
                through,
                blend: along.x.min(up.z).min(SEAM_BLEND),
                ..Opening::open(room, beyond, floor)
            }));
        }
    }

    fn under_domes(&self, openings: &mut Vec<Opening>) {
        for &(hall, dome) in &self.domes {
            for (room, beyond, through) in [(hall, dome, DRUM_SEEN), (dome, hall, 1.0)] {
                openings.push(Opening {
                    through,
                    ..Opening::open(room, Beyond::Room(beyond), self.boxes[dome].floor())
                });
            }
        }
    }

    fn panes(&self, panes: &[Pane], openings: &mut Vec<Opening>) {
        for (index, pane) in panes.iter().enumerate() {
            let inside = self.side_of(pane.at + pane.inward * SIDE as f32);
            let Some(room) = inside.and_then(Beyond::room) else {
                continue;
            };
            let inward = pane.inward.normalize_or_zero();
            let (across, up) = if inward.y.abs() < 0.9 {
                (Vec3::Y.cross(inward).normalize_or_zero(), Vec3::Y)
            } else {
                (Vec3::X, inward.cross(Vec3::X).normalize_or_zero())
            };
            let along = across * pane.wide;
            let up = up * pane.high;
            let corner = pane.at - 0.5 * (along + up);
            openings.push(Opening {
                through: window_daylight::THROUGH,
                gate: Gate::Pane(index),
                ..Opening::open(room, Beyond::Open, [corner, along, up])
            });
        }
    }

    /// Holes in her decks with nothing drawn over them.
    fn deck_holes(&self, lifts: &[LiftLight], openings: &mut Vec<Opening>) {
        let in_shaft = |at| lifts.iter().any(|lift| lift.holds(at));
        for opening in &self.structure.openings {
            let deck_hole = matches!(
                opening.kind,
                OpeningKind::Hatch | OpeningKind::Stairwell | OpeningKind::Vent | OpeningKind::Open
            );
            if !deck_hole || opening.size.y != 0.0 {
                continue;
            }
            if opening.kind == OpeningKind::Vent && opening.size.x.min(opening.size.z) < VENT_LEAST
            {
                continue;
            }
            let c = opening.centre;
            if in_shaft(c) || covered(self.layout, c.x, c.y, c.z) {
                continue;
            }
            let gate = match opening.starts {
                OpeningStart::Open => Gate::Open,
                OpeningStart::Shut => Gate::Failed(opening.name.clone()),
            };
            let Some((below, above)) = self.sides_of_deck(axes::point(c)) else {
                continue;
            };
            let corner =
                axes::point_of(c.x - opening.size.x * 0.5, c.y, c.z - opening.size.z * 0.5);
            let along = Vec3::X * opening.size.x as f32;
            let up = Vec3::Z * opening.size.z as f32;
            let open = opening.size.x.min(opening.size.z) as f32;
            let blend = if opening.kind == OpeningKind::Stairwell && open >= WELL_LEAST {
                open.min(SEAM_BLEND)
            } else {
                0.0
            };
            let shares = if blend > 0.0 {
                self.shares(below, [corner, along, up])
            } else {
                vec![(below, [corner, along, up])]
            };
            for (below, place) in shares {
                openings.extend(both_ways((below, above), place, &gate, blend));
            }
        }
    }

    /// A landing past its hall's end has its own share of the well over it.
    fn shares(&self, below: Beyond, [corner, along, up]: [Vec3; 3]) -> Vec<(Beyond, [Vec3; 3])> {
        let share = |k: usize| {
            let own = share_of(&self.boxes[k], corner, along, up)?;
            Some((Beyond::Room(k), own))
        };
        let landings = self.landings.clone();
        let mut landings = landings
            .filter(|&k| (self.boxes[k].max.y - corner.y).abs() < SEAM_NEAR)
            .filter_map(share)
            .peekable();
        match below {
            Beyond::Room(hall) if landings.peek().is_some() => {
                share(hall).into_iter().chain(landings).collect()
            }
            _ => vec![(below, [corner, along, up])],
        }
    }

    /// Her data names a stairwell between two cells only: one within a cell is found by its stair.
    fn stairwells(&self, openings: &mut Vec<Opening>) {
        for ramp in &self.layout.ramps {
            let head = ramp.start_height.max(ramp.end_height);
            let Some(hole) = plan_between(ramp, head - UNDER_A_FLOOR, head) else {
                continue;
            };
            let middle = hole.get_center();
            let centre = axes::point_of(middle.x, head, middle.y);
            let sides = self.sides_of_deck(centre);
            let Some((Beyond::Room(below), Beyond::Room(above))) = sides else {
                continue;
            };
            let known =
                |opening: &Opening| opening.room == below && opening.beyond == Beyond::Room(above);
            let well = self.wells.contains(&(below, above));
            if below == above || well || openings.iter().any(known) {
                continue;
            }
            let place = [
                axes::point_of(hole.position.x, head, hole.position.y),
                Vec3::X * hole.size.x as f32,
                Vec3::Z * hole.size.y as f32,
            ];
            let sides = (Beyond::Room(below), Beyond::Room(above));
            openings.extend(both_ways(sides, place, &Gate::Open, 0.0));
        }
    }
}

impl RoomDaylight {
    pub fn new(layout: &Arc<ShipLayout>, panes: Vec<Pane>) -> RoomDaylight {
        let Some(structure) = &layout.structure else {
            return RoomDaylight::none(panes);
        };
        let found = Found::of(layout, structure);
        let lifts = LiftLight::all(layout, |at| found.side_of(at)?.room());
        let mut openings = Vec::new();
        found.doorways(&mut openings);
        seams(layout, &found.boxes[..found.decks], &mut openings);
        found.down_wells(&mut openings);
        found.under_domes(&mut openings);
        found.panes(&panes, &mut openings);
        found.deck_holes(&lifts, &mut openings);
        found.stairwells(&mut openings);

        let boxes = found.boxes;
        let mut of_box = vec![Vec::new(); boxes.len()];
        for (index, opening) in openings.iter().enumerate() {
            of_box[opening.room].push(index);
        }
        for list in &mut of_box {
            list.sort_by(|&a, &b| {
                openings[b]
                    .area()
                    .total_cmp(&openings[a].area())
                    .then(a.cmp(&b))
            });
        }
        RoomDaylight {
            boxes,
            openings,
            panes,
            of_box,
            rooms: layout.rooms.len(),
            lifts,
        }
    }

    fn none(panes: Vec<Pane>) -> RoomDaylight {
        RoomDaylight {
            boxes: Vec::new(),
            openings: Vec::new(),
            panes,
            of_box: Vec::new(),
            rooms: 0,
            lifts: Vec::new(),
        }
    }

    pub fn boxes(&self) -> &[RoomBox] {
        &self.boxes
    }

    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    pub(crate) fn lifts(&self) -> &[LiftLight] {
        &self.lifts
    }

    /// The openings that light a box, the largest first.
    pub(crate) fn of(&self, at: usize) -> impl Iterator<Item = &Opening> {
        let largest = self.of_box[at].iter().take(MOST_OPENINGS);
        largest.map(|&index| &self.openings[index])
    }

    /// Each box's, as its room is lined.
    pub(crate) fn linings(&self, layout: &Arc<ShipLayout>) -> Vec<Lining> {
        let Some(structure) = layout.structure.clone() else {
            return Vec::new();
        };
        let cells = CellMap::new(structure);
        let linings = RoomLining::new(Arc::clone(layout), None);
        self.boxes
            .iter()
            .map(|b| linings.of_room(b.room, &cells))
            .collect()
    }

    pub(crate) fn letting(&self, pose: &ShipPose, opening: &Opening) -> f32 {
        let open = match &opening.gate {
            Gate::Open => 1.0,
            Gate::Leaf(name) => 1.0 - pose.doors_shut.get(name).copied().unwrap_or(0.0) as f32,
            Gate::Pane(index) => {
                if window_daylight::dry(pose, &self.panes[*index]) {
                    1.0
                } else {
                    0.0
                }
            }
            Gate::Failed(name) => {
                if pose.opened.get(name).copied().unwrap_or(0) >= 2 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        if open <= 0.0 {
            return 0.0;
        }
        if opening.beyond == Beyond::Open
            && pose.world_height(axes::to_sim(opening.middle())) <= 0.0
        {
            return 0.0;
        }
        open.clamp(0.0, 1.0) * opening.through
    }

    /// For `Renderer::set_rooms`; `eye` in her ship space.
    pub fn show(&self, pose: &ShipPose, eye: Vec3) -> (Vec<ShownRoom>, Vec<ShownOpening>) {
        let lifts = self.lifts.iter().filter(|lift| lift.distance(eye) < REACH);
        let lifts: Vec<&LiftLight> = lifts.collect();
        let mut rooms: Vec<ShownRoom> = lifts.iter().flat_map(|lift| lift.boxes(pose)).collect();
        let first = rooms.len();
        let near = self.nearest(pose, eye, MOST - first);
        // MOST rooms at most: walking them is cheap.
        let shown_as = |box_index: usize| {
            let at = near.iter().position(|&k| k == box_index)?;
            Some(first + at)
        };
        rooms.extend(near.iter().map(|&k| {
            let b = &self.boxes[k];
            ShownRoom {
                min: b.min,
                max: b.max,
                albedo: b.albedo,
                apart: false,
            }
        }));
        let mut lit = Vec::new();
        for (shown, &k) in (first..).zip(&near) {
            for opening in self.of(k) {
                let beyond = match opening.beyond {
                    Beyond::Open => None,
                    Beyond::Room(other) => match shown_as(other) {
                        Some(beyond) => Some(beyond),
                        None => continue,
                    },
                };
                let through = self.letting(pose, opening);
                if through <= 0.0 {
                    continue;
                }
                lit.push(ShownOpening {
                    room: shown,
                    corner: opening.corner,
                    along: opening.along,
                    up: opening.up,
                    beyond,
                    through,
                    blend: opening.blend,
                });
            }
        }
        for (k, lift) in lifts.iter().enumerate() {
            lit.extend(lift.gates(pose, 2 * k, shown_as));
        }
        (rooms, lit)
    }

    /// Boxes by the shortest way to them from the eye's, the nearest first; `deck` adds a deck's.
    fn ways(
        &self,
        pose: &ShipPose,
        eye: Vec3,
        most: usize,
        reach: f32,
        deck: impl Fn(&Opening, f32) -> f32,
    ) -> Vec<Way> {
        let mut least = vec![f32::INFINITY; self.boxes.len()];
        let mut done = vec![false; self.boxes.len()];
        let mut next: BinaryHeap<Reverse<Way>> = BinaryHeap::new();
        let held = |b: &RoomBox| b.holds(eye, 0.0);
        let inside = self.boxes.iter().any(held);
        for (at, b) in self.boxes.iter().enumerate() {
            let far = if inside { 0.0 } else { b.distance(eye) };
            if (inside && held(b)) || (!inside && far < EYE_NEAR) {
                least[at] = far;
                next.push(Reverse(Way {
                    far,
                    at,
                    from: eye,
                    open: 1.0,
                }));
            }
        }
        let mut ways = Vec::new();
        while let Some(Reverse(way)) = next.pop() {
            if way.far >= reach || ways.len() >= most {
                break;
            }
            if done[way.at] {
                continue;
            }
            done[way.at] = true;
            for &index in &self.of_box[way.at] {
                let opening = &self.openings[index];
                let Beyond::Room(other) = opening.beyond else {
                    continue;
                };
                if done[other] {
                    continue;
                }
                let letting = self.letting(pose, opening);
                if letting <= 0.0 {
                    continue;
                }
                let through = opening.middle();
                let to = way.far + way.from.distance(through);
                let far = match opening.up.y == 0.0 {
                    true => to + deck(opening, to),
                    false => to,
                };
                if far < least[other] {
                    least[other] = far;
                    next.push(Reverse(Way {
                        far,
                        at: other,
                        from: through,
                        open: way.open.min(letting),
                    }));
                }
            }
            ways.push(way);
        }
        ways
    }

    /// Per room of her layout, 0 to 1: how open the way to it from the eye's room; empty in none.
    pub fn seen(&self, pose: &ShipPose, eye: Vec3) -> Vec<f32> {
        let deck = |hole: &Opening, _: f32| match hole.narrowest() < WELL_LEAST {
            true => STAIR_WAY,
            false => DECK_WAY,
        };
        let ways = self.ways(pose, eye, usize::MAX, SEEN_REACH, deck);
        if ways.is_empty() {
            return Vec::new();
        }
        let mut seen = vec![0.0; self.rooms];
        for way in ways {
            let fade = (SEEN_REACH - way.far) / (SEEN_REACH * SEEN_FADE);
            let room = &mut seen[self.boxes[way.at].room];
            *room = f32::max(*room, way.open * fade.clamp(0.0, 1.0));
        }
        seen
    }

    /// `most` boxes, first those the eye's room opens onto by the shortest way through her openings.
    fn nearest(&self, pose: &ShipPose, eye: Vec3, most: usize) -> Vec<usize> {
        let deck = |_: &Opening, to: f32| (to / DECK_NEAR).min(1.0) * DECK_WAY;
        let ways = self.ways(pose, eye, most, REACH, deck);
        let mut near: Vec<usize> = ways.iter().map(|way| way.at).collect();
        // What is left, to the nearest in a straight line: rooms past a pane or a wall.
        let mut rest: Vec<(f32, usize)> = self
            .boxes
            .iter()
            .enumerate()
            .filter(|(k, _)| !near.contains(k))
            .map(|(k, b)| (b.distance(eye), k))
            .filter(|(d, _)| *d < REACH)
            .collect();
        let rest = first_of(&mut rest, most - near.len(), |a, b| {
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
        });
        near.extend(rest.iter().map(|&(_, k)| k));
        near
    }
}

/// What of a grand staircase stands past the end of its hall, in no room: a box lit as the hall.
fn past_its_hall(storey: &Storey, boxes: &[RoomBox]) -> Option<RoomBox> {
    let over = storey.landing() + SIDE_HEIGHT;
    let at = |x: f64| axes::point_of(x, over, storey.middle);
    let hall = boxes.iter().find(|b| b.holds(at(storey.foot), 0.0))?;
    let landing = at(storey.end() - DEEP * 0.5);
    if boxes.iter().any(|b| b.holds(landing, 0.0)) {
        return None;
    }
    let plan = storey.plan();
    let min = Vec3::new(hall.max.x, hall.min.y, plan.position.y as f32);
    let max = Vec3::new(storey.end() as f32, hall.max.y, plan.end().y as f32);
    Some(RoomBox {
        min,
        max,
        ..hall.clone()
    })
}

/// A stair is looked along by steps this long; less than TRUNK_LEAST of it in no room is a wall's.
const TRUNK_STEP: f64 = 0.1;
const TRUNK_LEAST: f64 = 0.4;
/// Off a stair's end, on the floor it leads to.
const LANDING: f64 = 0.45;

/// What of a stair stands in none of her rooms, on its foot's floor and on its head's (ADR 0412).
fn trunks(
    layout: &ShipLayout,
    ramp: &ShipRamp,
    boxes: &[RoomBox],
    in_her: &dyn Fn(Vec3) -> bool,
) -> Vec<RoomBox> {
    let along_x = ramp.axis == RampAxis::X;
    let run = |area: Rect2| match along_x {
        true => (area.position.x, area.end().x),
        false => (area.position.y, area.end().y),
    };
    let (near, far) = match along_x {
        true => (ramp.area.position.y, ramp.area.end().y),
        false => (ramp.area.position.x, ramp.area.end().x),
    };
    let place = |along: f64, aside: f64, y: f64| match along_x {
        true => axes::point_of(along, y, aside),
        false => axes::point_of(aside, y, along),
    };
    let (low, high) = (ramp.base(), ramp.start_height.max(ramp.end_height));
    let (first, last) = run(ramp.area);
    let ends = [
        (ramp.start_height, first - LANDING),
        (ramp.end_height, last + LANDING),
    ];
    // Of that floor alone: a room under a stairwell reaches up through it.
    let of_floor = |floor: f64| move |b: &&RoomBox| (b.min.y - floor as f32).abs() < FLOOR_OVER;
    let led_to = |(floor, along): (f64, f64)| {
        let off = place(along, (near + far) * 0.5, floor + SIDE_HEIGHT);
        let mut level = boxes.iter().filter(of_floor(floor));
        level.find(|b| b.holds(off, 0.0))
    };
    let lower = usize::from(ramp.end_height < ramp.start_height);
    let mut found = Vec::new();
    for (end, over) in [(lower, low), (1 - lower, high - UNDER_A_FLOOR)] {
        let floor = ends[end].0;
        let Some((from, to)) = plan_between(ramp, over, high).map(run) else {
            continue;
        };
        let middle = |along: f64| place(along, (near + far) * 0.5, floor + SIDE_HEIGHT);
        let mut room = led_to(ends[end]);
        if room.is_none() {
            // A half landing is lit as the room at the other end of the flight.
            let off = axes::to_sim(middle(ends[end].1));
            let mut decks = layout.platforms.iter();
            let landing =
                decks.find(|p| (p.height - floor).abs() < 0.05 && p.contains(off.x, off.z));
            room = landing.and_then(|_| led_to(ends[1 - end]));
            if let (Some(landing), Some(room), true) = (landing, room, floor < high) {
                let (from, to) = (landing.area.position, landing.area.end());
                if in_her(middle(ends[end].1)) {
                    found.push(RoomBox {
                        min: axes::point_of(from.x, floor, from.y),
                        max: axes::point_of(to.x, high, to.y),
                        ..room.clone()
                    });
                }
            }
        }
        let Some(room) = room else {
            continue;
        };
        let reach = (to - from) as f32;
        let level: Vec<&RoomBox> = boxes
            .iter()
            .filter(of_floor(floor))
            .filter(|b| b.distance(middle((from + to) * 0.5)) < reach)
            .collect();
        let held = |p: Vec3| level.iter().find(|b| b.holds(p, 0.0));
        let steps = ((to - from) / TRUNK_STEP).ceil().max(1.0) as usize;
        let at = |index: f64| from + (to - from) * index / steps as f64;
        let mut longest = 0..0;
        let mut start = 0;
        for index in 0..=steps {
            let p = middle(at(index as f64 + 0.5));
            if index < steps && in_her(p) && held(p).is_none() {
                continue;
            }
            if index - start > longest.len() {
                longest = start..index;
            }
            start = index + 1;
        }
        let (from, to) = (at(longest.start as f64), at(longest.end as f64));
        if to - from < TRUNK_LEAST {
            continue;
        }
        let top = if floor < high {
            high
        } else {
            room.max.y as f64
        };
        found.push(RoomBox {
            min: place(from, near, floor),
            max: place(to, far, top),
            ..room.clone()
        });
    }
    found
}

/// A dome's own box over its hall's ceiling, and which box is the hall's.
fn under_glass(dome: &Dome, boxes: &[RoomBox]) -> Option<(usize, RoomBox)> {
    let (from, to) = (dome.opening.position, dome.opening.end());
    let below = axes::point_of(dome.middle.x, dome.ceiling - SIDE, dome.middle.y);
    let hall = boxes.iter().position(|b| b.holds(below, 0.0))?;
    let under = RoomBox {
        min: axes::point_of(from.x, dome.ceiling, from.y),
        max: axes::point_of(to.x, dome.crown, to.y),
        ..boxes[hall].clone()
    };
    Some((hall, under))
}

/// What of a hole in a deck lies over a box: its corner, along her and across her.
fn share_of(under: &RoomBox, corner: Vec3, along: Vec3, up: Vec3) -> Option<[Vec3; 3]> {
    let end = corner + along + up;
    let min = corner.max(under.min);
    let max = end.min(under.max);
    let (long, wide) = (max.x - min.x, max.z - min.z);
    (long > 0.0 && wide > 0.0).then(|| {
        let corner = Vec3::new(min.x, corner.y, min.z);
        [corner, Vec3::X * long, Vec3::Z * wide]
    })
}

/// Least of a room under another's floor, metres either way, for that floor to be its deckhead.
const WELL_ROOM: f32 = 1.0;
/// Share of a room's plan open over it at most: more, and the floor partway up is a gallery.
const WELL_MOST: f32 = 0.5;

/// A room ends under a floor over most of it, its open well a box of its own (ADR 0564).
fn wells(layout: &ShipLayout, boxes: &mut Vec<RoomBox>) -> Vec<(usize, usize)> {
    let rooms = boxes.len();
    let mut found = Vec::new();
    let mut at = 0;
    while at < boxes.len() {
        let floor = floor_partway_up(&boxes[at], &boxes[..rooms]);
        let size = boxes[at].max - boxes[at].min;
        let decked = |y: &f32| {
            let bare = open_at(layout, &boxes[at], *y, &[]);
            let area: f32 = bare.iter().map(|(a, b)| (*b - *a).element_product()).sum();
            area < WELL_MOST * size.x * size.z
        };
        if let Some(y) = floor.filter(decked) {
            let open = open_at(layout, &boxes[at], y, boxes);
            let top = std::mem::replace(&mut boxes[at].max.y, y);
            for (from, to) in open {
                let well = RoomBox {
                    min: Vec3::new(from.x, y, from.y),
                    max: Vec3::new(to.x, top, to.y),
                    ..boxes[at].clone()
                };
                found.push((at, boxes.len()));
                boxes.push(well);
            }
        }
        at += 1;
    }
    found
}

/// The lowest floor of another room's laid over part of a box, partway up it.
fn floor_partway_up(under: &RoomBox, rooms: &[RoomBox]) -> Option<f32> {
    let over = |b: &&RoomBox| {
        let shared = under.max.min(b.max) - under.min.max(b.min);
        b.min.y - under.min.y > SEAM_STEP
            && under.max.y - b.min.y > SEAM_HIGH
            && shared.x > WELL_ROOM
            && shared.z > WELL_ROOM
    };
    let floors = rooms.iter().filter(over).map(|b| b.min.y);
    floors.min_by(f32::total_cmp)
}

/// What of a box's plan has no deck up to a height and no room at it, in rectangles.
fn open_at(
    layout: &ShipLayout,
    under: &RoomBox,
    y: f32,
    boxes: &[RoomBox],
) -> Vec<(glam::Vec2, glam::Vec2)> {
    let (least, most) = (under.min.y + DECK_LEAST as f32, y + SEAM_STEP);
    let decks = layout.platforms.iter().filter(|p| {
        let height = p.height as f32;
        !p.in_a_stair() && height > least && height < most
    });
    let decks = decks
        .map(|p| (p.area.position, p.area.end()))
        .map(|(a, b)| {
            let corner = |v: Vec2| glam::Vec2::new(v.x as f32, v.y as f32);
            (corner(a), corner(b))
        });
    let level = boxes.iter().filter(|b| (b.min.y - y).abs() < SEAM_STEP);
    let level = level.map(|b| {
        let plan = |v: Vec3| glam::Vec2::new(v.x, v.z);
        (plan(b.min), plan(b.max))
    });
    let shut: Vec<(glam::Vec2, glam::Vec2)> = decks.chain(level).collect();
    let cuts = |axis: usize, from: f32, to: f32| {
        let edges = shut.iter().flat_map(|(a, b)| [a[axis], b[axis]]);
        let mut cuts: Vec<f32> = edges.filter(|&c| c > from && c < to).collect();
        cuts.extend([from, to]);
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| *a - *b < 0.01);
        cuts
    };
    let across = cuts(0, under.min.x, under.max.x);
    let along = cuts(1, under.min.z, under.max.z);
    let (wide, deep) = (across.len() - 1, along.len() - 1);
    let mut free = vec![false; wide * deep];
    for i in 0..wide {
        for j in 0..deep {
            let middle = glam::Vec2::new(
                (across[i] + across[i + 1]) * 0.5,
                (along[j] + along[j + 1]) * 0.5,
            );
            let holds = |(a, b): &(glam::Vec2, glam::Vec2)| {
                middle.cmpge(*a).all() && middle.cmple(*b).all()
            };
            free[i * deep + j] = !shut.iter().any(holds);
        }
    }
    let mut found = Vec::new();
    for i in 0..wide {
        for j in 0..deep {
            if !free[i * deep + j] {
                continue;
            }
            let last = (j..deep).take_while(|&k| free[i * deep + k]).count() + j;
            let whole = |k: &usize| (j..last).all(|n| free[k * deep + n]);
            let end = (i..wide).take_while(whole).count() + i;
            for k in i..end {
                free[k * deep + j..k * deep + last].fill(false);
            }
            let (from, to) = (
                glam::Vec2::new(across[i], along[j]),
                glam::Vec2::new(across[end], along[last]),
            );
            if (to - from).min_element() >= SEAM_LEAST {
                found.push((from, to));
            }
        }
    }
    found
}

/// Openings both ways where two rooms meet with no wall between; a doorway's own are kept.
fn seams(layout: &ShipLayout, boxes: &[RoomBox], openings: &mut Vec<Opening>) {
    let mut walls: PlanGrid<usize> = PlanGrid::new(SEAM_SQUARE);
    for (index, blocker) in layout.blockers.iter().enumerate() {
        walls.file(room_walls::plan_of(blocker), index);
    }
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|&a, &b| boxes[a].min.x.total_cmp(&boxes[b].min.x).then(a.cmp(&b)));
    let doorways = openings.len();
    for (i, &first) in order.iter().enumerate() {
        let a = &boxes[first];
        for &second in &order[i + 1..] {
            let b = &boxes[second];
            if b.min.x > a.max.x + SEAM_NEAR {
                break;
            }
            let (low, high) = (a.min.y.max(b.min.y), a.max.y.min(b.max.y));
            if (a.min.y - b.min.y).abs() > SEAM_STEP || high - low < SEAM_HIGH {
                continue;
            }
            for across in [0usize, 2] {
                let along = 2 - across;
                let at = if (a.max[across] - b.min[across]).abs() <= SEAM_NEAR {
                    (a.max[across] + b.min[across]) * 0.5
                } else if (b.max[across] - a.min[across]).abs() <= SEAM_NEAR {
                    (b.max[across] + a.min[across]) * 0.5
                } else {
                    continue;
                };
                let from = a.min[along].max(b.min[along]);
                let to = a.max[along].min(b.max[along]);
                if to - from < SEAM_LEAST {
                    continue;
                }
                let place = |s: f32, y: f32| {
                    let mut p = Vec3::new(0.0, y, 0.0);
                    p[across] = at;
                    p[along] = s;
                    p
                };
                for (from, to) in clear(layout, &walls, across, at, (from, to), low) {
                    let middle = place((from + to) * 0.5, (low + high) * 0.5);
                    // Its doorway, found already between this pair.
                    let known = openings[..doorways].iter().any(|o| {
                        let pair = (o.room == first && o.beyond == Beyond::Room(second))
                            || (o.room == second && o.beyond == Beyond::Room(first));
                        let off = (o.middle() - middle).abs();
                        pair && off[along] <= (to - from) * 0.5 && off[across] <= 2.0 * SEAM_NEAR
                    });
                    if known {
                        continue;
                    }
                    for (room, beyond) in [(first, second), (second, first)] {
                        openings.push(Opening {
                            room,
                            corner: place(from, low),
                            along: place(to, low) - place(from, low),
                            up: Vec3::Y * (high - low),
                            beyond: Beyond::Room(beyond),
                            through: 1.0,
                            gate: Gate::Open,
                            blend: (to - from).clamp(SEAM_BLEND_LEAST, SEAM_BLEND),
                        });
                    }
                }
            }
        }
    }
    end_at_facing_seams(&mut openings[doorways..]);
}

/// Past the seam across the room its light would fall on one side of that seam alone.
fn end_at_facing_seams(seams: &mut [Opening]) {
    let mut of_room: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, seam) in seams.iter().enumerate() {
        of_room.entry(seam.room).or_default().push(index);
    }
    for own in of_room.values() {
        for (i, &first) in own.iter().enumerate() {
            for &second in &own[i + 1..] {
                if let Some(deep) = between(&seams[first], &seams[second]) {
                    for seam in [first, second] {
                        seams[seam].blend = seams[seam].blend.min(deep);
                    }
                }
            }
        }
    }
}

/// Metres between two seams on opposite sides of a room, one before the other.
fn between(a: &Opening, b: &Opening) -> Option<f32> {
    let along = if a.along.x > a.along.z { 0 } else { 2 };
    let deep = (a.corner[2 - along] - b.corner[2 - along]).abs();
    let from = a.corner[along].max(b.corner[along]);
    let to = (a.corner + a.along)[along].min((b.corner + b.along)[along]);
    let faces = b.along[along] > 0.0 && deep > SEAM_NEAR && to - from > -SEAM_BESIDE;
    faces.then_some(deep)
}

/// The stretches of a seam no wall stands on, SEAM_LEAST long at least.
fn clear(
    layout: &ShipLayout,
    walls: &PlanGrid<usize>,
    across: usize,
    at: f32,
    (from, to): (f32, f32),
    floor: f32,
) -> Vec<(f32, f32)> {
    let (at, from, to) = (at as f64, from as f64, to as f64);
    let near = SEAM_NEAR as f64;
    let strip = if across == 0 {
        Rect2::new(Vec2::new(at - near, from), Vec2::new(2.0 * near, to - from))
    } else {
        Rect2::new(Vec2::new(from, at - near), Vec2::new(to - from, 2.0 * near))
    };
    let mut shut: Vec<(f64, f64)> = Vec::new();
    for square in walls.over(strip) {
        for &index in square {
            let blocker = &layout.blockers[index];
            let plan = room_walls::plan_of(blocker);
            let stands = blocker.top >= floor as f64 + SEAM_WALL as f64
                && blocker.bottom <= floor as f64 + SEAM_HIGH as f64
                && !blocker.in_a_stair();
            if !stands || !plan.intersects(strip, true) {
                continue;
            }
            let (low, high) = if across == 0 {
                (plan.position.y, plan.end().y)
            } else {
                (plan.position.x, plan.end().x)
            };
            shut.push((low, high));
        }
    }
    shut.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut free = Vec::new();
    let mut open = from;
    for (low, high) in shut {
        if low - open >= SEAM_LEAST as f64 {
            free.push((open as f32, low.min(to) as f32));
        }
        open = open.max(high);
    }
    if to - open >= SEAM_LEAST as f64 {
        free.push((open as f32, to as f32));
    }
    free
}

fn leaf_of(
    structure: &sim::sinking::ship_structure::ShipStructure,
    doorway: &door_fittings::Doorway,
) -> Option<String> {
    let middle = doorway.point(
        (doorway.from + doorway.to) * 0.5,
        (doorway.low + doorway.high) * 0.5,
        (doorway.sill + doorway.head) * 0.5,
    );
    structure
        .openings
        .iter()
        .filter(|o| o.kind == OpeningKind::WatertightDoor)
        .find(|o| {
            let d = o.centre - middle;
            d.x.abs() < 0.8 && d.z.abs() < 0.8 && d.y.abs() < 1.2
        })
        .map(|o| o.name.clone())
}

/// A deck at its height, or a box standing on it (a hatch's tarpaulined coaming, a skylight).
fn covered(layout: &ShipLayout, x: f64, y: f64, z: f64) -> bool {
    let at = Vec2::new(x, z);
    layout
        .platforms
        .iter()
        .any(|p| (p.height - y).abs() <= COVER_NEAR && p.area.grow(-0.05).has_point(at))
        || layout
            .blockers
            .iter()
            .any(|b| (b.bottom - y).abs() <= COVER_NEAR && b.area.has_point(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lining_is_as_light_as_its_paints_by_their_areas() {
        let plain = Lining::new(
            ShipPaint::CabinWall,
            ShipPaint::CabinWall,
            ShipPaint::CabinWall,
            None,
        );
        let a = lining_albedo(&plain, Vec3::ZERO, Vec3::new(4.0, 2.5, 3.0));
        assert!((a - albedo(ShipPaint::CabinWall)).abs() < 1e-5);
        let dark = lining_albedo(&room_lining::HOLD, Vec3::ZERO, Vec3::new(4.0, 2.5, 3.0));
        assert!(dark < a);
    }

    #[test]
    fn a_box_measures_distance_from_outside_only() {
        let b = RoomBox {
            room: 0,
            min: Vec3::ZERO,
            max: Vec3::ONE,
            albedo: 0.5,
        };
        assert_eq!(b.distance(Vec3::splat(0.5)), 0.0);
        assert!((b.distance(Vec3::new(3.0, 0.5, 0.5)) - 2.0).abs() < 1e-6);
    }
}
