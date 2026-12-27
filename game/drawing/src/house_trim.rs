//! A 1912 steel deckhouse's outside trim, windows (ADR 0043) and roof covering (ADR 0038).

use crate::house_windows::{
    at, faces, is_roof, ports_in, windows, PortLights, CAPPING_DEEP, COAMING_PROUD, ROOF_THICK,
    STRAP_CLEAR,
};
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::traced_lights::Face;
use crate::{axes, on_top, ship_looks};
use glam::Vec3 as GVec3;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use std::ops::Range;

/// A teak skirting (ADR 0038; dark steel before).
pub(crate) const COAMING_HIGH: f32 = 0.22;

pub(crate) const CAPPING_PROUD: f32 = 0.045;
const CAPPING_UNDER: f32 = 0.02;

/// STRAP_CLEAR: how far a strap keeps from a port's middle.
pub(crate) const STRAP_PITCH: f32 = 1.6;
pub(crate) const STRAP_WIDE: f32 = 0.08;
pub(crate) const STRAP_PROUD: f32 = 0.01;

pub(crate) const ROOF_OVER: f32 = 0.07;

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
    let under = if on_top::decked(layout, wall) || on_top::roofs_over(layout, wall) {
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
