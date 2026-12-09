//! The cornice where the walls of a fine room meet its deckhead (Unity's `Cornices`): a coved
//! band, a fillet and a fascia under it, along every wall of hers that rises to the deckhead
//! round a dining saloon, a public room, a landing, a first-class corridor or a wheelhouse, in
//! the paint of its deckhead. The Godot game draws none — its fine rooms' ceilings meet their
//! panelling square —; a room panelled in 1912 had one, and it hides the seam. Not along her
//! shell, whose plating leans and curves under the deck. From her data alone (RoomSides), ship
//! space, the sim's axes, until Draw turns each corner (Axes).

use crate::axes;
use crate::deckhead_beams;
use crate::drawn_apart::DrawnApart;
use crate::mesh_builder::MeshBuilder;
use crate::neighbourhood::Neighbourhood;
use crate::paint::ShipPaint;
use crate::room_kind::RoomKind;
use crate::room_lining::RoomLining;
use crate::room_sides::{self, Side};
use crate::ship_drawing;
use glam::Vec2 as GVec2;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How far apart along a wall its height and its backing are looked at.
pub const STEP: f64 = 0.1;

/// A cornice runs no shorter than this.
pub(crate) const SHORTEST: f64 = 0.3;

/// How far down the wall a cornice reaches: what of the wall must stand behind it.
pub(crate) const DROP: f64 = 0.16;

/// Its profile, from the wall under it round to the deckhead, as (how far out of the wall,
/// how far over the deckhead's underside): a fillet, a fascia, a step, the cove in four
/// facets, and a lip on the deckhead. 160 mm down the wall, 165 mm out along the deckhead.
pub const PROFILE: [GVec2; 10] = [
    GVec2::new(0.0, -0.16),
    GVec2::new(0.02, -0.16),
    GVec2::new(0.02, -0.13),
    GVec2::new(0.035, -0.12),
    GVec2::new(0.0504, -0.0625),
    GVec2::new(0.0687, -0.0387),
    GVec2::new(0.0925, -0.0204),
    GVec2::new(0.15, -0.005),
    GVec2::new(0.165, -0.005),
    GVec2::new(0.165, 0.0),
];

/// One run of cornice along a wall: its ends at the deckhead's underside on the wall's face,
/// the way into the room from it, its paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub from: Vec3,
    pub to: Vec3,
    pub inward: Vec2,
    pub paint: ShipPaint,
    pub room: usize,
}

/// Whether a room of a kind has a cornice.
pub fn has(kind: RoomKind) -> bool {
    matches!(
        kind,
        RoomKind::Dining
            | RoomKind::Public
            | RoomKind::Staircase
            | RoomKind::FirstCorridor
            | RoomKind::Helm
    )
}

/// Every run of cornice of her rooms (Unity's `Of`), room by room in her layout's order; only
/// those of the rooms from the one number and short of the other (BodyRun), what stands near
/// each room found in a neighbourhood given — one thread's, as a worker drawing her body keeps
/// one (ShipDrawing.Sorting, #312) — or made for it.
#[allow(clippy::too_many_arguments)]
pub fn of(
    layout: &Arc<ShipLayout>,
    linings: &mut RoomLining,
    cells: &CellMap,
    indoors: Option<&dyn Fn(glam::Vec3) -> bool>,
    apart: Option<&DrawnApart>,
    from_room: usize,
    to_room: usize,
    neighbourhood: Option<&mut Neighbourhood>,
) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut made;
    let neighbourhood = match neighbourhood {
        Some(given) => given,
        None => {
            made = Neighbourhood::new(Arc::clone(layout));
            &mut made
        }
    };
    for index in from_room..to_room.min(layout.rooms.len()) {
        if !has(linings.kinds()[index]) {
            continue;
        }
        let room = &layout.rooms[index];
        let paint = deckhead_beams::paint(linings.of_room(index, cells).overhead);
        let (near, indices) = neighbourhood.near_with_indices(room.area, 1.0);
        for side in room_sides::of(near, room, index, indoors) {
            if side.hull || side.walls.is_empty() {
                continue;
            }
            let mine = |point: Vec3| {
                !deckhead_beams::between(
                    near,
                    &indices.rooms,
                    index,
                    room,
                    point.x,
                    point.z,
                    point.y + DROP + 0.05 + ship_drawing::DECK_THICKNESS as f64,
                )
            };
            along(
                near,
                &side,
                apart,
                &indices.platforms,
                mine,
                |from, to, under| {
                    let up = under - room.floor_height;
                    runs.push(Run {
                        from: side.at(from, up, 0.0),
                        to: side.at(to, up, 0.0),
                        inward: -side.outward,
                        paint,
                        room: index,
                    });
                },
            );
        }
    }
    runs
}

/// The stretches of a side under one deckhead of its own room's with a wall behind them up to
/// it, each with that deckhead's underside. The layout's platforms' indices in her own given,
/// for what is drawn apart.
fn along(
    layout: &ShipLayout,
    side: &Side,
    apart: Option<&DrawnApart>,
    platform_indices: &[usize],
    mine: impl Fn(Vec3) -> bool,
    mut found: impl FnMut(f64, f64, f64),
) {
    let count = ((side.length() / STEP).ceil() as i32).max(1);
    let mut start = f64::NAN;
    let mut head = f64::NAN;
    let mut last = f64::NAN;
    for index in 0..=count + 1 {
        let mut under = f64::NAN;
        let along = side.from + side.length() * index as f64 / count as f64;
        if index <= count {
            let at = side.at(along, 0.0, 0.05);
            let over = deckhead_beams::over(layout, Vec2::new(at.x, at.z), side.floor);
            if let Some(over) = over {
                let drawn_apart = apart.is_some_and(|apart| {
                    let at = layout
                        .platforms
                        .iter()
                        .position(|p| std::ptr::eq(p, over))
                        .unwrap();
                    apart.platforms.contains(&platform_indices[at])
                });
                let deckhead = over.height - ship_drawing::DECK_THICKNESS as f64;
                if !over.slab && !drawn_apart && mine(Vec3::new(at.x, deckhead - DROP - 0.05, at.z))
                {
                    under = deckhead;
                    let top = under - side.floor;
                    let half = STEP * 0.5;
                    if !side.backed(
                        side.from.max(along - half),
                        side.to.min(along + half),
                        top - DROP - 0.02,
                        top - 0.01,
                    ) {
                        under = f64::NAN;
                    }
                }
            }
        }
        if !start.is_nan() && (under.is_nan() || (under - head).abs() > 0.005) {
            if last - start >= SHORTEST {
                found(start, last, head);
            }
            start = f64::NAN;
        }
        if !under.is_nan() && start.is_nan() {
            start = along;
            head = under;
        }
        last = along;
    }
}

/// Runs of cornice into a builder, each in its own paint whatever the room's coat would make
/// of it, never cut at a dado.
pub fn draw(mesh: &mut MeshBuilder, runs: &[Run]) {
    mesh.keeping_modes(|mesh| {
        mesh.coat = None;
        for run in runs {
            mesh.moulding(
                run.paint.index(),
                axes::point(run.from),
                axes::point(run.to),
                axes::point(Vec3::new(run.inward.x, 0.0, run.inward.y)),
                &PROFILE,
                GVec2::ZERO,
                true,
            );
        }
    });
}
