//! The faces of her houses' walls, and the lights, ports and windows in each.

use crate::traced_lights::{self, Face};
use crate::{axes, her_measures, her_walls, on_top};
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::ops::Range;

/// Where her data sets no light (`lit`, `ports_in`'s), each room's own: no partition cuts one.
pub fn windows(face: &Face, lit: &[f64], lights: &PortLights) -> Vec<f64> {
    if !face.room || !lit.is_empty() || face.wall.top - face.wall.bottom < WINDOW_WALL {
        return Vec::new();
    }
    let rooms = lights.rooms_behind(face).into_iter();
    let places = rooms.flat_map(evenly);
    places.filter(|&at| !lights.walled_up(face, at)).collect()
}

/// As many as stand `WINDOW_PITCH` apart, in the middle of a room's stretch of wall.
pub(crate) fn evenly(stretch: Range<f64>) -> impl Iterator<Item = f64> {
    let room = stretch.end - stretch.start - 2.0 * PIER;
    let count = (room / WINDOW_PITCH).floor() + 1.0;
    let first = (stretch.start + stretch.end - (count - 1.0) * WINDOW_PITCH) * 0.5;
    (0..count as usize).map(move |index| first + index as f64 * WINDOW_PITCH)
}

/// Joins nothing, so the sinking never breaks it.
pub(crate) fn window_opening(face: &Face, along: f64, name: String) -> ShipOpening {
    let area = face.wall.area;
    let y = face.wall.bottom + WINDOW_UP;
    let (wide, high) = (
        crate::port_parts::WIDE as f64,
        crate::port_parts::HIGH as f64,
    );
    let (centre, size) = if face.along_x {
        (
            Vec3::new(along, y, area.position.y + area.size.y * 0.5),
            Vec3::new(wide, high, 0.0),
        )
    } else {
        (
            Vec3::new(area.position.x + area.size.x * 0.5, y, along),
            Vec3::new(0.0, high, wide),
        )
    };
    ShipOpening {
        name,
        kind: OpeningKind::Window,
        centre,
        size,
        ..ShipOpening::default()
    }
}

/// Every window hung where her data sets no light, with its wall's place among her blockers.
pub(crate) fn house_windows(
    layout: &ShipLayout,
    indoors: &dyn Fn(GVec3) -> bool,
) -> Vec<(ShipOpening, usize, bool)> {
    let lights = PortLights::new(layout);
    let mut made = Vec::new();
    for (index, wall) in layout.blockers.iter().enumerate() {
        for face in faces(wall, Some(indoors)) {
            if traced_lights::lines_her_side(layout, &face) {
                continue;
            }
            let lit = ports_in(&face, &lights);
            for (count, along) in windows(&face, &lit, &lights).into_iter().enumerate() {
                let name = format!("house window {index} {} {count}", face.side);
                made.push((window_opening(&face, along, name), index, face.along_x));
            }
        }
    }
    made
}

pub(crate) const COAMING_PROUD: f32 = 0.03;
pub(crate) const STRAP_CLEAR: f32 = 0.45;

/// For faces with no light of her data's; the window is the kit's frame at its own size.
pub(crate) const WINDOW_UP: f64 = 1.44;
pub(crate) const WINDOW_PITCH: f64 = 1.6;
pub(crate) const WINDOW_END: f64 = 0.75;

/// From a partition to the middle of the window beside it, at least.
pub const PIER: f64 = 0.6;
pub(crate) const WINDOW_WALL: f64 = 2.0;

/// The room whose plates a window would spoil.
const WINDOWLESS: &str = "darkroom";

/// From a wall's outer face to the edge of the room it stands round, at most.
pub(crate) const BACKED: f64 = 0.45;
pub const ROOF_THICK: f32 = 0.05;

/// How far out of a face the open-air probe lies; SHORTEST: the least face trimmed.
pub const PROBE: f32 = 0.3;
pub(crate) const SHORTEST: f32 = 0.6;

/// Unity's `PortFittings.Reach`.
pub(crate) const PORT_REACH: f64 = 0.26;

/// A room-high wall's faces with a room behind and open air before; a casing's open-air faces.
pub fn faces(wall: &ShipBlocker, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Face> {
    let mut faces = Vec::new();
    let Some(indoors) = indoors else {
        return faces;
    };
    if wall.shape != BlockerShape::Box
        || wall.top - wall.bottom < her_measures::GEAR_HEIGHT as f64
        || wall.bottom < -0.01
    {
        return faces;
    }
    if !her_walls::is_wall(wall) {
        let area = wall.area;
        let height = wall.bottom + (wall.top - wall.bottom) * 0.5;
        for along_x in [true, false] {
            let (from, to, low, high) = if along_x {
                (area.position.x, area.end().x, area.position.y, area.end().y)
            } else {
                (area.position.y, area.end().y, area.position.x, area.end().x)
            };
            if to - from < SHORTEST as f64 {
                continue;
            }
            for side in [-1, 1] {
                let plane = if side < 0 { low } else { high };
                let before = at(
                    along_x,
                    (from + to) * 0.5,
                    height,
                    plane + side as f64 * PROBE as f64,
                );
                if !indoors(before) {
                    faces.push(Face {
                        wall: wall.clone(),
                        along_x,
                        side,
                        plane,
                        from,
                        to,
                        room: false,
                    });
                }
            }
        }
        return faces;
    }
    let area = wall.area;
    let along_x = area.size.x >= area.size.y;
    let (from, to) = area.span(along_x);
    if to - from < SHORTEST as f64 {
        return faces;
    }
    let middle = (from + to) * 0.5;
    let height = wall.bottom + (wall.top - wall.bottom) * 0.5;
    for side in [-1, 1] {
        let (low, high) = if along_x {
            (area.position.y, area.end().y)
        } else {
            (area.position.x, area.end().x)
        };
        let plane = if side < 0 { low } else { high };
        let other = if side < 0 { high } else { low };
        let before = at(along_x, middle, height, plane + side as f64 * PROBE as f64);
        let behind = at(along_x, middle, height, other - side as f64 * PROBE as f64);
        if !indoors(before) && indoors(behind) {
            faces.push(Face {
                wall: wall.clone(),
                along_x,
                side,
                plane,
                from,
                to,
                room: true,
            });
        }
    }
    faces
}

/// In her structure's order.
pub fn ports_in(face: &Face, lights: &PortLights) -> Vec<f64> {
    let clear = STRAP_CLEAR as f64;
    lights
        .across(if face.along_x { 2 } else { 0 })
        .iter()
        .filter_map(|centre| {
            let plane = if face.along_x { centre.z } else { centre.x };
            let at = if face.along_x { centre.x } else { centre.z };
            ((plane - face.plane).abs() <= PORT_REACH
                && at >= face.from - clear
                && at <= face.to + clear
                && centre.y > face.wall.bottom
                && centre.y < face.wall.top)
                .then_some(at)
        })
        .collect()
}

/// Worked out once per piece and never changed, so her body's workers read it at once.
#[derive(Clone, Debug, Default)]
pub struct PortLights {
    across_x: Vec<Vec3>,
    across_z: Vec<Vec3>,
    /// Every room's plan and floor: what a wall's windows are set out by.
    rooms: Vec<(Rect2, f64)>,
    /// The plan, foot and top of every wall and casing as high as one with windows.
    walls: Vec<(Rect2, f64, f64)>,
}

/// Of a porthole or a window: whether the first, and 2 looking to a side, 0 fore or aft.
pub(crate) fn lit_through(opening: &ShipOpening) -> Option<(bool, i32)> {
    let porthole = opening.kind == OpeningKind::Porthole;
    let across = opening.facing();
    ((porthole || opening.kind == OpeningKind::Window) && (across == 0 || across == 2))
        .then_some((porthole, across))
}

impl PortLights {
    pub fn new(layout: &ShipLayout) -> PortLights {
        let rooms = layout.rooms.iter().filter(|room| room.name != WINDOWLESS);
        let walls = layout.blockers.iter().filter(|b| {
            b.shape == BlockerShape::Box && b.top - b.bottom >= WINDOW_WALL && b.name.is_empty()
        });
        let mut lights = PortLights {
            rooms: rooms.map(|room| (room.area, room.floor_height)).collect(),
            walls: walls.map(|b| (b.area, b.bottom, b.top)).collect(),
            ..PortLights::default()
        };
        for opening in layout.structure.iter().flat_map(|s| &s.openings) {
            let Some((porthole, across)) = lit_through(opening) else {
                continue;
            };
            let into = if across == 0 {
                &mut lights.across_x
            } else {
                &mut lights.across_z
            };
            if porthole {
                into.extend(ports(layout, opening).iter().map(|port| port.centre));
            } else {
                into.push(opening.centre);
            }
        }
        lights
    }

    /// What of a face each room behind it takes, from its low end.
    fn rooms_behind(&self, face: &Face) -> Vec<Range<f64>> {
        let mut behind: Vec<Range<f64>> = (self.rooms.iter())
            .filter(|(_, floor)| (floor - face.wall.bottom).abs() < 0.3)
            .filter_map(|(area, _)| {
                let (low, high) = (area.position, area.end());
                let (across, along) = if face.along_x {
                    ([low.y, high.y], low.x..high.x)
                } else {
                    ([low.x, high.x], low.y..high.y)
                };
                let side = across[usize::from(face.side > 0)];
                let into = (face.plane - side) * f64::from(face.side);
                let taken = along.start.max(face.from)..along.end.min(face.to);
                ((-0.1..BACKED).contains(&into) && !taken.is_empty()).then_some(taken)
            })
            .collect();
        behind.sort_by(|a, b| a.start.total_cmp(&b.start));
        behind
    }

    /// Whether a window there would look at bare plate, a wall's thickness off.
    fn walled_up(&self, face: &Face, along: f64) -> bool {
        let before = face.plane + f64::from(face.side) * f64::from(PROBE);
        let before = if face.along_x {
            Vec2::new(along, before)
        } else {
            Vec2::new(before, along)
        };
        let up = face.wall.bottom + WINDOW_UP;
        let mut walls = self.walls.iter();
        walls.any(|&(plan, foot, top)| foot < up && top > up && plan.has_point(before))
    }

    /// `axis`: 0 her length's, 2 her breadth's.
    pub fn across(&self, axis: usize) -> &[Vec3] {
        if axis == 0 {
            &self.across_x
        } else {
            &self.across_z
        }
    }
}

/// A casing nobody walks on, open to the sky; a roof borne on walls is planked already (`rim`).
pub fn is_roof(layout: &ShipLayout, wall: &ShipBlocker, indoors: &dyn Fn(GVec3) -> bool) -> bool {
    if wall.shape != BlockerShape::Box || her_walls::is_wall(wall) || wall.bottom < -0.01 {
        return false;
    }
    if wall.top - wall.bottom < her_measures::GEAR_HEIGHT as f64
        || on_top::decked(layout, wall)
        || on_top::roofed(layout, wall)
    {
        return false;
    }
    let area = wall.area;
    let over = axes::point_of(
        area.position.x + area.size.x * 0.5,
        wall.top + PROBE as f64,
        area.position.y + area.size.y * 0.5,
    );
    !indoors(over)
}

/// Where her builders drew them, else as many as its flow area holds; one facing up or down whole.
pub fn ports(layout: &ShipLayout, opening: &ShipOpening) -> Vec<ShipOpening> {
    let across = opening.facing();
    if across != 0 && across != 2 {
        return vec![opening.clone()];
    }
    if let Some(traced) = traced_lights::ports_of(layout, opening) {
        return traced;
    }
    let along = (2 - across) as usize;
    let glass = PORT_GLASS as f64;
    let port = std::f64::consts::PI * glass * glass * 0.25;
    let count = ((opening.flow_area() / port).round_ties_even() as i32).max(1);
    let length = opening.size[along];
    let wide = opening.size.y.min(length / count as f64);
    (0..count)
        .map(|index| {
            let mut one = opening.copy();
            let at = opening.centre[along] + length * ((index as f64 + 0.5) / count as f64 - 0.5);
            if along == 0 {
                one.centre = Vec3::new(at, opening.centre.y, opening.centre.z);
                one.size = Vec3::new(wide, opening.size.y, 0.0);
            } else {
                one.centre = Vec3::new(opening.centre.x, opening.centre.y, at);
                one.size = Vec3::new(0.0, opening.size.y, wide);
            }
            one.area = 0.0;
            one
        })
        .collect()
}

/// Unity's `PortFittings.Glass`, a float.
pub(crate) const PORT_GLASS: f32 = 0.32;

/// In the engine's axes.
pub(crate) fn at(along_x: bool, along: f64, height: f64, across: f64) -> GVec3 {
    if along_x {
        axes::point_of(along, height, across)
    } else {
        axes::point_of(across, height, along)
    }
}

pub(crate) const CAPPING_DEEP: f32 = 0.09;
