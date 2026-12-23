//! Where one room's lining ends and the next begins (ADR 0402).

use crate::common;

use drawing::axes;
use drawing::mesh_builder::{MeshBuilder, PROBE};
use drawing::room_lining::RoomLining;
use drawing::set_out;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use drawing::ShipPaint;
use glam::Vec3;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use std::collections::HashMap;
use std::sync::Arc;

fn inside(name: &str) -> MeshBuilder {
    inside_of(name, BodyScope::NO_KIT)
}

fn inside_of(name: &str, scope: BodyScope) -> MeshBuilder {
    let layout = common::ship(name);
    let mut open = MeshBuilder::new(PAINTS);
    ship_drawing::body(&layout, &mut open, scope, None, None, None, None);
    *open.indoor.take().expect("an indoor builder")
}

/// Square metres of upright faces that reach into a room lined otherwise, by the two rooms' names.
fn strips(name: &str) -> HashMap<(String, String), f32> {
    let layout = common::ship(name);
    let cells = CellMap::new_standing(layout.structure.clone().expect("structure"), true);
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let (vertices, paints) = inside(name).to_mesh();
    let mut found = HashMap::new();
    for corners in paints.iter().flat_map(|paint| paint.chunks(3)) {
        let at = [0, 1, 2].map(|c| Vec3::from(vertices[corners[c] as usize].pos));
        let normal = Vec3::from(vertices[corners[0] as usize].normal);
        if normal.y.abs() > 0.3 {
            continue;
        }
        let middle = (at[0] + at[1] + at[2]) / 3.0;
        let area = (at[1] - at[0]).cross(at[2] - at[0]).length() * 0.5;
        let mut room_of = |point: Vec3| linings.room_at(axes::to_sim(point + normal * PROBE));
        let own = room_of(middle);
        let rooms = at.map(|corner| room_of(corner.lerp(middle, 0.12)));
        for room in rooms {
            if own < 0 || room < 0 || room == own {
                continue;
            }
            // A room over it is asked for a hand's breadth under its floor, inside the deck.
            let floor = |of: i32| layout.rooms[of as usize].floor_height;
            if (floor(own) - floor(room)).abs() > 1.0 {
                continue;
            }
            let lined = |of: i32, linings: &mut RoomLining| linings.of_room(of as usize, &cells);
            if lined(room, &mut linings).wall == lined(own, &mut linings).wall {
                continue;
            }
            let named = |of: i32| layout.rooms[of as usize].name.clone();
            *found.entry((named(own), named(room))).or_insert(0.0) += area / 3.0;
        }
    }
    found
}

#[test]
fn no_strip_of_the_next_rooms_lining_shows_in_a_room() {
    for name in common::FLEET {
        if common::ship(name).structure.is_none() {
            continue;
        }
        let mut found: Vec<_> = strips(name).into_iter().collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1));
        let all: f32 = found.iter().map(|(_, area)| area).sum();
        // Left: under a sloping deck or a double bottom. The Titanic had 825 without seams.
        let most = if name == "titanic" { 30.0 } else { 15.0 };
        assert!(all < most, "{name}: {all:.1} m² of {found:.2?}");
    }
}

#[test]
fn no_wall_under_a_deck_shows_through_its_planks() {
    for name in common::FLEET {
        let layout = common::ship(name);
        if layout.structure.is_none() {
            continue;
        }
        let scope = BodyScope {
            stairs: false,
            ..BodyScope::NO_KIT
        };
        let (vertices, paints) = inside_of(name, scope).to_mesh();
        for corners in paints[ShipPaint::Tread.index()].chunks(3) {
            let at = [0, 1, 2].map(|c| Vec3::from(vertices[corners[c] as usize].pos));
            if vertices[corners[0] as usize].normal[1] < 0.9 {
                continue;
            }
            let middle = (at[0] + at[1] + at[2]) / 3.0;
            let level = layout.platforms.iter().any(|deck| {
                let plan = Vec2::new(middle.x as f64, middle.z as f64);
                (deck.height - middle.y as f64).abs() < 0.005 && deck.area.has_point(plan)
            });
            assert!(
                !level,
                "{name}: a wall's trim lies in the floor at {middle}"
            );
        }
    }
}

#[test]
fn a_walls_panels_are_whole_from_corner_to_corner() {
    let layout = common::ship("titanic");
    let (vertices, paints) = inside("titanic").to_mesh();
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let mut corners = 0;
    for triangle in paints[ShipPaint::OakPanels.index()].chunks(3) {
        let at = [0, 1, 2].map(|c| Vec3::from(vertices[triangle[c] as usize].pos));
        let normal = Vec3::from(vertices[triangle[0] as usize].normal);
        let middle = (at[0] + at[1] + at[2]) / 3.0 + normal * PROBE;
        let room = linings.room_at(axes::to_sim(middle));
        if room < 0 {
            continue;
        }
        let area = layout.rooms[room as usize].area;
        for corner in triangle {
            let vertex = &vertices[*corner as usize];
            let at = Vec3::from(vertex.pos);
            let (along, ends) = if normal.x.abs() > normal.z.abs() {
                (at.z as f64, [area.position.y, area.end().y])
            } else {
                (at.x as f64, [area.position.x, area.end().x])
            };
            if ends.iter().all(|end| (along - end).abs() > 1e-3) {
                continue;
            }
            let bays = vertex.uv[0] as f64 / set_out::BAY;
            assert!((bays - bays.round()).abs() < 0.01, "{at} {bays}");
            corners += 1;
        }
    }
    assert!(corners > 100, "{corners} corners of panelled walls");
}
