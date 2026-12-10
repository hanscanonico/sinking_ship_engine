//! Her rooms and their openings to the day (ADR 0045): what `room_daylight` finds in her
//! layout, and what it shows at a pose.

use crate::common;

use drawing::room_daylight::{Beyond, Gate, RoomDaylight};
use glam::Vec3 as GVec3;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::transform3d::Transform3D;
use std::sync::Arc;

fn rooms_of(name: &str) -> (Arc<sim::ship_layout::ShipLayout>, RoomDaylight) {
    let layout = common::ship(name);
    let found = RoomDaylight::new(&layout, Vec::new());
    (layout, found)
}

fn resting(layout: &sim::ship_layout::ShipLayout) -> ShipPose {
    let structure = Arc::clone(layout.structure.as_ref().expect("her structure"));
    let cells = structure.cells.len();
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.levels = vec![-100.0; cells];
    pose.lit = vec![0; cells];
    pose.cells = Some(Arc::new(CellMap::new(structure)));
    pose
}

fn room_named(layout: &sim::ship_layout::ShipLayout, found: &RoomDaylight, named: &str) -> usize {
    found
        .boxes()
        .iter()
        .position(|b| layout.rooms[b.room].name == named)
        .unwrap_or_else(|| panic!("no box for {named}"))
}

/// The tug's engine casing opens aft onto her towing deck by its doorway: the open air, a
/// doorway's size, in its aft wall.
#[test]
fn the_tugs_casing_door_lets_the_day_in() {
    let (layout, found) = rooms_of("tug");
    let casing = room_named(&layout, &found, "engine casing");
    let door = found
        .openings()
        .iter()
        .find(|o| o.room == casing && o.beyond == Beyond::Open && o.area() > 1.5)
        .expect("the casing's doorway onto her deck");
    assert!((door.middle().x + 5.0).abs() < 0.3, "{:?}", door.middle());
    assert!(door.up.y > 1.7);

    let eye = GVec3::new(-7.0, 1.6, 0.0);
    let (rooms, openings) = found.show(&resting(&layout), eye);
    assert!(!rooms.is_empty());
    assert!(
        openings
            .iter()
            .any(|o| o.beyond.is_none() && o.area_is_doorway()),
        "the doorway is lit at rest"
    );
}

trait Doorway {
    fn area_is_doorway(&self) -> bool;
}

impl Doorway for drawing::room_daylight::ShownOpening {
    fn area_is_doorway(&self) -> bool {
        self.along.cross(self.up).length() > 1.5
    }
}

/// The trawler's fish hold's hatch is under its tarpaulin and her working deck: no day comes
/// down it.
#[test]
fn a_covered_hatch_lets_nothing_in() {
    let (layout, found) = rooms_of("trawler");
    let hold = room_named(&layout, &found, "fish hold");
    assert!(!found
        .openings()
        .iter()
        .any(|o| o.room == hold && o.beyond == Beyond::Open && o.up.y == 0.0));
}

/// Every opening of every ship lies on its room's box, lets some light through, and onto
/// another room only by another of her rooms.
#[test]
fn every_opening_lies_on_its_room() {
    for name in common::FLEET {
        let (_, found) = rooms_of(name);
        for opening in found.openings() {
            let room = &found.boxes()[opening.room];
            let off = room.distance(opening.middle());
            assert!(off < 0.8, "{name}: an opening {off} m off its room");
            assert!(opening.through > 0.0 && opening.through <= 1.0);
            if let Beyond::Room(other) = opening.beyond {
                assert!(other < found.boxes().len() && other != opening.room);
            }
            if let Gate::Pane(index) = opening.gate {
                assert!(opening.beyond == Beyond::Open, "{name}: pane {index}");
            }
        }
        for room in found.boxes() {
            assert!(
                (0.05..=0.85).contains(&room.albedo),
                "{name}: {}",
                room.albedo
            );
        }
    }
}

/// Under the sea no day comes in through what opens onto the open air.
#[test]
fn the_sea_shuts_her_openings() {
    let (layout, found) = rooms_of("tug");
    let mut pose = resting(&layout);
    let eye = GVec3::new(-7.0, 1.6, 0.0);
    let (_, dry) = found.show(&pose, eye);
    pose.transform = Transform3D::new(sim::Basis::IDENTITY, sim::vec3::Vec3::new(0.0, -20.0, 0.0));
    let (_, drowned) = found.show(&pose, eye);
    assert!(dry.iter().any(|o| o.beyond.is_none()));
    assert!(drowned.iter().all(|o| o.beyond.is_some()));
}

/// A doorway lets the day into a room whose floor its sill stands on: a room's box reaches up to
/// its cell's top, decks higher in a tall cell, and 280 doorways of the rooms over such boxes
/// lit the room under them. Three still do, their side in a wall's gap over a tall room's box.
#[test]
fn a_doorway_opens_from_the_floor_of_its_room() {
    let mut wrong = Vec::new();
    for name in common::FLEET {
        let (layout, found) = rooms_of(name);
        for opening in found.openings() {
            if opening.up.y <= 0.0 || matches!(opening.gate, Gate::Pane(_)) {
                continue;
            }
            let room = &found.boxes()[opening.room];
            let sill = opening.corner.y - room.min.y;
            if sill > 1.0 {
                wrong.push(format!(
                    "{name}: a doorway {sill:.2} m over {}'s floor",
                    layout.rooms[room.room].name
                ));
            }
        }
    }
    assert!(
        wrong.len() <= 3,
        "{} as {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(6)]
    );
}
