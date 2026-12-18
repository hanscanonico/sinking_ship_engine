//! The skirting where a fine room's wall meets its floor, in polished wood.

use crate::axes;
use crate::cornices;
use crate::mesh_builder::{MeshBuilder, Section};
use crate::paint::ShipPaint;
use crate::room_lining::RoomLining;
use crate::room_walls::{RoomWalls, Wall};
use glam::Vec2 as GVec2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

pub const HIGH: f64 = 0.13;

pub const PAINT: ShipPaint = ShipPaint::Joinery;

/// (out of the wall, over the floor) from the wall's face down to the floor.
pub const PROFILE: [GVec2; 5] = [
    GVec2::new(0.0, 0.13),
    GVec2::new(0.012, 0.13),
    GVec2::new(0.02, 0.118),
    GVec2::new(0.022, 0.02),
    GVec2::new(0.022, 0.0),
];

/// Its ends at the floor on the wall's face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub from: Vec3,
    pub to: Vec3,
    pub inward: Vec2,
    pub room: usize,
}

/// Along her rooms' full walls; `rooms` is BodyRun's, past her last ignored.
pub fn of(
    layout: &Arc<ShipLayout>,
    linings: &RoomLining,
    rooms: std::ops::Range<usize>,
) -> Vec<Run> {
    let mut runs = Vec::new();
    let rooms = rooms.start..rooms.end.min(layout.rooms.len());
    if !rooms
        .clone()
        .any(|index| cornices::has(linings.kinds()[index]))
    {
        return runs;
    }
    let mut walls = RoomWalls::new(Arc::clone(layout));
    for index in rooms {
        if !cornices::has(linings.kinds()[index]) {
            continue;
        }
        let room = &layout.rooms[index];
        let behind: Vec<&ShipBlocker> = walls
            .near(room.area.grow(0.5))
            .into_iter()
            .map(|at| &layout.blockers[at])
            .filter(|blocker| {
                blocker.bottom <= room.floor_height + 0.02
                    && blocker.top >= room.floor_height + HIGH
            })
            .collect();
        for wall in walls.of(index) {
            along(layout, &wall, &behind, |from, to| {
                runs.push(Run {
                    from: wall.at(from, 0.0, 0.0),
                    to: wall.at(to, 0.0, 0.0),
                    inward: wall.normal(),
                    room: index,
                });
            });
        }
    }
    runs
}

/// Stretches with the room's floor before them and a wall right behind, clear of her stairs.
fn along(
    layout: &ShipLayout,
    wall: &Wall,
    behind: &[&ShipBlocker],
    mut found: impl FnMut(f64, f64),
) {
    let count = ((wall.length() / cornices::STEP).ceil() as i32).max(1);
    let mut start = f64::NAN;
    let mut last = f64::NAN;
    for index in 0..=count + 1 {
        let along = wall.from + wall.length() * index as f64 / count as f64;
        let stands = index <= count && {
            let at = wall.at(along, 0.0, 0.05);
            let back = wall.at(along, 0.0, -0.01);
            floored(layout, Vec2::new(at.x, at.z), wall.floor)
                && behind
                    .iter()
                    .any(|blocker| blocker.area.has_point(Vec2::new(back.x, back.z)))
        };
        if !stands && !start.is_nan() {
            if last - start >= cornices::SHORTEST {
                found(start, last);
            }
            start = f64::NAN;
        }
        if stands && start.is_nan() {
            start = along;
        }
        last = along;
    }
}

fn floored(layout: &ShipLayout, point: Vec2, floor: f64) -> bool {
    let on_a_deck = layout
        .platforms
        .iter()
        .any(|deck| (deck.height - floor).abs() < 0.02 && deck.contains(point.x, point.y));
    let on_a_stair = layout.ramps.iter().any(|ramp| {
        let low = ramp.start_height.min(ramp.end_height);
        let high = ramp.start_height.max(ramp.end_height);
        ramp.area.grow(0.05).has_point(point) && low < floor + HIGH + 0.05 && high > floor - 0.05
    });
    on_a_deck && !on_a_stair
}

/// In its own paint whatever the room's coat would make of it, never cut at a dado.
pub fn draw(mesh: &mut MeshBuilder, runs: &[Run]) {
    mesh.keeping_modes(|mesh| {
        mesh.coat = None;
        for run in runs {
            mesh.moulding(
                PAINT.index(),
                axes::point(run.from),
                axes::point(run.to),
                axes::point(Vec3::new(run.inward.x, 0.0, run.inward.y)),
                Section {
                    profile: &PROFILE,
                    anchor: GVec2::new(0.0, 0.05),
                },
                true,
            );
        }
    });
}
