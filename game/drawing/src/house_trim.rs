//! A 1912 steel deckhouse's outside trim, windows (ADR 0043) and roof covering (ADR 0038).

use crate::axes;
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::room_walls;
use crate::screens;
use crate::ship_drawing;
use crate::ship_looks;
use crate::traced_lights;
use glam::Vec3 as GVec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::ops::Range;

/// A teak skirting (ADR 0038; dark steel before).
pub(crate) const COAMING_HIGH: f32 = 0.22;
pub(crate) const COAMING_PROUD: f32 = 0.03;

pub(crate) const CAPPING_DEEP: f32 = 0.09;
pub(crate) const CAPPING_PROUD: f32 = 0.045;
const CAPPING_UNDER: f32 = 0.02;

/// STRAP_CLEAR: how far a strap keeps from a port's middle.
pub(crate) const STRAP_PITCH: f32 = 1.6;
pub(crate) const STRAP_WIDE: f32 = 0.08;
pub(crate) const STRAP_PROUD: f32 = 0.01;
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
const BACKED: f64 = 0.45;

pub const ROOF_THICK: f32 = 0.05;
pub(crate) const ROOF_OVER: f32 = 0.07;

/// How far out of a face the open-air probe lies; SHORTEST: the least face trimmed.
pub const PROBE: f32 = 0.3;
pub(crate) const SHORTEST: f32 = 0.6;

/// Unity's `PortFittings.Reach`.
pub(crate) const PORT_REACH: f64 = 0.26;

/// Unity's `PortFittings.Glass`, a float.
pub(crate) const PORT_GLASS: f32 = 0.32;

#[derive(Clone, Debug)]
pub struct Face {
    pub wall: ShipBlocker,
    /// Runs along her length, looking to a side; else across her, looking fore or aft.
    pub along_x: bool,
    /// ±1 along the axis across the wall.
    pub side: i32,
    pub plane: f64,
    pub from: f64,
    pub to: f64,
    /// Else a casing's, solid.
    pub room: bool,
}

/// A room-high wall's faces with a room behind and open air before; a casing's open-air faces.
pub fn faces(wall: &ShipBlocker, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Face> {
    let mut faces = Vec::new();
    let Some(indoors) = indoors else {
        return faces;
    };
    if wall.shape != BlockerShape::Box
        || wall.top - wall.bottom < ship_drawing::GEAR_HEIGHT as f64
        || wall.bottom < -0.01
    {
        return faces;
    }
    if !room_walls::is_wall(wall) {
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

/// Midway between ports, or STRAP_PITCH apart on a face with none; none near a port or an end.
pub fn straps(face: &Face, ports: &[f64]) -> Vec<f64> {
    let pitch = STRAP_PITCH as f64;
    let wide = STRAP_WIDE as f64;
    let mut tried = Vec::new();
    let mut lights: Vec<f64> = ports
        .iter()
        .copied()
        .filter(|&port| port > face.from && port < face.to)
        .collect();
    if lights.is_empty() {
        let mut at = face.from + pitch * 0.5;
        while at < face.to - wide {
            tried.push(at);
            at += pitch;
        }
    } else {
        lights.sort_by(f64::total_cmp);
        tried.push((face.from + lights[0]) * 0.5);
        for index in 1..lights.len() {
            tried.push((lights[index - 1] + lights[index]) * 0.5);
        }
        tried.push((lights[lights.len() - 1] + face.to) * 0.5);
    }
    tried
        .into_iter()
        .filter(|&at| {
            at > face.from + wide
                && at < face.to - wide
                && ports
                    .iter()
                    .all(|&port| (port - at).abs() > STRAP_CLEAR as f64)
        })
        .collect()
}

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
fn evenly(stretch: Range<f64>) -> impl Iterator<Item = f64> {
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
        crate::port_fittings::WIDE as f64,
        crate::port_fittings::HIGH as f64,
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

#[derive(Clone, Copy)]
pub struct TrimPaints {
    pub coaming: usize,
    pub capping: usize,
    pub plating: usize,
    pub roofing: usize,
    /// The roofing's edge, seen from the deck.
    pub edging: usize,
}

impl TrimPaints {
    /// Trimmed in teak, or white from deck to roof as a liner's photographs show them.
    pub fn of(layout: &ShipLayout) -> TrimPaints {
        let [house, teak, deck] =
            [ShipPaint::House, ShipPaint::Tread, ShipPaint::Deck].map(ShipPaint::index);
        let white = ship_looks::of(&layout.resource_name).white_houses;
        let trim = if white { house } else { teak };
        TrimPaints {
            coaming: trim,
            capping: trim,
            plating: house,
            roofing: deck,
            edging: if white { house } else { deck },
        }
    }
}

/// Port lights worked out here where none are given.
pub fn trim(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    wall: &ShipBlocker,
    paints: TrimPaints,
    lights: Option<&PortLights>,
) {
    let TrimPaints {
        coaming,
        capping,
        plating,
        roofing,
        edging,
    } = paints;
    let indoors = mesh.indoors.clone();
    let indoors = indoors.as_deref().map(|f| f as &dyn Fn(GVec3) -> bool);
    if let Some(indoors) = indoors {
        covering(mesh, layout, wall, [edging, roofing], indoors);
    }
    let faces = faces(wall, indoors);
    if faces.is_empty() {
        return;
    }
    let made;
    let lights = match lights {
        Some(lights) => lights,
        None => {
            made = PortLights::new(layout);
            &made
        }
    };
    let bottom = wall.bottom as f32;
    let top = wall.top as f32;
    // Level with the deck on it, a capping would show through the floor above.
    let under = if ship_drawing::decked(layout, wall) || screens::roofs_over(layout, wall) {
        CAPPING_UNDER
    } else {
        0.0
    };
    let half = STRAP_WIDE as f64 * 0.5;
    for face in &faces {
        let along = face.from..face.to;
        strip(
            mesh,
            coaming,
            face,
            along.clone(),
            bottom..bottom + COAMING_HIGH,
            COAMING_PROUD,
        );
        strip(
            mesh,
            capping,
            face,
            along,
            top - CAPPING_DEEP..top - under,
            CAPPING_PROUD,
        );
        let mut lit = ports_in(face, lights);
        lit.extend(windows(face, &lit, lights));
        if let (false, Some(indoors)) = (face.room, indoors) {
            // A casing's own windows and doors (house_dressing, ADR 0043): no strap across them.
            let dressed = crate::house_dressing::dressing(layout, face, &lit, indoors, &[]);
            let half = crate::house_dressing::DOOR_WIDE * 0.5;
            lit.extend(dressed.windows);
            lit.extend(dressed.ports);
            for at in dressed.doors {
                lit.extend([at - half, at, at + half]);
            }
        }
        for at in straps(face, &lit) {
            strip(
                mesh,
                plating,
                face,
                at - half..at + half,
                bottom + COAMING_HIGH..top - CAPPING_DEEP,
                STRAP_PROUD,
            );
        }
    }
}

/// A casing nobody walks on, open to the sky; a roof borne on walls is planked already (`rim`).
pub fn is_roof(layout: &ShipLayout, wall: &ShipBlocker, indoors: &dyn Fn(GVec3) -> bool) -> bool {
    if wall.shape != BlockerShape::Box || room_walls::is_wall(wall) || wall.bottom < -0.01 {
        return false;
    }
    if wall.top - wall.bottom < ship_drawing::GEAR_HEIGHT as f64
        || ship_drawing::decked(layout, wall)
        || ship_drawing::roofed(layout, wall)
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

fn covering(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    wall: &ShipBlocker,
    [edging, roofing]: [usize; 2],
    indoors: &dyn Fn(GVec3) -> bool,
) {
    if !is_roof(layout, wall, indoors) {
        return;
    }
    let area = wall.area;
    let over = ROOF_OVER as f64;
    let top = wall.top as f32;
    let a = axes::point_of(area.position.x - over, top as f64, area.position.y - over);
    let b = axes::point_of(
        area.end().x + over,
        (top + ROOF_THICK) as f64,
        area.end().y + over,
    );
    mesh.box_topped(edging, roofing, a.min(b), a.max(b));
}

fn strip(
    mesh: &mut MeshBuilder,
    paint: usize,
    face: &Face,
    along: Range<f64>,
    high: Range<f32>,
    proud: f32,
) {
    let (from, to, bottom, top) = (along.start, along.end, high.start, high.end);
    let inner = face.plane;
    let outer = face.plane + face.side as f64 * proud as f64;
    let a = at(face.along_x, from, bottom as f64, inner.min(outer));
    let b = at(face.along_x, to, top as f64, inner.max(outer));
    mesh.cuboid(paint, a.min(b), a.max(b));
}

/// In the engine's axes.
fn at(along_x: bool, along: f64, height: f64, across: f64) -> GVec3 {
    if along_x {
        axes::point_of(along, height, across)
    } else {
        axes::point_of(across, height, along)
    }
}
