//! Her data's lights and her hung windows, each in the room it looks into.

use crate::room_walls::{self, RoomWalls, OUTWARD};
use glam::Vec3 as GVec3;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::OpeningKind;
use sim::vec2::Vec2;
use sim::vec3::Vec3;

/// `centre` is on the room's wall face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub room: usize,
    pub side: usize,
    pub along: f64,
    pub centre: Vec3,
    pub porthole: bool,
    pub wide: f64,
    pub high: f64,
}

impl Pane {
    pub fn normal(&self) -> Vec2 {
        -OUTWARD[self.side]
    }
}

/// Her data's lights and the windows hung where it sets none, each in the room it looks into.
pub fn glass(
    layout: &ShipLayout,
    walls: &mut RoomWalls,
    indoors: Option<&dyn Fn(GVec3) -> bool>,
) -> Vec<Pane> {
    let mut panes = Vec::new();
    let Some(structure) = &layout.structure else {
        return panes;
    };
    let hung = indoors.map_or_else(Vec::new, |indoors| {
        crate::house_windows::house_windows(layout, indoors)
    });
    let hung = hung.iter().map(|(window, _, _)| window);
    let traced = crate::traced_lights::others(layout);
    for opening in structure.openings.iter().chain(&traced).chain(hung) {
        let porthole = opening.kind == OpeningKind::Porthole;
        let axis = opening.facing();
        if (!porthole && opening.kind != OpeningKind::Window) || (axis != 0 && axis != 2) {
            continue;
        }
        let along_x = axis == 2;
        let ports = if porthole {
            crate::house_windows::ports(layout, opening)
        } else {
            vec![opening.clone()]
        };
        for port in &ports {
            let c = port.centre;
            let along = if along_x { c.x } else { c.z };
            let plane = if along_x { c.z } else { c.x };
            let wide = if along_x { port.size.x } else { port.size.z };
            for (index, room) in layout.rooms.iter().enumerate() {
                if c.y < room.floor_height + 0.3
                    || c.y > room.floor_height + 2.4
                    || !room.area.grow(0.7).has_point(Vec2::new(c.x, c.z))
                {
                    continue;
                }
                let (low, high) = room.area.span(along_x);
                if along < low + 0.2 || along > high - 0.2 {
                    continue;
                }
                let sides: [usize; 2] = if along_x { [0, 2] } else { [1, 3] };
                for side in sides {
                    let line = room_walls::line_of(room, side);
                    let inward = -OUTWARD[side];
                    let depth = (plane - line) * if along_x { inward.y } else { inward.x };
                    if !(-0.6..=0.3).contains(&depth) {
                        continue;
                    }
                    let mut face = depth.max(0.0);
                    for run in walls.of(index) {
                        if run.side == side && along >= run.from && along <= run.to {
                            face = run.half;
                        }
                    }
                    let on = room_walls::on_side(room, side, along, face);
                    panes.push(Pane {
                        room: index,
                        side,
                        along,
                        centre: Vec3::new(on.x, c.y, on.y),
                        porthole,
                        wide,
                        high: port.size.y,
                    });
                }
            }
        }
    }
    panes
}
