//! Her doors' leaves laid open (DoorFittings), held to her data.

use crate::common;

use drawing::cabin_fittings::{self as cabins, FOLDED, WASHSTAND};
use drawing::door_fittings::{self, Laid, Open};
use drawing::fittings::{EveryPart, Fittings};
use drawing::furniture_fittings::BERTH;
use drawing::ship_drawing;
use drawing::survey::Survey;
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The rules' body radius.
const BODY: f64 = 0.4;

fn laid(layout: &Arc<ShipLayout>) -> Laid {
    let fittings = Fittings::new(&EveryPart, layout, ship_drawing::indoors(layout));
    door_fittings::lay(&fittings).expect("her doors laid")
}

fn off(area: Rect2, point: Vec2) -> f64 {
    let x = (area.position.x - point.x)
        .max(point.x - area.end().x)
        .max(0.0);
    let y = (area.position.y - point.y)
        .max(point.y - area.end().y)
        .max(0.0);
    x.hypot(y)
}

/// A body's centre keeps its radius off every wall: a leaf nearer one than that is out of its way.
#[test]
fn a_leaf_leant_stands_nowhere_a_bodys_centre_comes() {
    let mut leant = 0;
    for name in common::FLEET {
        let layout = common::ship(name);
        if layout.structure.is_none() {
            continue;
        }
        let laid = laid(&layout);
        for (at, doorway) in laid.doorways.iter().enumerate() {
            if laid.faces[at] < 0 || laid.open[at] != Open::Leant {
                continue;
            }
            leant += 1;
            let (face, away) = if laid.faces[at] == 0 {
                (doorway.low, -1.0)
            } else {
                (doorway.high, 1.0)
            };
            let (jamb, into) = if laid.at_from[at] {
                (doorway.from, 1.0)
            } else {
                (doorway.to, -1.0)
            };
            let past = laid.lean[at] as f64;
            assert!(past > 0.0 && past < 1.0, "{name}: leant {past} past square");
            for step in 0..=10 {
                let along = doorway.width() * step as f64 / 10.0;
                let spot = doorway.point(
                    jamb - into * along * past.sin(),
                    face + away * along * past.cos(),
                    0.0,
                );
                let spot = Vec2::new(spot.x, spot.z);
                let nearest = layout
                    .blockers
                    .iter()
                    .filter(|b| {
                        b.shape == BlockerShape::Box
                            && b.bottom <= doorway.sill + 0.1
                            && b.top >= doorway.sill + 1.0
                    })
                    .map(|b| off(b.area, spot))
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    nearest < BODY - 0.05,
                    "{name}: a leaf leant {nearest:.2} m off any wall at {spot:?}"
                );
            }
        }
    }
    println!("{leant} leaves leant");
    assert!(leant >= 30, "{leant} leaves leant");
}

/// The leaves leant are laid last: without them a room holds no more berths or washstands.
#[test]
fn a_leaf_leant_costs_no_room_a_berth_or_its_washstand() {
    let layout = common::ship("titanic");
    let laid = laid(&layout);
    let leant = laid
        .open
        .iter()
        .filter(|&&open| open == Open::Leant)
        .count();
    let unleant = laid.leaves.len() - leant;
    let indoors = ship_drawing::indoors(&layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    let survey = Survey::new(&layout);
    let kept = |leaves: &[Rect2], leaves_at: &[f64]| {
        let mut rooms: BTreeMap<usize, usize> = BTreeMap::new();
        for placed in cabins::placements(&survey, sorting, Some(leaves), Some(leaves_at)) {
            if [BERTH, FOLDED, WASHSTAND].contains(&placed.part) {
                *rooms.entry(placed.room).or_insert(0) += 1;
            }
        }
        rooms
    };
    let without = kept(&laid.leaves[..unleant], &laid.leaves_at[..unleant]);
    let with = kept(&laid.leaves, &laid.leaves_at);
    for (room, held) in &without {
        let now = with.get(room).copied().unwrap_or(0);
        assert!(
            now >= *held,
            "{}: {held} to {now}",
            layout.rooms[*room].name
        );
    }
}
