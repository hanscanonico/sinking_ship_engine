//! The steel gratings of her machinery's galleries (new: the Godot game lays none) (Unity's
//! `EngineGratings`): a deck of her data that is a machinery space's floor and stands more than
//! OVER over the floor of another, under it, where machinery stands, and a stair comes up to it
//! from that floor — the steamer's engine room flat round the stokehold's opening — is laid
//! with floor_grating (tools/models/machinery.py) in near-square panels of about a metre, its
//! bars along her, flush with the deck: their top machinery.py's GRATING_PROUD over it, nothing
//! a body stands on moved (D6).
//!
//! Ported against Unity's: a panel's room is held by its index in her layout; `placements`
//! takes the sorting indoors or out her machinery is read with (Unity's made its own).

use crate::axes;
use crate::fittings::{stand_scaled, Fittings};
use crate::machinery;
use crate::room_kind::RoomKind;
use crate::room_kinds;
use glam::{Mat4, Vec3 as GVec3};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::vec2::Vec2;

pub const GRATING: &str = "floor_grating";

/// A gallery stands at least this far over the floor of the machinery space under it.
pub const OVER: f64 = 1.0;

/// A panel is laid about this big, and none narrower than LEAST.
pub const PANEL: f64 = 1.0;
pub const LEAST: f64 = 0.3;

/// A panel laid: where, and the room (by index) it is in; its footprint in her plan, and the
/// height of the deck it lies on.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub place: Mat4,
    pub room: usize,
    pub area: Rect2,
    pub height: f64,
}

pub fn dress(fittings: &mut Fittings) {
    if !fittings.kit().has(GRATING) {
        return;
    }
    let placed = {
        let indoors = fittings.indoors();
        let sorting = indoors
            .as_ref()
            .map(|i| i.as_ref() as &dyn Fn(GVec3) -> bool);
        placements(fittings.layout(), sorting)
    };
    for placed in placed {
        let middle = placed.area.get_center();
        let inside = fittings.inside(axes::point_of(middle.x, placed.height + 1.0, middle.y));
        fittings.add(GRATING, placed.place, inside);
    }
}

/// Every panel of grating her galleries are laid with.
pub fn placements(layout: &ShipLayout, indoors: Option<&dyn Fn(GVec3) -> bool>) -> Vec<Placed> {
    let mut placed = Vec::new();
    let kinds = room_kinds::of(layout, None);
    let under: Vec<_> = machinery::of(layout, indoors)
        .into_iter()
        .filter(|space| !space.machines.is_empty())
        .collect();
    if under.is_empty() {
        return placed;
    }
    for platform in &layout.platforms {
        for (index, room) in layout.rooms.iter().enumerate() {
            if (kinds[index] != RoomKind::Engine && kinds[index] != RoomKind::Boiler)
                || (room.floor_height - platform.height).abs() > 0.05
            {
                continue;
            }
            let Some(floor) = overlap(platform.area, room.area) else {
                continue;
            };
            for space in &under {
                if space.room.floor_height < platform.height - OVER
                    && ladder(layout, space.room, platform.height)
                {
                    if let Some(gallery) = overlap(floor, space.room.area) {
                        lay(gallery, platform.height, index, &mut placed);
                    }
                }
            }
        }
    }
    placed
}

/// Whether a stair comes up from a room's floor to a height, inside it: a gallery's, open over
/// the room.
fn ladder(layout: &ShipLayout, room: &ShipRoom, height: f64) -> bool {
    layout.ramps.iter().any(|ramp| {
        let low = ramp.start_height.min(ramp.end_height);
        let high = ramp.start_height.max(ramp.end_height);
        (low - room.floor_height).abs() < 0.1
            && (high - height).abs() < 0.1
            && room.area.intersects(ramp.area, false)
    })
}

fn lay(area: Rect2, height: f64, room: usize, placed: &mut Vec<Placed>) {
    if area.size.x < LEAST || area.size.y < LEAST {
        return;
    }
    let across = ((area.size.x / PANEL).round_ties_even() as i32).max(1);
    let down = ((area.size.y / PANEL).round_ties_even() as i32).max(1);
    let wide = area.size.x / across as f64;
    let deep = area.size.y / down as f64;
    for i in 0..across {
        for j in 0..down {
            let panel = Rect2::from_xywh(
                area.position.x + i as f64 * wide,
                area.position.y + j as f64 * deep,
                wide,
                deep,
            );
            let middle = panel.get_center();
            let place = stand_scaled(
                axes::point_of(middle.x, height, middle.y),
                axes::point_of(1.0, 0.0, 0.0),
                axes::point_of(0.0, 0.0, 1.0),
                GVec3::Y,
                GVec3::new((wide / PANEL) as f32, (deep / PANEL) as f32, 1.0),
            );
            placed.push(Placed {
                place,
                room,
                area: panel,
                height,
            });
        }
    }
}

fn overlap(a: Rect2, b: Rect2) -> Option<Rect2> {
    let low = Vec2::new(
        a.position.x.max(b.position.x),
        a.position.y.max(b.position.y),
    );
    let high = Vec2::new(a.end().x.min(b.end().x), a.end().y.min(b.end().y));
    if high.x - low.x < 0.01 || high.y - low.y < 0.01 {
        return None;
    }
    Some(Rect2::new(low, high - low))
}
