//! What a 1912 steel deckhouse shows on its outside, from her data's walls alone (#26)
//! (Unity's `HouseTrim`): on each face of a house's wall that looks out onto the open air from
//! a room inside, a teak skirting (a coaming) along its foot, where the wall meets the deck; a
//! teak capping along its top under the roof's edge; and between them the butt straps the
//! plating is joined by, midway between its port lights or STRAP_PITCH apart, none across a
//! port light or window her data sets in that face. A casing standing on an open deck (a
//! solid box as high as a room, a Titanic's funnel casings and skylights between her boat
//! deck's houses) has the same on each face the open air sees; a house's face that has no
//! light of her data's in it has a row of windows (`windows`, dressed by `port_fittings`) and
//! its straps between them; a casing's face has its straps clear of the windows, ports and doors
//! `house_dressing` sets in it (ADR 0043); and a roof the open air sees has a covering of the
//! deck's planks over it, a little proud of its walls all round (ADR 0038). Drawn by
//! ShipDrawing in her body's mesh, sorted out of doors by the face it stands on; nothing of it
//! is read for the match, and a wall her data does not have gets none.
//!
//! `PortFittings.Ports` and `PortFittings.Reach` (the port fittings' package) are ported here
//! as `ports` and `PORT_REACH`, all this needs of them.

use crate::axes;
use crate::mesh_builder::MeshBuilder;
use crate::room_walls;
use crate::ship_drawing;
use glam::Vec3 as GVec3;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;

/// The coaming, a teak skirting (ADR 0038; dark steel before): how high, how far proud.
pub(crate) const COAMING_HIGH: f32 = 0.22;
pub(crate) const COAMING_PROUD: f32 = 0.03;

/// The capping: how deep under the wall's top, and how far proud.
pub(crate) const CAPPING_DEEP: f32 = 0.09;
pub(crate) const CAPPING_PROUD: f32 = 0.045;

/// The butt straps: how far apart, how wide, how far proud; and how far one keeps from a
/// port's middle.
pub(crate) const STRAP_PITCH: f32 = 1.6;
pub(crate) const STRAP_WIDE: f32 = 0.08;
pub(crate) const STRAP_PROUD: f32 = 0.01;
pub(crate) const STRAP_CLEAR: f32 = 0.45;

/// The windows of a house's face with no light of her data's: their middles over the deck
/// it stands on (her data's own windows'), how far apart, how near the face's ends the
/// outermost stand at most, and how high a wall must be to have them. The window is the
/// kit's frame at its own size (`port_fittings::WIDE`, `HIGH`).
pub(crate) const WINDOW_UP: f64 = 1.44;
pub(crate) const WINDOW_PITCH: f64 = 1.6;
pub const WINDOW_END: f64 = 0.75;
pub(crate) const WINDOW_WALL: f64 = 2.0;

/// A roof's covering: how thick, and how far it stands out past its walls.
pub const ROOF_THICK: f32 = 0.05;
pub(crate) const ROOF_OVER: f32 = 0.07;

/// How far out of a face the point asked whether it looks onto the open air lies, and the
/// least a face is long to be trimmed.
pub const PROBE: f32 = 0.3;
pub(crate) const SHORTEST: f32 = 0.6;

/// How far off a wall's face a port light set in it may stand (Unity's `PortFittings.Reach`).
pub(crate) const PORT_REACH: f64 = 0.26;

/// A porthole's glass across (Unity's `PortFittings.Glass`, a float).
pub(crate) const PORT_GLASS: f32 = 0.32;

/// A trimmed face: the wall it is on, its plane, which way it looks, and its span along it.
#[derive(Clone, Debug)]
pub struct Face {
    pub wall: ShipBlocker,
    /// Whether the face runs along her length (x), looking to a side; else across her,
    /// looking fore or aft.
    pub along_x: bool,
    /// +1 or -1: which way out of the wall the face looks along the axis across it.
    pub side: i32,
    pub plane: f64,
    pub from: f64,
    pub to: f64,
    /// Whether a room lies behind it; else it is a casing's, solid.
    pub room: bool,
}

/// The faces of a wall that are a house's outside: the wall stands on a deck, as high as a
/// room, with a room behind the face and the open air before it. Of a casing (a box thicker
/// than a wall, as high, on a deck): each of its four faces with the open air before it.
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
    let from = if along_x {
        area.position.x
    } else {
        area.position.y
    };
    let to = if along_x { area.end().x } else { area.end().y };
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

/// Where along a face each butt strap stands: on a face with no port light, STRAP_PITCH
/// apart from half a pitch in; on one with, midway between each two ports and between its
/// ends and its outermost ports, as a house's plating is laid between its lights. None within
/// STRAP_CLEAR of a port's middle, nor within a strap's width of an end.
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

/// Where along a house's face its windows stand where her data sets no light in it (`lights`,
/// `ports_in`'s): WINDOW_PITCH apart, centred on it, the outermost no nearer its ends than
/// WINDOW_END; none on a casing's face or a wall lower than WINDOW_WALL.
pub fn windows(face: &Face, lights: &[f64]) -> Vec<f64> {
    if !face.room || !lights.is_empty() || face.wall.top - face.wall.bottom < WINDOW_WALL {
        return Vec::new();
    }
    let room = face.to - face.from - 2.0 * WINDOW_END;
    if room < 0.0 {
        return Vec::new();
    }
    let count = (room / WINDOW_PITCH).floor() as usize + 1;
    let first = (face.from + face.to) * 0.5 - (count - 1) as f64 * WINDOW_PITCH * 0.5;
    (0..count)
        .map(|index| first + index as f64 * WINDOW_PITCH)
        .collect()
}

/// A window of a house's face (`windows`) as an opening of her data's would be: a window the
/// size of the kit's frame, its middle WINDOW_UP over the wall's foot and in the wall's
/// thickness, joining nothing (so the sinking never breaks it).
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

/// Where along a face her port lights and windows (PortLights) stand in it: each one's
/// middle, in her structure's order.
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

/// A porthole's run of ports (Unity's `PortFittings.Ports`): as many as its flow area holds
/// of a port's glass, evenly along its length; an opening that faces up or down whole.
pub fn ports(opening: &ShipOpening) -> Vec<ShipOpening> {
    let across = opening.facing();
    if across != 0 && across != 2 {
        return vec![opening.clone()];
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

/// The middles of her port lights and windows (PortsIn), in her structure's order: each of
/// her portholes' ports apart (PortFittings.Ports), each window whole, filed by the axis
/// across the faces they are set in (ShipOpening.Facing). Worked out once for a piece of her
/// (ShipDrawing.BodyFrame), never changed after, so read by her body's workers at once.
#[derive(Clone, Debug, Default)]
pub struct PortLights {
    across_x: Vec<Vec3>,
    across_z: Vec<Vec3>,
}

impl PortLights {
    pub fn new(structure: Option<&ShipStructure>) -> PortLights {
        let mut lights = PortLights::default();
        for opening in structure.map_or(&[][..], |s| &s.openings[..]) {
            let porthole = opening.kind == OpeningKind::Porthole;
            if !porthole && opening.kind != OpeningKind::Window {
                continue;
            }
            // A face asks only of those across its own axis: one looking to a side (2) or
            // fore or aft (0).
            let across = opening.facing();
            if across != 0 && across != 2 {
                continue;
            }
            let into = if across == 0 {
                &mut lights.across_x
            } else {
                &mut lights.across_z
            };
            if porthole {
                into.extend(ports(opening).iter().map(|port| port.centre));
            } else {
                into.push(opening.centre);
            }
        }
        lights
    }

    /// The middles of those set in faces across an axis (0 her length's, 2 her breadth's),
    /// in order.
    pub fn across(&self, axis: usize) -> &[Vec3] {
        if axis == 0 {
            &self.across_x
        } else {
            &self.across_z
        }
    }
}

/// Draws a wall's trim on each of its faces a house shows the open air, her port lights and
/// windows given (PortLights), or worked out for it where none are; and its roof's covering
/// where it is a roof (`covering`).
#[allow(clippy::too_many_arguments)]
pub fn trim(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    wall: &ShipBlocker,
    coaming: usize,
    capping: usize,
    plating: usize,
    roofing: usize,
    lights: Option<&PortLights>,
) {
    let indoors = mesh.indoors.clone();
    let indoors = indoors.as_deref().map(|f| f as &dyn Fn(GVec3) -> bool);
    if let Some(indoors) = indoors {
        covering(mesh, layout, wall, roofing, indoors);
    }
    let faces = faces(wall, indoors);
    if faces.is_empty() {
        return;
    }
    let made;
    let lights = match lights {
        Some(lights) => lights,
        None => {
            made = PortLights::new(layout.structure.as_deref());
            &made
        }
    };
    let bottom = wall.bottom as f32;
    let top = wall.top as f32;
    let half = STRAP_WIDE as f64 * 0.5;
    for face in &faces {
        strip(
            mesh,
            coaming,
            face,
            face.from,
            face.to,
            bottom,
            bottom + COAMING_HIGH,
            COAMING_PROUD,
        );
        strip(
            mesh,
            capping,
            face,
            face.from,
            face.to,
            top - CAPPING_DEEP,
            top,
            CAPPING_PROUD,
        );
        let mut lit = ports_in(face, lights);
        lit.extend(windows(face, &lit));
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
                at - half,
                at + half,
                bottom + COAMING_HIGH,
                top - CAPPING_DEEP,
                STRAP_PROUD,
            );
        }
    }
}

/// Whether a blocker is a roof the open air sees and nobody walks on: a casing (a box thicker
/// than a wall, as high as a room, standing on a deck) with no deck of hers on it, under no
/// larger roof, and the open air over it. A roof borne on walls is planked already (`rim`).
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

/// A roof's covering (`is_roof`): a slab ROOF_THICK over its top, ROOF_OVER past its walls.
fn covering(
    mesh: &mut MeshBuilder,
    layout: &ShipLayout,
    wall: &ShipBlocker,
    paint: usize,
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
    mesh.cuboid(paint, a.min(b), a.max(b));
}

#[allow(clippy::too_many_arguments)]
fn strip(
    mesh: &mut MeshBuilder,
    paint: usize,
    face: &Face,
    from: f64,
    to: f64,
    bottom: f32,
    top: f32,
    proud: f32,
) {
    let inner = face.plane;
    let outer = face.plane + face.side as f64 * proud as f64;
    let a = at(face.along_x, from, bottom as f64, inner.min(outer));
    let b = at(face.along_x, to, top as f64, inner.max(outer));
    mesh.cuboid(paint, a.min(b), a.max(b));
}

/// A point of her ship space in the engine's axes: so far along a face, so high, at a place
/// across it.
fn at(along_x: bool, along: f64, height: f64, across: f64) -> GVec3 {
    if along_x {
        axes::point_of(along, height, across)
    } else {
        axes::point_of(across, height, along)
    }
}
