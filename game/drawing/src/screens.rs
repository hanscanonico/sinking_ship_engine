//! Her walls of windows, plate cut through: A deck's promenade screen, her bridge (ADR 0385).

use crate::axes;
use crate::bulwark::{self, Line};
use crate::mesh_builder::MeshBuilder;
use crate::paint::ShipPaint;
use crate::ship_looks;
use crate::traced_lights;
use glam::Vec3;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;

pub const PROMENADE: &str = "promenade screen";
pub const BRIDGE_FRONT: &str = "bridge front";
pub const BRIDGE_SIDE: &str = "bridge side";
pub const BRIDGE_ROOF: &str = "bridge roof";

/// Her bridge's windows, in metres: sill and head over its deck, how wide, how far apart.
const BRIDGE_SILL: f64 = 1.25;
const BRIDGE_HEAD: f64 = 2.05;
const BRIDGE_WIDE: f64 = 0.66;
const BRIDGE_EVERY: f64 = 0.92;
const BRIDGE_ACROSS: usize = 9;

/// The ledge along the foot of its front, over the deck's edge: up the wall, and out.
const FOOT_OVER: f32 = 0.04;
const FOOT_OUT: f32 = 0.055;

/// Its roof's edge: how thick, how far its lip stands over the planks, its moulding's height.
const ROOF_EDGE: f64 = 0.05;
const ROOF_LIP: f64 = 0.03;
const ROOF_MOULDING: f64 = 0.07;
const BEAM_EVERY: f64 = 0.92;
const BEAM_HALF: f64 = 0.045;
const BEAM_DEEP: f64 = 0.11;
/// A room whose floor is this near under the roof is ceiled by it.
const OVER_ROOM: f64 = 3.5;

/// A window's hole in a screen, along the wall and up from its foot, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub along: [f32; 2],
    pub rise: [f32; 2],
}

/// Where a screen's window is hung: its middle, the way outboard, and its hole's size.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    /// `PROMENADE`, or one of her bridge's.
    pub wall: &'static str,
    pub middle: Vec3,
    pub out: Vec3,
    pub wide: f32,
    pub deep: f32,
    pub high: f32,
}

/// The name of a wall of windows, None for any other blocker.
fn wall(blocker: &ShipBlocker) -> Option<&'static str> {
    [PROMENADE, BRIDGE_FRONT, BRIDGE_SIDE]
        .into_iter()
        .find(|wall| blocker.name == *wall)
}

pub fn is_one(blocker: &ShipBlocker) -> bool {
    wall(blocker).is_some() || blocker.name == BRIDGE_ROOF
}

/// Whether her bridge's roof lies over a wall up to its planks, which the wall's top would show in.
pub fn roofs_over(layout: &ShipLayout, wall: &ShipBlocker) -> bool {
    layout.blockers.iter().any(|roof| {
        roof.name == BRIDGE_ROOF
            && !std::ptr::eq(roof, wall)
            && (roof.top - wall.top).abs() < 0.01
            && roof.area.grow(0.01).encloses(wall.area)
    })
}

/// Down the middle of the wall, from its foot; and half its thickness.
fn line(blocker: &ShipBlocker) -> (Line, f32) {
    let area = blocker.area;
    let middle = area.get_center();
    let along_x = area.size.x >= area.size.y;
    let (from, to) = if along_x {
        (
            axes::point_of(area.position.x, blocker.bottom, middle.y),
            axes::point_of(area.end().x, blocker.bottom, middle.y),
        )
    } else {
        (
            axes::point_of(middle.x, blocker.bottom, area.position.y),
            axes::point_of(middle.x, blocker.bottom, area.end().y),
        )
    };
    let out = if along_x {
        axes::STARBOARD * if middle.y < 0.0 { -1.0 } else { 1.0 }
    } else {
        axes::BOW
    };
    let length = (to - from).length();
    let line = Line {
        from,
        along: (to - from) / length,
        out,
        length,
    };
    (line, area.size.x.min(area.size.y) as f32 * 0.5)
}

/// Those that fall on this piece of the wall; one across its end is cut there.
pub fn holes(layout: &ShipLayout, blocker: &ShipBlocker) -> Vec<Hole> {
    let area = blocker.area;
    if blocker.name == PROMENADE {
        let Some(lights) = traced_lights::of(layout) else {
            return Vec::new();
        };
        return lights
            .screen
            .iter()
            .filter(|w| w.x + w.wide * 0.5 > area.position.x && w.x - w.wide * 0.5 < area.end().x)
            .map(|w| {
                let along = |x: f64| x.clamp(area.position.x, area.end().x) - area.position.x;
                Hole {
                    along: [
                        along(w.x - w.wide * 0.5) as f32,
                        along(w.x + w.wide * 0.5) as f32,
                    ],
                    rise: [
                        (w.y - w.high * 0.5 - blocker.bottom) as f32,
                        (w.y + w.high * 0.5 - blocker.bottom) as f32,
                    ],
                }
            })
            .collect();
    }
    let (length, across) = if blocker.name == BRIDGE_FRONT {
        (area.size.y, BRIDGE_ACROSS)
    } else {
        (area.size.x, 1)
    };
    (0..across)
        .map(|k| {
            let middle = length * 0.5 + (k as f64 - (across - 1) as f64 * 0.5) * BRIDGE_EVERY;
            Hole {
                along: [
                    (middle - BRIDGE_WIDE * 0.5) as f32,
                    (middle + BRIDGE_WIDE * 0.5) as f32,
                ],
                rise: [BRIDGE_SILL as f32, BRIDGE_HEAD as f32],
            }
        })
        .collect()
}

/// A window where its hole begins, so one across two pieces of the wall is hung once.
pub fn windows(layout: &ShipLayout) -> Vec<Window> {
    let mut windows = Vec::new();
    for blocker in &layout.blockers {
        let Some(wall) = wall(blocker) else {
            continue;
        };
        let (line, half) = line(blocker);
        let traced = (wall == PROMENADE)
            .then(|| traced_lights::of(layout))
            .flatten();
        for hole in holes(layout, blocker) {
            let mut along = hole.along;
            if let Some(light) = traced.and_then(|t| t.screen.first()) {
                let wide = light.wide as f32;
                if along[1] - along[0] < wide - 1e-3 {
                    if along[0] <= 1e-4 {
                        continue;
                    }
                    along[1] = along[0] + wide;
                }
            }
            windows.push(Window {
                wall,
                middle: line.at(
                    (along[0] + along[1]) * 0.5,
                    (hole.rise[0] + hole.rise[1]) * 0.5,
                    0.0,
                ),
                out: line.out,
                wide: along[1] - along[0],
                deep: half * 2.0,
                high: hole.rise[1] - hole.rise[0],
            });
        }
    }
    windows
}

/// The sweep on this piece of the wall, foot to head along it.
fn swept(layout: &ShipLayout, blocker: &ShipBlocker) -> Option<[f32; 2]> {
    if blocker.name != PROMENADE {
        return None;
    }
    let area = blocker.area;
    let looks = ship_looks::of(&layout.resource_name).bulwarks.as_ref()?;
    let deck = layout
        .platforms
        .iter()
        .find(|p| (p.height - blocker.bottom).abs() < 1e-3 && p.area.intersects(area, false))?;
    let mut sweeps = looks.sweeps.iter().map(|sweep| sweep.on);
    let sweep = sweeps.find(|on| {
        on.deck == deck.name
            && (area.position.x - 1e-3..=area.end().x + 1e-3).contains(&on.from)
            && (area.position.x..=area.end().x).contains(&on.to)
    })?;
    Some([sweep.from, sweep.to].map(|x| (x - area.position.x) as f32))
}

/// Her navigating bridge's: planked over, white under, on beams across where no room is beneath.
fn roof(mesh: &mut MeshBuilder, layout: &ShipLayout, blocker: &ShipBlocker) {
    let (area, white) = (blocker.area, ShipPaint::House.index());
    let (from, to) = (area.position, area.end());
    let corner = |x: f64, z: f64, y: f64| axes::point_of(x, y, z);
    for (paint, y, facing) in [
        (ShipPaint::Deck, blocker.top, Vec3::Y),
        (ShipPaint::House, blocker.bottom, Vec3::NEG_Y),
    ] {
        mesh.quad(
            paint.index(),
            corner(from.x, from.y, y),
            corner(to.x, from.y, y),
            corner(to.x, to.y, y),
            corner(from.x, to.y, y),
            facing,
        );
    }
    // Its edge, and a moulding along the foot of it.
    for (out, low, high) in [
        (0.0, blocker.bottom, blocker.top + ROOF_LIP),
        (ROOF_LIP, blocker.bottom, blocker.bottom + ROOF_MOULDING),
    ] {
        let grown = area.grow(out);
        let (a, b) = (grown.position, grown.end());
        for (x0, x1, z0, z1) in [
            (a.x, b.x, a.y, a.y + ROOF_EDGE),
            (a.x, b.x, b.y - ROOF_EDGE, b.y),
            (a.x, a.x + ROOF_EDGE, a.y, b.y),
            (b.x - ROOF_EDGE, b.x, a.y, b.y),
        ] {
            mesh.cuboid(white, corner(x0, z0, low), corner(x1, z1, high));
        }
    }
    let open = layout
        .rooms
        .iter()
        .filter(|room| {
            let over = blocker.bottom - room.floor_height;
            (0.0..OVER_ROOM).contains(&over) && room.area.intersects(area, false)
        })
        .fold(from.x, |x, room| x.max(room.area.end().x));
    let beams = ((to.x - open) / BEAM_EVERY).floor() as usize;
    for beam in 1..beams {
        let x = to.x - beam as f64 * BEAM_EVERY;
        mesh.cuboid(
            white,
            corner(
                x - BEAM_HALF,
                from.y + ROOF_EDGE,
                blocker.bottom - BEAM_DEEP,
            ),
            corner(x + BEAM_HALF, to.y - ROOF_EDGE, blocker.bottom),
        );
    }
}

pub fn draw(mesh: &mut MeshBuilder, layout: &ShipLayout, blocker: &ShipBlocker) {
    if blocker.name == BRIDGE_ROOF {
        roof(mesh, layout, blocker);
        return;
    }
    let (line, half) = line(blocker);
    let top = (blocker.top - blocker.bottom) as f32;
    let mut run = [0.0, line.length];
    if let Some(ends) = swept(layout, blocker) {
        let [foot, head] = ends;
        bulwark::sweep(mesh, &line, None, ends, [0.0, bulwark::HIGH, top], half);
        if head > foot {
            run[0] = head;
        } else {
            run[1] = head;
        }
    }
    let mut holes = holes(layout, blocker);
    holes.sort_by(|a, b| a.along[0].total_cmp(&b.along[0]));
    let mut at = run[0];
    for hole in &holes {
        let [from, to] = hole.along.map(|a| a.clamp(run[0], run[1]));
        if to - from < 1e-3 {
            continue;
        }
        both(mesh, &line, [at, from], [0.0, top], half);
        both(mesh, &line, [from, to], [0.0, hole.rise[0]], half);
        both(mesh, &line, [from, to], [hole.rise[1], top], half);
        reveal(mesh, &line, [from, to], hole, half);
        at = to;
    }
    both(mesh, &line, [at, run[1]], [0.0, top], half);
    for (side, end) in run.into_iter().enumerate() {
        if end > 1e-3 && end < line.length - 1e-3 {
            continue;
        }
        let way = if side == 0 { -1.0 } else { 1.0 };
        let cut = holes.iter().find(|h| (h.along[side] - end).abs() < 1e-3);
        let (sill, head) = cut.map_or((top, top), |hole| (hole.rise[0], hole.rise[1]));
        for [low, high] in [[0.0, sill], [head, top]] {
            if high - low > 1e-3 {
                mesh.quad(
                    ShipPaint::House.index(),
                    line.at(end, low, -half),
                    line.at(end, low, half),
                    line.at(end, high, half),
                    line.at(end, high, -half),
                    line.along * way,
                );
            }
        }
    }
    if blocker.name == BRIDGE_FRONT {
        // A ledge over the edge of the deck it stands on, in line with the bulwarks beside it.
        let (run, rise) = ([0.0, line.length], [-bulwark::SKIRT, FOOT_OVER]);
        line.boxed(mesh, ShipPaint::House, run, rise, [half, half + FOOT_OUT]);
    }
}

fn both(mesh: &mut MeshBuilder, line: &Line, run: [f32; 2], rise: [f32; 2], half: f32) {
    if run[1] - run[0] < 1e-3 || rise[1] - rise[0] < 1e-3 {
        return;
    }
    for way in [1.0, -1.0] {
        line.plate(mesh, run, rise, half * way, way);
    }
}

/// The plate's edges round a hole; an end cut at a piece's end is open to the next piece.
fn reveal(mesh: &mut MeshBuilder, line: &Line, run: [f32; 2], hole: &Hole, half: f32) {
    let white = ShipPaint::House.index();
    let [low, high] = hole.rise;
    for (rise, facing) in [(low, Vec3::Y), (high, Vec3::NEG_Y)] {
        mesh.quad(
            white,
            line.at(run[0], rise, -half),
            line.at(run[1], rise, -half),
            line.at(run[1], rise, half),
            line.at(run[0], rise, half),
            facing,
        );
    }
    for (at, way) in [(run[0], 1.0), (run[1], -1.0)] {
        if at < 1e-3 || at > line.length - 1e-3 {
            continue;
        }
        mesh.quad(
            white,
            line.at(at, low, -half),
            line.at(at, low, half),
            line.at(at, high, half),
            line.at(at, high, -half),
            line.along * way,
        );
    }
}
