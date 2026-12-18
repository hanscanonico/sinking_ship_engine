//! A fine room's skirting: along its walls at its floor, never across a doorway or a stair.

use crate::common;
use drawing::cornices;
use drawing::mesh_builder::MeshBuilder;
use drawing::room_lining::RoomLining;
use drawing::ship_drawing::PAINTS;
use drawing::skirtings;
use sim::vec2::Vec2;
use std::sync::Arc;

#[test]
fn a_skirting_runs_along_a_fine_rooms_walls_at_its_floor() {
    let layout = common::ship("titanic");
    let linings = RoomLining::new(Arc::clone(&layout), None);
    let runs = skirtings::of(&layout, &linings, 0..usize::MAX);
    let named = |name: &str| {
        runs.iter()
            .filter(|run| layout.rooms[run.room].name == name)
            .count()
    };
    assert!(
        named("first-class smoking room") >= 4,
        "round the smoking room"
    );
    assert!(named("grand staircase, A deck") >= 8, "round a landing");
    for run in &runs {
        let room = &layout.rooms[run.room];
        assert!(cornices::has(linings.kinds()[run.room]), "{}", room.name);
        assert_eq!(run.from.y, room.floor_height, "at its floor");
        assert_eq!(run.to.y, room.floor_height, "level");
        let count = ((run.to - run.from).length() / cornices::STEP)
            .ceil()
            .max(1.0) as usize;
        for step in 0..=count {
            let at = run.from + (run.to - run.from) * (step as f64 / count as f64);
            let before = Vec2::new(at.x, at.z) + run.inward * 0.05;
            assert!(
                layout.platforms.iter().any(|deck| {
                    (deck.height - room.floor_height).abs() < 0.02
                        && deck.contains(before.x, before.y)
                }),
                "{}: a floor before it at {at:?}",
                room.name
            );
            assert!(
                !layout.ramps.iter().any(|ramp| {
                    let low = ramp.start_height.min(ramp.end_height);
                    let high = ramp.start_height.max(ramp.end_height);
                    ramp.area.has_point(before)
                        && low < room.floor_height + skirtings::HIGH
                        && high > room.floor_height
                }),
                "{}: no stair on it at {at:?}",
                room.name
            );
            let behind = Vec2::new(at.x, at.z) - run.inward * 0.01;
            assert!(
                layout.blockers.iter().any(|wall| {
                    wall.bottom <= room.floor_height + 0.02
                        && wall.top > room.floor_height + 0.02
                        && wall.area.grow(0.001).has_point(behind)
                }),
                "{}: a wall behind it at {at:?}",
                room.name
            );
        }
    }
}

#[test]
fn a_skirting_is_drawn_in_polished_wood() {
    let layout = common::ship("steamer");
    let linings = RoomLining::new(Arc::clone(&layout), None);
    let runs = skirtings::of(&layout, &linings, 0..usize::MAX);
    assert!(!runs.is_empty(), "the steamer's fine rooms have walls");
    let mut mesh = MeshBuilder::new(PAINTS);
    skirtings::draw(&mut mesh, &runs);
    let (vertices, paints) = mesh.to_mesh();
    let wood = &paints[skirtings::PAINT.index()];
    assert_eq!(wood.len(), paints.iter().map(Vec::len).sum::<usize>());
    assert!(!wood.is_empty());
    let floors: Vec<f32> = runs.iter().map(|run| run.from.y as f32).collect();
    for &corner in wood {
        let y = vertices[corner as usize].pos[1];
        assert!(
            floors
                .iter()
                .any(|floor| y >= floor - 1e-4 && y <= floor + skirtings::HIGH as f32 + 1e-4),
            "no higher than a skirting over a floor: {y}"
        );
    }
}
