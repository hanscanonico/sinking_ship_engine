//! Her holds and the spaces in her old voids dressed on their hull sides (the Godot game's
//! CargoHold and LowerSpaces._frames), in the models of tools/models/holds.py (Unity's
//! `HoldFittings`): in a hold, frames FRAME_SPACING apart up each side her shell is beyond,
//! floor to deckhead, and stringers STRINGER_SPACING apart up them; along a side that runs along
//! her, racks of stowed cargo under a net over a head's height where the deckhead leaves room
//! for them; in a tank, her shaft tunnel, her steering gear and her chain locker, frames
//! LOWER_SPACING apart. None where a body climbing a stair beside a side would reach it, and a
//! frame starts where her shell is clear of its foot. Flat on the wall or over a head's height:
//! nothing here stands where a body does (D6). Her sides are sorted by the sorting given
//! (ShipDrawing.Indoors, C1's); with none, nothing is dressed.

use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::machinery;
use crate::room_kind::RoomKind;
use crate::room_sides::{self, Side, HEADROOM};
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

pub const FRAME: &str = "hold_frame";
pub(crate) const STRINGER: &str = "hold_stringer";
pub const RACK: &str = "cargo_rack";
const PARTS: [&str; 3] = [FRAME, STRINGER, RACK];

/// A hold's frames and stringers apart, a lower space's frames.
pub const FRAME_SPACING: f64 = 1.1;
pub(crate) const STRINGER_SPACING: f64 = 0.9;
pub(crate) const LOWER_SPACING: f64 = 0.6;

/// How far under the deck over it a frame ends, and how far under it a stringer stops at most.
pub const PLANK: f64 = 0.05;
pub(crate) const STRINGER_UNDER: f64 = 0.3;

/// A rack: its board's top over the floor, how much room its stowage needs over it, its length,
/// and how far short of a stair it stops.
pub(crate) const RACK_SHELF: f64 = HEADROOM + 0.05;
pub(crate) const RACK_STOW: f64 = 0.45;
pub const RACK_LENGTH: f64 = 1.8;
pub(crate) const RACK_CLEAR: f64 = 0.4;

/// How far up a side a frame's foot is looked for inside her shell.
pub(crate) const FOOT_STEP: f64 = 0.2;

#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub part: &'static str,
    pub place: Mat4,
    pub room: &'a ShipRoom,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let indoors = fittings.indoors();
    let placed = placements(
        fittings.layout(),
        fittings.survey().kinds(),
        indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool),
    );
    for placed in placed {
        let middle = placed.room.area.get_center();
        let probe = crate::axes::point_of(middle.x, placed.room.floor_height + 1.0, middle.y);
        let inside = fittings.inside(probe);
        fittings.add(placed.part, placed.place, inside);
    }
}

/// Every part her holds' and lower spaces' sides are dressed in, each with its place.
pub fn placements<'a>(
    layout: &'a ShipLayout,
    kinds: &[RoomKind],
    indoors: Option<&dyn Fn(GVec3) -> bool>,
) -> Vec<Placed<'a>> {
    let mut placed = Vec::new();
    for (index, room) in layout.rooms.iter().enumerate() {
        let kind = kinds[index];
        let hold = kind == RoomKind::Hold;
        if !hold
            && kind != RoomKind::Tank
            && kind != RoomKind::Shaft
            && kind != RoomKind::Steering
            && kind != RoomKind::Locker
        {
            continue;
        }
        let Some(indoors) = indoors else {
            return placed;
        };
        for side in room_sides::of(layout, room, index, Some(indoors)) {
            if !side.hull || side.length() < 1.0 {
                continue;
            }
            let clear = side.clear_of_stairs(layout, side.from, side.to, HEADROOM + 0.5, 0.0);
            frames(
                layout,
                &mut placed,
                room,
                &side,
                &clear,
                if hold { FRAME_SPACING } else { LOWER_SPACING },
                indoors,
            );
            if hold {
                stringers(layout, &mut placed, room, &side, &clear);
                if side.outward.y != 0.0 {
                    racks(layout, &mut placed, room, &side);
                }
            }
        }
    }
    placed
}

/// The height of the deck over a point of a side, over the room's floor; NaN under the sky.
fn over(layout: &ShipLayout, room: &ShipRoom, at: Vec3) -> f64 {
    let deck = machinery::deckhead(layout, Vec2::new(at.x, at.z), room.floor_height);
    if deck.is_nan() {
        f64::NAN
    } else {
        deck - room.floor_height
    }
}

fn within(runs: &[(f64, f64)], along: f64) -> bool {
    runs.iter().any(|&(from, to)| along > from && along < to)
}

fn frames<'a>(
    layout: &ShipLayout,
    placed: &mut Vec<Placed<'a>>,
    room: &'a ShipRoom,
    side: &Side,
    clear: &[(f64, f64)],
    spacing: f64,
    indoors: &dyn Fn(GVec3) -> bool,
) {
    let mut along = side.from + spacing * 0.5;
    while along < side.to - 0.1 {
        if within(clear, along) {
            let top = over(layout, room, side.at(along, 0.0, 0.0)) - PLANK;
            if !top.is_nan() {
                // Its foot where her shell is clear of it, a frame's depth off the face.
                let mut foot = 0.0;
                while foot < top && !indoors(crate::axes::point(side.at(along, foot, 0.07))) {
                    foot += FOOT_STEP;
                }
                if top - foot > 0.3 {
                    put(
                        placed,
                        room,
                        side,
                        FRAME,
                        along,
                        foot,
                        GVec3::new(1.0, 1.0, (top - foot) as f32),
                    );
                }
            }
        }
        along += spacing;
    }
}

fn stringers<'a>(
    layout: &ShipLayout,
    placed: &mut Vec<Placed<'a>>,
    room: &'a ShipRoom,
    side: &Side,
    clear: &[(f64, f64)],
) {
    // Under the lowest of the deck over it along it.
    let mut high = f64::INFINITY;
    for share in [0.0, 0.5, 1.0] {
        let over = over(
            layout,
            room,
            side.at(side.from + side.length() * share, 0.0, 0.0),
        );
        high = high.min(if over.is_nan() {
            f64::INFINITY
        } else {
            over - STRINGER_UNDER
        });
    }
    if high.is_infinite() {
        return;
    }
    let mut height = STRINGER_SPACING;
    while height < high {
        for &(from, to) in clear {
            if to - from > 0.3 {
                put(
                    placed,
                    room,
                    side,
                    STRINGER,
                    (from + to) * 0.5,
                    height,
                    GVec3::new((to - from) as f32, 1.0, 1.0),
                );
            }
        }
        height += STRINGER_SPACING;
    }
}

fn racks<'a>(layout: &ShipLayout, placed: &mut Vec<Placed<'a>>, room: &'a ShipRoom, side: &Side) {
    for (from, to) in side.clear_of_stairs(
        layout,
        side.from + 0.3,
        side.to - 0.2,
        RACK_SHELF + RACK_STOW,
        RACK_LENGTH,
    ) {
        let start = from + RACK_CLEAR;
        let end = to - RACK_CLEAR;
        let count = ((end - start) / (RACK_LENGTH + 0.1)).floor() as i32;
        for index in 0..count {
            let along = start + (index as f64 + 0.5) * (end - start) / count as f64;
            let head = over(layout, room, side.at(along, 0.0, 0.0));
            let low = head.min(
                over(layout, room, side.at(along - RACK_LENGTH * 0.5, 0.0, 0.0)).min(over(
                    layout,
                    room,
                    side.at(along + RACK_LENGTH * 0.5, 0.0, 0.0),
                )),
            );
            // C#'s Math.Min gives NaN where either is.
            let low = if head.is_nan()
                || over(layout, room, side.at(along - RACK_LENGTH * 0.5, 0.0, 0.0)).is_nan()
                || over(layout, room, side.at(along + RACK_LENGTH * 0.5, 0.0, 0.0)).is_nan()
            {
                f64::NAN
            } else {
                low
            };
            if low.is_nan() || low - 0.25 < RACK_SHELF + RACK_STOW {
                continue;
            }
            put(placed, room, side, RACK, along, RACK_SHELF, GVec3::ONE);
        }
    }
}

/// A part on a side's face at a distance along it and a height over the floor, scaled along its
/// own axes.
fn put<'a>(
    placed: &mut Vec<Placed<'a>>,
    room: &'a ShipRoom,
    side: &Side,
    part: &'static str,
    along: f64,
    up: f64,
    scale: GVec3,
) {
    let at = side.at(along, up, 0.0);
    let facing = -side.outward;
    let across = Vec2::new(-facing.y, facing.x);
    let place = stand_scaled(
        crate::axes::point(at),
        way(across),
        way(facing),
        GVec3::Y,
        scale,
    );
    placed.push(Placed { part, place, room });
}
