//! Her doors' leaves laid open (DoorFittings), held to her data.

use crate::common;
use crate::model_sizes::{self, Bounds};

use drawing::axes;
use drawing::cabin_fittings::{self as cabins, FOLDED, WASHSTAND};
use drawing::door_fittings::{self, Kind, Laid, Open};
use drawing::door_leaf::Leaf;
use drawing::fittings::{EveryPart, Fittings};
use drawing::furniture_fittings::BERTH;
use drawing::hinge_swing::Hinge;
use drawing::machinery_fittings;
use drawing::room_kinds;
use drawing::ship_drawing;
use drawing::ship_fittings;
use drawing::survey::Survey;
use glam::{Quat, Vec3};
use sim::rect2::Rect2;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::ShipRamp;
use sim::vec2::Vec2;
use std::collections::{BTreeMap, BTreeSet, HashMap};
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

/// No leaf had a wall to fold on, and a cabin stood open to its passage (ADR 0412).
#[test]
fn a_doorway_with_no_leaf_is_curtained_where_a_body_shuts_itself_in() {
    let mut hung = 0;
    for name in common::FLEET {
        let layout = common::ship(name);
        if layout.structure.is_none() {
            continue;
        }
        let survey = Survey::new(&layout);
        let kinds = survey.kinds();
        let laid = laid(&layout);
        for (at, doorway) in laid.doorways.iter().enumerate() {
            let middle = (doorway.from + doorway.to) * 0.5;
            let wanted = [doorway.low - 0.3, doorway.high + 0.3]
                .into_iter()
                .filter_map(|across| {
                    let spot = doorway.point(middle, across, doorway.sill);
                    layout.rooms.iter().position(|room| {
                        (room.floor_height - doorway.sill).abs() < 0.05
                            && room.area.has_point(Vec2::new(spot.x, spot.z))
                    })
                })
                .any(|room| room_kinds::wants_a_door(&layout.rooms[room], kinds[room]));
            let bare = laid.faces[at] < 0 && doorway.kind == Kind::Wood;
            assert_eq!(
                laid.curtains[at].is_some(),
                bare && wanted,
                "{name}: the doorway at {:?}",
                doorway.point(middle, doorway.low, doorway.sill)
            );
            hung += usize::from(laid.curtains[at].is_some());
        }
    }
    assert!(hung > 20, "{hung} curtains");
}

/// Her boiler rooms' ladders climb in casings of plate, not of panelling (ADR 0412).
#[test]
fn a_doorway_at_the_head_of_a_boiler_rooms_ladder_is_framed_in_steel() {
    let layout = common::ship("titanic");
    let doorways = door_fittings::doorways(&layout);
    let mut cased = 0;
    let climbs = |ramp: &&ShipRamp| (ramp.end_height - ramp.start_height).abs() > 9.0;
    for ladder in layout.ramps.iter().filter(climbs) {
        let head = ladder.end_point(i32::from(ladder.end_height > ladder.start_height));
        for doorway in &doorways {
            let middle = (doorway.from + doorway.to) * 0.5;
            let at = doorway.point(middle, doorway.low, doorway.sill);
            if at.distance_to(head) < 0.6 {
                assert_eq!(doorway.kind, Kind::Steel, "the doorway at {at:?}");
                cased += 1;
            }
        }
    }
    assert!(cased >= 5, "{cased} casings with a doorway");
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
    let kept = |leaves: &[Leaf]| {
        let mut rooms: BTreeMap<usize, usize> = BTreeMap::new();
        for placed in cabins::placements(&survey, sorting, Some(leaves)) {
            if [BERTH, FOLDED, WASHSTAND].contains(&placed.part) {
                *rooms.entry(placed.room).or_insert(0) += 1;
            }
        }
        rooms
    };
    let without = kept(&laid.leaves[..unleant]);
    let with = kept(&laid.leaves);
    for (room, held) in &without {
        let now = with.get(room).copied().unwrap_or(0);
        assert!(
            now >= *held,
            "{}: {held} to {now}",
            layout.rooms[*room].name
        );
    }
}

/// How far the outlines of two things may pass each other before one is seen to stand in the other.
const GRAZES: f32 = 0.02;

#[derive(Clone, Copy, Debug)]
struct Bulk {
    low: Vec3,
    high: Vec3,
}

impl Bulk {
    fn holds(&self, at: Vec3) -> bool {
        at.cmpgt(self.low + GRAZES).all() && at.cmplt(self.high - GRAZES).all()
    }

    fn meets(&self, other: &Bulk) -> bool {
        let deep = self.high.min(other.high) - self.low.max(other.low);
        deep.cmpgt(Vec3::splat(GRAZES)).all()
    }
}

struct Hangs {
    what: String,
    bulk: Bulk,
}

const HANGERS: [&str; 6] = [
    "CabinFittings",
    "CorridorFittings",
    "HouseDressing",
    "PublicFittings",
    "RoomDressing",
    "ServiceFittings",
];

/// Of a machinery space only these hang: its pipes and frames run along the hull behind all else.
const HUNG_BELOW: [&str; 2] = [machinery_fittings::GAUGE_BOARD, machinery_fittings::BUCKETS];

/// Thinner than a leaf keeps off its wall: a tile frieze or a dado, part of the wall.
const LINING: f32 = 0.06;

/// In the Titanic's cabins with no other place for one: clear of the door as it lies open.
const BERTHS_BEHIND: usize = 32;

/// All that hangs in her rooms and is no solid of her data, each part by its model's own size.
fn hung(fittings: &Fittings, models: &HashMap<String, Bounds>) -> Vec<Hangs> {
    let mut found = Vec::new();
    for placed in &fittings.placements {
        let Some(model) = models.get(placed.part.as_ref()) else {
            continue;
        };
        let lining = model.hi.z - model.lo.z < LINING && placed.part != cabins::CURTAINS;
        let part = placed.part.as_ref();
        let hangs = HANGERS.contains(&placed.family) || HUNG_BELOW.contains(&part);
        if !hangs || !placed.inside || lining {
            continue;
        }
        let corners = (0..8).map(|corner| {
            let pick = |bit: usize, low: f32, high: f32| if corner & bit == 0 { low } else { high };
            placed.place.transform_point3(Vec3::new(
                pick(1, model.lo.x, model.hi.x),
                pick(2, model.lo.y, model.hi.y),
                pick(4, model.lo.z, model.hi.z),
            ))
        });
        let mut bulk = Bulk {
            low: Vec3::INFINITY,
            high: Vec3::NEG_INFINITY,
        };
        for corner in corners {
            bulk.low = bulk.low.min(corner);
            bulk.high = bulk.high.max(corner);
        }
        let middle = axes::to_sim((bulk.low + bulk.high) * 0.5);
        let stands = fittings.layout().blockers.iter().any(|solid| {
            let plan = Vec2::new(middle.x, middle.z);
            solid.area.has_point(plan) && solid.bottom < middle.y && middle.y < solid.top + 0.1
        });
        if !stands {
            found.push(Hangs {
                what: format!("{} {}", placed.family, placed.part),
                bulk,
            });
        }
    }
    found
}

/// Points on a leaf at each few degrees from where it lies open to its doorway shut.
fn swept(hinge: &Hinge, open: f32, tall: f32) -> Vec<Vec3> {
    let mut points = Vec::new();
    for turn in 0..=(open / 0.1) as i32 {
        let across = Quat::from_axis_angle(hinge.axis, turn as f32 * 0.1) * (hinge.arm * 2.0);
        for along in 1..=20 {
            for up in 0..=(tall / 0.1) as i32 {
                let out = across * (along as f32 / 20.0);
                points.push(hinge.pin + out + Vec3::Y * (up as f32 * 0.1));
            }
        }
    }
    points
}

/// A slung berth ran through an open door, and a curtain across a doorway (ADR 0564).
#[test]
fn nothing_hangs_where_a_door_swings_nor_across_its_doorway() {
    let models = model_sizes::every_part();
    let mut wrong: BTreeMap<String, usize> = BTreeMap::new();
    let mut behind = BTreeSet::new();
    for name in common::FLEET {
        let layout = common::ship(name);
        if layout.structure.is_none() {
            continue;
        }
        let mut fittings = Fittings::new(&EveryPart, &layout, ship_drawing::indoors(&layout));
        ship_fittings::dress(&mut fittings);
        let laid = laid(&layout);
        let hung = hung(&fittings, &models);
        let mut leaves = (fittings.placements.iter())
            .filter(|placed| placed.family == "DoorFittings")
            .filter_map(|placed| placed.hinge.as_ref());
        for (at, doorway) in laid.doorways.iter().enumerate() {
            let tall = (doorway.head - doorway.sill).min(2.1) as f32;
            // A side wall flush with a jamb has its handrail or its pipes this far before the doorway.
            let (from, to) = (doorway.from + 0.15, doorway.to - 0.15);
            let ends = [
                axes::point(doorway.point(from, doorway.low - 0.05, doorway.sill + 0.1)),
                axes::point(doorway.point(to, doorway.high + 0.05, doorway.sill)),
            ];
            let passage = Bulk {
                low: ends[0].min(ends[1]),
                high: ends[0].max(ends[1]).with_y(ends[1].y + tall - 0.05),
            };
            let across = hung.iter().filter(|each| each.bulk.meets(&passage));
            let mut at_fault: Vec<(&Hangs, &str)> = across.map(|each| (each, "across")).collect();
            if laid.faces[at] >= 0 {
                let (open, leaves_here) = match laid.open[at] {
                    Open::Back => (3.07, 1),
                    Open::Pair => (3.07, 2),
                    Open::Square => (1.57, 1),
                    Open::Leant => (1.57 + laid.lean[at], 1),
                };
                for _ in 0..leaves_here {
                    let hinge = leaves.next().expect("a leaf at each doorway laid with one");
                    let points = swept(hinge, open, tall);
                    let low = points.iter().copied().reduce(Vec3::min).unwrap_or_default();
                    let high = points.iter().copied().reduce(Vec3::max).unwrap_or_default();
                    let round = Bulk {
                        low: low - 0.1,
                        high: high + 0.1,
                    };
                    let rolls = swept(hinge, hinge.high, tall);
                    for each in hung.iter().filter(|each| each.bulk.meets(&round)) {
                        let within = |points: &[Vec3]| points.iter().any(|&p| each.bulk.holds(p));
                        if within(&rolls) {
                            at_fault.push((each, "struck as she rolls by"));
                        } else if within(&points) {
                            at_fault.push((each, "swept by"));
                        }
                    }
                }
            }
            for (each, how) in at_fault {
                let berth = each.what == "CabinFittings berth";
                if berth && name == "titanic" && how != "struck as she rolls by" {
                    let at = each.bulk.low * 100.0;
                    behind.insert((at.x as i32, at.y as i32, at.z as i32));
                    continue;
                }
                println!(
                    "{name}: {} {how} the doorway {passage:?}: {:?}",
                    each.what, each.bulk
                );
                *wrong
                    .entry(format!("{name} {how} {}", each.what))
                    .or_insert(0) += 1;
            }
        }
    }
    let list: Vec<String> = wrong
        .iter()
        .map(|(what, n)| format!("{n} {what}"))
        .collect();
    assert!(wrong.is_empty(), "\n{}", list.join("\n"));
    assert_eq!(
        behind.len(),
        BERTHS_BEHIND,
        "berths slung where a door would shut"
    );
}
