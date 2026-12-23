//! Each part is scaled to the box it dresses, the box being what a body is held off.

use crate::fittings::{stand_scaled, way, Fittings, Kit};
use crate::furniture_kind::FurnitureKind;
use crate::machinery_fittings::{AUXILIARY, AUXILIARY_BOX};
use crate::room_furniture;
use crate::room_kind::RoomKind;
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;

pub const SHAFT: &str = "shaft_run";
pub(crate) const PLUMMER: &str = "plummer_block";
pub(crate) const COUPLING: &str = "shaft_coupling";
pub const SHAFT_END: &str = "shaft_end";
pub(crate) const STEERING: &str = "steering_engine";
pub const BIN: &str = "chain_bin";
pub(crate) const TANK: &str = "tank_body";
const PARTS: [&str; 7] = [SHAFT, PLUMMER, COUPLING, SHAFT_END, STEERING, BIN, TANK];
pub(crate) const CASTING: &[&str] = &[PLUMMER, SHAFT_END, STEERING, BIN, TANK];

/// Long (its X), deep (its Y) and high, as tools/models/holds.py makes them.
pub const SHAFT_BOX: GVec3 = GVec3::new(1.0, 0.45, 0.85);
pub const PLUMMER_BOX: GVec3 = GVec3::new(0.35, 0.45, 0.85);
pub const STEERING_BOX: GVec3 = GVec3::new(0.8, 1.6, 1.25);
pub const BIN_BOX: GVec3 = GVec3::new(2.6, 0.45, 3.0);
pub const TANK_BOX: GVec3 = GVec3::new(2.0, 2.0, 1.5);

/// Metres of a low box in her steering gear room to each machine it is drawn as.
const STEERING_BAY: f32 = 1.2;

/// Under the box's top.
pub(crate) const SHAFT_AXIS: f64 = 0.22;
pub(crate) const PLUMMER_SPACING: f64 = 2.4;
pub(crate) const COUPLING_SPACING: f64 = 4.0;
/// Metres from a shaft's end to the bulkhead it goes on through.
const SHAFT_WALL: f64 = 0.2;

#[derive(Clone, Debug)]
pub struct Placed<'a> {
    pub part: &'static str,
    pub place: Mat4,
    pub room: &'a ShipRoom,
    pub blocker: &'a ShipBlocker,
}

pub fn has(kit: &dyn Kit) -> bool {
    PARTS.iter().all(|part| kit.has(part))
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let survey = std::sync::Arc::clone(fittings.survey());
    for placed in placements(fittings.layout(), survey.kinds()) {
        let middle = placed.room.area.get_center();
        let probe = crate::axes::point_of(middle.x, placed.room.floor_height + 1.0, middle.y);
        let inside = fittings.inside(probe);
        fittings.add(placed.part, placed.place, inside);
    }
}

/// Blocker indices ShipDrawing leaves to these models.
pub fn drawn(layout: &ShipLayout, kinds: &[RoomKind]) -> Vec<usize> {
    boxes(layout, kinds).iter().map(|b| b.3).collect()
}

pub fn boxes<'a>(
    layout: &'a ShipLayout,
    kinds: &[RoomKind],
) -> Vec<(&'a ShipRoom, RoomKind, &'a ShipBlocker, usize)> {
    let mut found = Vec::new();
    let mut taken = vec![false; layout.blockers.len()];
    for (index, room) in layout.rooms.iter().enumerate() {
        let kind = kinds[index];
        if kind != RoomKind::Shaft
            && kind != RoomKind::Steering
            && kind != RoomKind::Locker
            && kind != RoomKind::Tank
        {
            continue;
        }
        for (at, blocker) in layout.blockers.iter().enumerate() {
            if blocker.shape != BlockerShape::Box
                || room_furniture::is_wall(blocker)
                || taken[at]
                || FurnitureKind::named(&blocker.name).is_some()
                || (blocker.bottom - room.floor_height).abs() >= room_furniture::ON_FLOOR
                || !room.area.has_point(blocker.area.get_center())
            {
                continue;
            }
            // Her shaft is low, as furniture; the rest is machinery, her steering gear low or tall.
            let left = match kind {
                RoomKind::Shaft => is_tall(blocker),
                RoomKind::Steering => false,
                _ => !is_tall(blocker),
            };
            if left {
                continue;
            }
            taken[at] = true;
            found.push((room, kind, blocker, at));
        }
    }
    found
}

/// Whether a point past a shaft's end is in a bulkhead: the shaft goes on through it.
fn behind_a_wall(layout: &ShipLayout, past: Vec2, shaft: &ShipBlocker) -> bool {
    let over = |wall: &&ShipBlocker| wall.bottom < shaft.top && wall.top > shaft.top;
    let mut walls = layout.blockers.iter().filter(over);
    walls.any(|wall| room_furniture::is_wall(wall) && wall.area.grow(SHAFT_WALL).has_point(past))
}

fn is_tall(blocker: &ShipBlocker) -> bool {
    blocker.top - blocker.bottom > crate::machinery::FURNITURE_HEIGHT
}

pub fn placements<'a>(layout: &'a ShipLayout, kinds: &[RoomKind]) -> Vec<Placed<'a>> {
    let mut placed = Vec::new();
    for (room, kind, held, _) in boxes(layout, kinds) {
        let area = held.area;
        let middle = area.get_center();
        let height = (held.top - held.bottom) as f32;
        let along_x = area.size.x >= area.size.y;
        let along = if along_x {
            Vec2::new(1.0, 0.0)
        } else {
            Vec2::new(0.0, 1.0)
        };
        let length = area.size.x.max(area.size.y) as f32;
        let breadth = area.size.x.min(area.size.y) as f32;
        let mut put = |part: &'static str, at: Vec2, bottom: f64, facing: Vec2, scale: GVec3| {
            let across = Vec2::new(-facing.y, facing.x);
            let place = stand_scaled(
                crate::axes::point_of(at.x, bottom, at.y),
                way(across),
                way(facing),
                GVec3::Y,
                scale,
            );
            placed.push(Placed {
                part,
                place,
                room,
                blocker: held,
            });
        };
        match kind {
            RoomKind::Shaft => {
                let facing = Vec2::new(-along.y, along.x) * -1.0;
                put(
                    SHAFT,
                    middle,
                    held.bottom,
                    facing,
                    GVec3::new(
                        length / SHAFT_BOX.x,
                        breadth / SHAFT_BOX.y,
                        height / SHAFT_BOX.z,
                    ),
                );
                let from = -(length as f64) * 0.5;
                let mut at = from + PLUMMER_SPACING * 0.5;
                while at < length as f64 * 0.5 - PLUMMER_BOX.x as f64 * 0.5 {
                    put(
                        PLUMMER,
                        middle + along * at,
                        held.bottom,
                        facing,
                        GVec3::new(1.0, breadth / PLUMMER_BOX.y, height / PLUMMER_BOX.z),
                    );
                    at += PLUMMER_SPACING;
                }
                let mut at = from + COUPLING_SPACING * 0.5;
                while at < length as f64 * 0.5 {
                    put(
                        COUPLING,
                        middle + along * at,
                        held.top - SHAFT_AXIS,
                        facing,
                        GVec3::ONE * 1.0f32.min(breadth / SHAFT_BOX.y),
                    );
                    at += COUPLING_SPACING;
                }
                for out in [-1.0, 1.0] {
                    let end = middle + along * (out * length as f64 * 0.5);
                    if behind_a_wall(layout, end + along * (out * SHAFT_WALL), held) {
                        continue;
                    }
                    put(
                        SHAFT_END,
                        end,
                        held.bottom,
                        facing * out,
                        GVec3::new(1.0, breadth / SHAFT_BOX.y, height / SHAFT_BOX.z),
                    );
                }
            }
            RoomKind::Steering if !is_tall(held) => {
                // The pumps and winches about her steering engines, side by side.
                let bays = (length / STEERING_BAY).round().max(1.0);
                let bay = length / bays;
                let facing = Vec2::new(-along.y, along.x);
                for index in 0..bays as usize {
                    let off = (index as f32 + 0.5) * bay - length * 0.5;
                    let size = GVec3::new(bay, breadth, height);
                    put(
                        AUXILIARY,
                        middle + along * off as f64,
                        held.bottom,
                        facing,
                        size / AUXILIARY_BOX,
                    );
                }
            }
            RoomKind::Steering => {
                // Made fore and aft along its X, its handwheel forward.
                put(
                    STEERING,
                    middle,
                    held.bottom,
                    Vec2::new(0.0, -1.0),
                    GVec3::new(
                        area.size.x as f32 / STEERING_BOX.x,
                        area.size.y as f32 / STEERING_BOX.y,
                        height / STEERING_BOX.z,
                    ),
                );
            }
            RoomKind::Locker | RoomKind::Tank => {
                // Its face toward the room's middle across it.
                let across = Vec2::new(-along.y, along.x);
                let facing = if (room.area.get_center() - middle).dot(across) >= 0.0 {
                    across
                } else {
                    -across
                };
                let made = if kind == RoomKind::Locker {
                    BIN_BOX
                } else {
                    TANK_BOX
                };
                put(
                    if kind == RoomKind::Locker { BIN } else { TANK },
                    middle,
                    held.bottom,
                    facing,
                    GVec3::new(length, breadth, height) / made,
                );
            }
            _ => {}
        }
    }
    placed
}
