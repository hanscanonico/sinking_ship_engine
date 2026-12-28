//! Her rooms and their openings to the day (ADR 0045).

use crate::common;
use drawing::shown_room::ShownRoom;

use drawing::room_daylight::{Beyond, Gate, RoomDaylight};
use glam::Vec3 as GVec3;
use sim::ship_pose::ShipPose;
use sim::ship_ramp::RampAxis;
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

/// Her stokehold, open up through the galleries, had no way in for any light (ADR 0564).
#[test]
fn a_room_under_an_open_well_ends_at_its_deckhead_and_is_lit_down_the_well() {
    let (layout, found) = rooms_of("steamer");
    let named = |k: usize| layout.rooms[found.boxes()[k].room].name.as_str();
    let stokehold = room_named(&layout, &found, "stokehold");
    let gallery = room_named(&layout, &found, "port engine room gallery");
    let floor = found.boxes()[gallery].min.y;
    assert_eq!(found.boxes()[stokehold].max.y, floor);
    let down: Vec<_> = (found.openings().iter())
        .filter(|o| o.room == stokehold && o.up.y == 0.0 && o.corner.y == floor)
        .collect();
    let through: f32 = down.iter().map(|o| o.through).sum();
    assert!((through - 1.0).abs() < 1e-3, "{through}");
    for lit_by in ["engine room", "port engine room gallery"] {
        let beyond = |o: &&&drawing::room_daylight::Opening| matches!(o.beyond, Beyond::Room(k) if named(k) == lit_by);
        assert!(down.iter().any(|o| beyond(&o)), "none from the {lit_by}");
    }
}

/// Her bow's end lies past her car deck's own, and was in no room (ADR 0564).
#[test]
fn the_ferrys_car_deck_is_lit_to_its_far_wall() {
    let (layout, found) = rooms_of("ferry");
    let deck = &found.boxes()[room_named(&layout, &found, "car deck")];
    let end = layout.rooms[deck.room].area.end().x as f32;
    assert!(
        deck.max.x > end + 3.0 && deck.max.x < 22.0,
        "{}",
        deck.max.x
    );
}

/// It opens aft onto her towing deck.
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

impl Doorway for drawing::shown_room::ShownOpening {
    fn area_is_doorway(&self) -> bool {
        self.along.cross(self.up).length() > 1.5
    }
}

/// The trawler's fish hold's hatch is under its tarpaulin and her working deck.
#[test]
fn a_covered_hatch_lets_nothing_in() {
    let (layout, found) = rooms_of("trawler");
    let hold = room_named(&layout, &found, "fish hold");
    assert!(!found
        .openings()
        .iter()
        .any(|o| o.room == hold && o.beyond == Beyond::Open && o.up.y == 0.0));
}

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

/// Boxes up to a tall cell's top once let 280 doorways of rooms over light those under; 3 still do.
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

/// Where the owner stood in her reception room: its far half was unlit, a night's blue by day.
const IN_RECEPTION: GVec3 = GVec3::new(30.4, -1.6, 4.3);

#[test]
fn her_reception_room_is_lit_from_side_to_side() {
    let (layout, found) = rooms_of("titanic");
    let (shown, openings) = found.show(&resting(&layout), IN_RECEPTION);
    assert_eq!(shown.len(), drawing::room_daylight::MOST);
    let named = |name: &str| -> Vec<usize> {
        let of_name = |b: &&drawing::room_daylight::RoomBox| layout.rooms[b.room].name == name;
        let boxes: Vec<_> = found.boxes().iter().filter(of_name).collect();
        assert!(!boxes.is_empty(), "{name}");
        boxes
            .iter()
            .map(|b| {
                shown
                    .iter()
                    .position(|s| s.min == b.min && s.max == b.max)
                    .unwrap_or_else(|| panic!("{name} at {:?} is not lit", b.min))
            })
            .collect()
    };
    let reception = named("reception room");
    assert_eq!(reception.len(), 3, "port, middle and starboard");
    named("first-class dining saloon");
    for &room in &reception {
        let from: Vec<usize> = openings
            .iter()
            .filter(|o| o.room == room)
            .filter_map(|o| o.beyond)
            .collect();
        assert!(
            reception.iter().any(|other| from.contains(other)),
            "a part of it lit by no other"
        );
    }
    assert!(openings.len() <= 256, "{} openings", openings.len());
    // Its parts have no wall between: their light runs together across each seam.
    let blent = |o: &&drawing::shown_room::ShownOpening| {
        reception.contains(&o.room) && o.beyond.is_some_and(|other| reception.contains(&other))
    };
    let seams: Vec<_> = openings.iter().filter(blent).collect();
    assert!(seams.len() >= 4, "{} seams within it", seams.len());
    for seam in seams {
        assert!(
            (1.0..=3.0).contains(&seam.blend),
            "blent over {}",
            seam.blend
        );
        assert_eq!(seam.through, 1.0);
    }
    let onto_air = openings.iter().filter(|o| o.beyond.is_none());
    assert!(onto_air.clone().count() > 0);
    assert!(onto_air.clone().all(|o| o.blend == 0.0));
}

/// Past it a third room lit one side of a seam alone: a hard line across the galley's deckhead.
#[test]
fn a_seams_light_ends_at_the_seam_across_the_room() {
    let mut narrow = 0;
    for name in common::FLEET {
        let (layout, found) = rooms_of(name);
        for room in 0..found.boxes().len() {
            let own = found.openings().iter().filter(|o| o.room == room);
            let seams: Vec<_> = own.filter(|o| o.blend > 0.0 && o.up.y > 0.5).collect();
            for (a, b) in seams.iter().flat_map(|a| seams.iter().map(move |b| (a, b))) {
                let along = if a.along.x > a.along.z { 0 } else { 2 };
                let deep = (a.corner[2 - along] - b.corner[2 - along]).abs();
                let from = a.corner[along].max(b.corner[along]);
                let to = (a.corner + a.along)[along].min((b.corner + b.along)[along]);
                if b.along[along] <= 0.0 || deep < 0.3 || to <= from {
                    continue;
                }
                let of = &layout.rooms[found.boxes()[room].room].name;
                assert!(
                    a.blend <= deep + 1e-3,
                    "{name}'s {of}: {} m deep, blent over {}",
                    deep,
                    a.blend
                );
                narrow += usize::from(deep < 3.0);
            }
        }
    }
    assert!(narrow > 0, "no part of a room narrower than a blend");
    let (layout, found) = rooms_of("titanic");
    let (named, whole) = (
        |room: usize| layout.rooms[found.boxes()[room].room].name == "galley",
        |o: &&drawing::room_daylight::Opening| o.blend == 3.0,
    );
    let hers = found.openings().iter().filter(|o| named(o.room));
    assert!(hers.filter(whole).count() > 0, "a deep room's side whole");
}

#[test]
fn the_eyes_room_is_lit_first_and_the_rest_by_the_way_to_them() {
    let (layout, found) = rooms_of("titanic");
    let (shown, lit) = found.show(&resting(&layout), IN_RECEPTION);
    let rooms: Vec<usize> = lit.iter().map(|o| o.room).collect();
    assert!(shown[rooms[0]].apart, "a lift's gate among the first");
    let lifts = rooms.iter().filter(|&&room| shown[room].apart).count();
    let first = &rooms[..lifts];
    assert!(first.iter().all(|&room| shown[room].apart));
    assert!(rooms[lifts..].is_sorted(), "then by the way to them");
    let held = |s: &drawing::shown_room::ShownRoom| {
        IN_RECEPTION.cmpge(s.min).all() && IN_RECEPTION.cmple(s.max).all()
    };
    let own = shown.iter().find(|s| !s.apart).expect("a room");
    assert!(held(own), "the eye's own room first, after her lifts");
    // Cabins a deck over or under the eye are nearer in a straight line than her saloon.
    let level = shown
        .iter()
        .filter(|s| s.min.y <= IN_RECEPTION.y && IN_RECEPTION.y <= s.max.y)
        .count();
    assert!(level >= 12, "{level} rooms of the eye's deck lit");
}

/// What stands in no room's box is lit by the open sky: blue halfway up her stairs (ADR 0412).
#[test]
fn her_stairs_are_lit_by_her_rooms_from_foot_to_head() {
    let (layout, found) = rooms_of("titanic");
    let cells = CellMap::new(layout.structure.clone().expect("her structure"));
    let (mut bare, mut tried) = (0, 0);
    for ramp in &layout.ramps {
        let (corner, size) = (ramp.area.position, ramp.area.size);
        for step in 0..=20 {
            for across in [0.15, 0.5, 0.85] {
                let along = step as f64 / 20.0;
                let (u, v) = match ramp.axis {
                    RampAxis::X => (along, across),
                    RampAxis::Z => (across, along),
                };
                let (x, z) = (corner.x + size.x * u, corner.y + size.y * v);
                for over in [0.2, 1.0, 1.9] {
                    let at = sim::vec3::Vec3::new(x, ramp.height_at(x, z) + over, z);
                    if cells.cell_at(at) == CellMap::NONE {
                        continue;
                    }
                    tried += 1;
                    let point = drawing::axes::point(at);
                    let held = found.boxes().iter().any(|b| b.distance(point) < 0.05);
                    bare += usize::from(!held);
                }
            }
        }
    }
    assert!(tried > 10_000, "{tried} points tried");
    assert!(bare < 10, "{bare} of {tried} points in no room's box");
}

/// The room at a stair's far end was left out for cabins behind walls, and stood black (ADR 0412).
#[test]
fn from_either_end_of_a_stair_the_other_is_lit() {
    let (layout, found) = rooms_of("titanic");
    let pose = resting(&layout);
    let (mut lit, mut dark) = (0, Vec::new());
    for (index, ramp) in layout.ramps.iter().enumerate() {
        let (low, high) = (ramp.base(), ramp.start_height.max(ramp.end_height));
        // Neither a few steps nor a ladder of fifteen metres up from her boiler rooms.
        if !(1.5..6.0).contains(&(high - low)) {
            continue;
        }
        let up = ramp.end_height > ramp.start_height;
        let end = |raised: bool| {
            let past = if raised == up { 0.4 } else { -0.4 };
            let edge = if raised == up { 1.0 } else { 0.0 };
            let (corner, size) = (ramp.area.position, ramp.area.size);
            let (x, z) = match ramp.axis {
                RampAxis::X => (corner.x + size.x * edge + past, ramp.area.get_center().y),
                RampAxis::Z => (ramp.area.get_center().x, corner.y + size.y * edge + past),
            };
            drawing::axes::point_of(x, if raised { high } else { low } + 1.6, z)
        };
        let held = |at: GVec3| found.boxes().iter().any(|b| b.distance(at) < 0.05);
        let (foot, head) = (end(false), end(true));
        if !held(foot) || !held(head) {
            continue;
        }
        for (eye, far) in [(foot, head), (head, foot)] {
            lit += 1;
            let (shown, _) = found.show(&pose, eye);
            let holds =
                |s: &ShownRoom| (far + 0.05).cmpge(s.min).all() && (far - 0.05).cmple(s.max).all();
            if !shown.iter().any(holds) {
                dark.push((index, high - low, eye, far));
            }
        }
    }
    assert!(dark.is_empty(), "{dark:#?}");
    assert!(lit > 120, "{lit} ends of stairs");
}

/// A seam is where two rooms meet with nothing between: never through a wall.
#[test]
fn no_opening_between_two_rooms_goes_through_a_wall() {
    for name in common::FLEET {
        let (layout, found) = rooms_of(name);
        let mut seams = 0;
        for opening in found.openings() {
            if opening.beyond == Beyond::Open || opening.up.y <= 0.0 {
                continue;
            }
            seams += 1;
            let at = opening.corner + 0.5 * opening.along + GVec3::Y * 1.2;
            let walled = layout.blockers.iter().any(|b| {
                let spot = sim::vec2::Vec2::new(at.x as f64, at.z as f64);
                let holds = if b.shape == sim::ship_blocker::BlockerShape::Box {
                    b.area.grow(-0.01).has_point(spot)
                } else {
                    spot.distance_to(b.centre) < b.radius
                };
                holds && b.bottom <= at.y as f64 - 0.2 && b.top >= at.y as f64 + 0.3
            });
            assert!(!walled, "{name}: an opening through a wall at {at:?}");
        }
        if name == "titanic" {
            assert!(seams > 2000, "{seams} doorways and seams");
        }
    }
}

#[test]
fn a_room_is_seen_by_the_open_way_to_it_and_not_past_a_shut_door() {
    use drawing::room_daylight::{Beyond, Gate};
    let (layout, found) = rooms_of("titanic");
    let eye = GVec3::new(67.27, -4.34, -3.94);
    let open = resting(&layout);
    let seen = found.seen(&open, eye);
    assert_eq!(seen.len(), layout.rooms.len());
    let own = found
        .boxes()
        .iter()
        .find(|b| eye.cmpge(b.min).all() && eye.cmple(b.max).all())
        .expect("the eye's room");
    assert_eq!(seen[own.room], 1.0);
    assert!(seen.iter().all(|s| (0.0..=1.0).contains(s)));
    let count = |seen: &[f32]| seen.iter().filter(|s| **s > 0.0).count();
    assert!(count(&seen) > 100, "{} rooms seen", count(&seen));
    // The cabin over the eye's head is nearer than the hall down the passage, and not seen.
    let over = found
        .boxes()
        .iter()
        .find(|b| {
            let above = eye + GVec3::Y * 2.9;
            above.cmpge(b.min).all() && above.cmple(b.max).all()
        })
        .expect("a room on the deck over the eye");
    assert_eq!(seen[over.room], 0.0, "{}", layout.rooms[over.room].name);

    // Her watertight doors are the leaves that shut: from beside one, the rooms past it.
    let leaves = |shut: f64| {
        let mut pose = resting(&layout);
        for opening in found.openings() {
            if let Gate::Leaf(name) = &opening.gate {
                pose.doors_shut.insert(name.clone(), shut);
            }
        }
        pose
    };
    let hidden = found.openings().iter().find_map(|door| {
        let (Gate::Leaf(_), Beyond::Room(past)) = (&door.gate, door.beyond) else {
            return None;
        };
        let beside = found.boxes()[door.room].middle();
        let past = found.boxes()[past].room;
        let shut = found.seen(&leaves(1.0), beside);
        (found.seen(&open, beside)[past] > 0.9 && shut[past] == 0.0).then_some((beside, past))
    });
    let (beside, past) = hidden.expect("a room seen only through a watertight door");
    let ajar = found.seen(&leaves(0.5), beside)[past];
    assert!((ajar - 0.5).abs() < 1e-6, "half shut, half seen: {ajar}");

    // On her open deck no room is the eye's: nothing is said, and every room counts as seen.
    assert!(found.seen(&open, GVec3::new(0.0, 60.0, 0.0)).is_empty());
}
