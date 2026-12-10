//! The day let into her rooms through their openings, and their own light bounced round them
//! (ADR 0045): doorways, daylit panes, and open hatches and stairwells. Each frame `show(pose,
//! eye)` (ship space) gives the nearest rooms and their open openings for `Renderer::set_rooms`.

use crate::axes;
use crate::door_fittings::{self, Kind};
pub use crate::fittings::Pane;
use crate::lamp_places::Overhead;
use crate::maths::first_of;
use crate::paint::{Lining, ShipPaint};
use crate::room_lining::{self, RoomLining};
use crate::ship_drawing::DECK_THICKNESS;
use crate::window_daylight;
use glam::Vec3;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::vec2::Vec2;
use std::sync::Arc;

/// How many rooms a frame lights (Shoal's MAX_ROOMS), how far from the eye one still is, and
/// how many openings each lets light in by at most (its largest).
pub const MOST: usize = 32;
pub const REACH: f32 = 30.0;
pub(crate) const MOST_OPENINGS: usize = 12;

/// How much higher one room's floor under a point is than another's for the point to be in it,
/// though both boxes hold it (Shoal's `rooms::FLOOR_OVER`): a box reaches up to its cell's top.
pub(crate) const FLOOR_OVER: f32 = 1.0;
/// How far over a room's floor a deck must lie to roof it (a double bottom's tank top is 1.6 m
/// over its floor).
const DECK_LEAST: f64 = 0.5;
/// How far either side of a wall or a deck a room is looked for.
pub(crate) const SIDE: f64 = 0.4;
/// How high over a doorway's sill its sides are looked at.
pub(crate) const SIDE_HEIGHT: f64 = 1.0;
/// A vent smaller than this across lets no light in worth the having (a pipe).
pub(crate) const VENT_LEAST: f64 = 0.3;
/// How near a deck or a cover's foot must lie to a deck opening's height to close it.
pub(crate) const COVER_NEAR: f64 = 0.1;

/// The albedo of a lining's paint, as its picture and tint come to on average (luminance).
pub fn albedo(paint: ShipPaint) -> f32 {
    use ShipPaint as P;
    match paint {
        P::Ceiling | P::House | P::Rail => 0.7,
        P::CabinWall => 0.65,
        P::WallTile => 0.75,
        P::FloorTile => 0.45,
        P::Pine => 0.45,
        P::EngineWall => 0.4,
        P::Deck | P::Tread => 0.35,
        P::HoldWall | P::EngineFloor | P::OakPanelling => 0.3,
        P::HoldFloor => 0.25,
        P::CabinFloor | P::QuarryTile | P::HoldLining => 0.2,
        P::Carpet => 0.15,
        P::Panelling => 0.12,
        P::Steel | P::Hull | P::FunnelTop => 0.08,
        _ => 0.3,
    }
}

/// A box's lining's mean albedo: its floor, its deckhead and its walls (a dado under its rail)
/// by their areas.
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

/// How far apart over a room's plan the deck over it is looked for.
const DECK_STEP: f64 = 0.4;

/// Where a room's box stops, not at its cell's top decks higher (ADR 0072): the highest of the
/// decks over its plan, each point's lowest, so a slot open up into a casing stays in it;
/// infinite where any of it is open to the sky.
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
                .filter(|platform| platform.contains(at.x, at.y))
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

/// One of her rooms as a box of her ship space.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomBox {
    /// Its index among her layout's rooms.
    pub room: usize,
    pub min: Vec3,
    pub max: Vec3,
    pub albedo: f32,
}

impl RoomBox {
    fn holds(&self, p: Vec3, slack: f32) -> bool {
        p.cmpge(self.min - Vec3::splat(slack)).all() && p.cmple(self.max + Vec3::splat(slack)).all()
    }

    /// How far a point is from the box (0 inside).
    pub fn distance(&self, p: Vec3) -> f32 {
        (self.min - p).max(p - self.max).max(Vec3::ZERO).length()
    }

    pub fn middle(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
}

/// What an opening looks out on: the open air, or another room (an index of the boxes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beyond {
    Open,
    Room(usize),
}

/// What shuts an opening.
#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    /// Nothing: open at every pose.
    Open,
    /// A watertight door's leaf, as far as the pose has it shut (`doors_shut`).
    Leaf(String),
    /// A pane of hers (an index of the panes): the sea or its room's water over it.
    Pane(usize),
    /// Shut as built, open once the pose has it given way (`opened`).
    Failed(String),
}

/// An opening of one of her rooms: a rectangle in her ship space.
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
}

impl Opening {
    pub fn middle(&self) -> Vec3 {
        self.corner + 0.5 * (self.along + self.up)
    }

    pub fn area(&self) -> f32 {
        self.along.cross(self.up).length()
    }
}

/// A room lit this frame: its box (ship space) and lining.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownRoom {
    pub min: Vec3,
    pub max: Vec3,
    pub albedo: f32,
}

/// An opening lit this frame: its rectangle (ship space), the shown room it lights, what it
/// looks out on (`None` the open air, else a shown room) and how much it lets through.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownOpening {
    pub room: usize,
    pub corner: Vec3,
    pub along: Vec3,
    pub up: Vec3,
    pub beyond: Option<usize>,
    pub through: f32,
}

/// Her rooms and their openings.
pub struct RoomDaylight {
    boxes: Vec<RoomBox>,
    openings: Vec<Opening>,
    panes: Vec<Pane>,
    /// Per box, its openings, the largest first, MOST_OPENINGS at most.
    of_box: Vec<Vec<usize>>,
}

impl RoomDaylight {
    /// Her rooms and their openings, from her layout and the panes that show the day.
    pub fn new(layout: &Arc<ShipLayout>, panes: Vec<Pane>) -> RoomDaylight {
        let Some(structure) = layout.structure.clone() else {
            return RoomDaylight::none(panes);
        };
        let cells = CellMap::new(Arc::clone(&structure));
        let linings = RoomLining::new(Arc::clone(layout), None);
        let overhead = Overhead::new(layout);
        let mut boxes = Vec::new();
        for (index, room) in layout.rooms.iter().enumerate() {
            let middle = room.area.get_center();
            let at = sim::vec3::Vec3::new(middle.x, room.floor_height + SIDE_HEIGHT, middle.y);
            let cell = cells.cell_at(at);
            if cell == CellMap::NONE || structure.cells[cell as usize].kind == CellKind::OpenWell {
                continue;
            }
            let (min, mut max) = crate::eye_reflection::box_of(room, Some(&cells));
            max.y = max.y.min(deck_over(layout, &overhead, room));
            boxes.push(RoomBox {
                room: index,
                min,
                max,
                albedo: lining_albedo(&linings.of_room(index, &cells), min, max),
            });
        }

        // Which side of a wall or deck a point is on: a room's box (of those holding it, one a
        // deck higher under it first, as the lit pass looks a room up, else the nearest), the
        // open air, or inside her in no room (None).
        let side_of = |p: Vec3| -> Option<Beyond> {
            let held = boxes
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
            let cell = cells.cell_at(axes::to_sim(p));
            if cell == CellMap::NONE || structure.cells[cell as usize].kind == CellKind::OpenWell {
                Some(Beyond::Open)
            } else {
                None
            }
        };

        let mut openings = Vec::new();
        // Doorways: the gap in the wall, on the face far from each room it opens.
        for doorway in door_fittings::doorways(layout) {
            let middle = (doorway.from + doorway.to) * 0.5;
            let height = doorway.sill + SIDE_HEIGHT;
            let low = axes::point(doorway.point(middle, doorway.low - SIDE, height));
            let high = axes::point(doorway.point(middle, doorway.high + SIDE, height));
            let gate = match doorway.kind {
                Kind::Watertight => leaf_of(&structure, &doorway).map_or(Gate::Open, Gate::Leaf),
                _ => Gate::Open,
            };
            let (Some(a), Some(b)) = (side_of(low), side_of(high)) else {
                continue;
            };
            for (here, there, face) in [(a, b, doorway.high), (b, a, doorway.low)] {
                let Beyond::Room(room) = here else {
                    continue;
                };
                if there == here {
                    continue;
                }
                let mut corner = axes::point(doorway.point(doorway.from, face, doorway.sill));
                let along = axes::point(doorway.point(doorway.to, face, doorway.sill)) - corner;
                // A gap open through several decks lets light only over the height the rooms
                // it joins share.
                let mut low = corner.y;
                let mut high = corner.y + (doorway.head - doorway.sill) as f32;
                for k in [
                    Some(room),
                    match there {
                        Beyond::Room(k) => Some(k),
                        Beyond::Open => None,
                    },
                ]
                .into_iter()
                .flatten()
                {
                    low = low.max(boxes[k].min.y);
                    high = high.min(boxes[k].max.y);
                }
                if high <= low {
                    continue;
                }
                corner.y = low;
                openings.push(Opening {
                    room,
                    corner,
                    along,
                    up: Vec3::Y * (high - low),
                    beyond: there,
                    through: 1.0,
                    gate: gate.clone(),
                });
            }
        }

        // Panes that show the day, into the room on their inward side.
        for (index, pane) in panes.iter().enumerate() {
            let Some(Beyond::Room(room)) = side_of(pane.at + pane.inward * SIDE as f32) else {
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
            openings.push(Opening {
                room,
                corner: pane.at - 0.5 * (along + up),
                along,
                up,
                beyond: Beyond::Open,
                through: window_daylight::THROUGH,
                gate: Gate::Pane(index),
            });
        }

        // Openings in her decks: a hatch, a stairwell, a vent, the open top of one cell over
        // another, where nothing is drawn over it.
        for opening in &structure.openings {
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
            if covered(layout, c.x, c.y, c.z) {
                continue;
            }
            let gate = match opening.starts {
                OpeningStart::Open => Gate::Open,
                OpeningStart::Shut => Gate::Failed(opening.name.clone()),
            };
            let centre = axes::point(c);
            let below = side_of(centre - Vec3::Y * SIDE as f32);
            let above = side_of(centre + Vec3::Y * SIDE as f32);
            let (Some(below), Some(above)) = (below, above) else {
                continue;
            };
            let corner =
                axes::point_of(c.x - opening.size.x * 0.5, c.y, c.z - opening.size.z * 0.5);
            let along = Vec3::X * opening.size.x as f32;
            let up = Vec3::Z * opening.size.z as f32;
            for (here, there) in [(below, above), (above, below)] {
                let Beyond::Room(room) = here else {
                    continue;
                };
                if there == here {
                    continue;
                }
                openings.push(Opening {
                    room,
                    corner,
                    along,
                    up,
                    beyond: there,
                    through: 1.0,
                    gate: gate.clone(),
                });
            }
        }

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
            list.truncate(MOST_OPENINGS);
        }
        RoomDaylight {
            boxes,
            openings,
            panes,
            of_box,
        }
    }

    fn none(panes: Vec<Pane>) -> RoomDaylight {
        RoomDaylight {
            boxes: Vec::new(),
            openings: Vec::new(),
            panes,
            of_box: Vec::new(),
        }
    }

    pub fn boxes(&self) -> &[RoomBox] {
        &self.boxes
    }

    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    /// How much of its light an opening lets in at a pose: none under the sea or its room's
    /// water, a watertight door as far as it stands open, one shut as built once it gives way.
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
        // Onto the open air, the sea over it lets no day in.
        if opening.beyond == Beyond::Open
            && pose.world_height(axes::to_sim(opening.middle())) <= 0.0
        {
            return 0.0;
        }
        open.clamp(0.0, 1.0) * opening.through
    }

    /// The rooms nearest the eye (her ship space) within REACH, MOST at most, nearest first,
    /// and their openings that let light in at this pose.
    pub fn show(&self, pose: &ShipPose, eye: Vec3) -> (Vec<ShownRoom>, Vec<ShownOpening>) {
        let mut near: Vec<(f32, usize)> = self
            .boxes
            .iter()
            .enumerate()
            .map(|(k, b)| (b.distance(eye), k))
            .filter(|(d, _)| *d < REACH)
            .collect();
        let near = first_of(&mut near, MOST, |a, b| {
            a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
        });
        // Of MOST rooms at most, a room's place among them is found by walking them.
        let shown_as = |box_index: usize| near.iter().position(|&(_, k)| k == box_index);
        let rooms = near
            .iter()
            .map(|&(_, k)| {
                let b = &self.boxes[k];
                ShownRoom {
                    min: b.min,
                    max: b.max,
                    albedo: b.albedo,
                }
            })
            .collect();
        let mut lit = Vec::new();
        for (shown, &(_, k)) in near.iter().enumerate() {
            for &index in &self.of_box[k] {
                let opening = &self.openings[index];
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
                });
            }
        }
        (rooms, lit)
    }
}

/// The structure's watertight door in a doorway, by name.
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

/// Whether a deck or a cover is drawn over a point of a deck's opening: a deck of hers at its
/// height whose area holds it, or a box (a hatch's coaming under its tarpaulin, a skylight)
/// standing on it.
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
