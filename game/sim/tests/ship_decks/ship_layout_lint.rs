//! C#'s ShipLayoutLintTests, from the Godot tests/unit/core/test_ship_layout_lint.gd: §5's
//! layout lint over every layout under data/ships/ — the shape of a ship, not any one ship's
//! numbers. A layout is her data's (no baked authoring scene here); C#'s OneTimeSetUp a OnceLock.

use sim::surfaces::ObstacleBody;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use indexmap::IndexMap;

use crate::common::{bots, data_root, deck, sinking};
use crate::told::{hundredths, text2, text3, text_rect};
use sim::ai::way_through::{Doorway, WayThrough};
use sim::ai::WalkGraph;
use sim::plane_shapes::PlaneShapes;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_bonus_spot::ShipBonusSpot;
use sim::ship_platform::ShipPlatform;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::ship_room::ShipRoom;
use sim::surfaces::Surfaces;
use sim::{
    Geometry2D, SeedStreams, Shared, ShipLayout, ShipPose, SimMath, SinkScenario, SinkSchedule,
    Ticks, Vec2, Vec3,
};

const SHIPS: &str = "ships";

/// §5: doors are openings about 1.1 m wide; none narrower than a metre.
const MIN_DOOR: f64 = 1.0;

/// A wall is a box blocker this thin, or thinner (§5: walls are 0.2 m).
const WALL: f64 = 0.2;

/// How far apart the clear width rule looks along a room.
const HEADROOM_STEP: f64 = 0.25;

/// How near two heights are to be one: a Vec3 holds a point's in single precision.
const LEVEL: f64 = 0.0001;

/// Every layout under data/ships/, by path in ordinal order, each loaded once: no test here
/// changes one.
fn layouts() -> &'static [(String, Arc<ShipLayout>)] {
    static LOADED: OnceLock<Vec<(String, Arc<ShipLayout>)>> = OnceLock::new();
    LOADED.get_or_init(|| {
        let folder = data_root().join(SHIPS);
        let mut files: Vec<String> = std::fs::read_dir(&folder)
            .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
            .filter_map(|entry| {
                let path = entry.expect("a ship's file").path();
                if path
                    .extension()
                    .is_some_and(|extension| extension == "json")
                {
                    path.file_stem()
                        .map(|stem| stem.to_string_lossy().into_owned())
                } else {
                    None
                }
            })
            .collect();
        files.sort();
        files
            .into_iter()
            .map(|file| {
                let layout = Arc::new(deck::layout(&file));
                (format!("{SHIPS}/{file}.json"), layout)
            })
            .collect()
    })
}

fn has(path: &str) -> bool {
    layouts().iter().any(|(key, _)| key == path)
}

fn surfaces_of(layout: &ShipLayout) -> Surfaces {
    deck::surfaces(&Arc::new(layout.clone()))
}

fn shared_surfaces(layout: &Arc<ShipLayout>) -> Shared<Surfaces> {
    Shared::new(deck::surfaces(layout))
}

/// The thin box blockers of a layout: its walls, and the lintels over doors.
fn walls(layout: &ShipLayout) -> Vec<&ShipBlocker> {
    layout
        .blockers
        .iter()
        .filter(|blocker| {
            let size = blocker.area.size;
            blocker.shape == BlockerShape::Box && SimMath::min(size.x, size.y) <= WALL + 0.001
        })
        .collect()
}

/// Every room of a layout's narrower than a body (#414), described: its narrowest walkable
/// span across its short side between its walls' faces, looked across every HEADROOM_STEP along
/// it; past a side with no wall the span runs on into the room beyond, up to a body's breadth.
fn clear_width_problems(layout: &ShipLayout) -> Vec<String> {
    let rules = deck::rules();
    let body = rules.body_radius * 2.0;
    let walls = walls(layout);
    let mut found = Vec::new();
    for room in &layout.rooms {
        let area = room.area;
        let across = if area.size.x < area.size.y { 0 } else { 1 };
        let along = 1 - across;
        let low = area.position[across];
        let high = area.end()[across];
        let mut round_it: Vec<Rect2> = Vec::new();
        for wall in &walls {
            let r#box = wall.area;
            if !PlaneShapes::overlaps(
                room.floor_height,
                rules.crawl_height,
                rules.step_height,
                wall.bottom,
                wall.top,
            ) || !r#box.intersects(area.grow(body), false)
                || r#box.size[across] > r#box.size[along]
                || (r#box.position[across] > low + WALL && r#box.end()[across] < high - WALL)
            {
                continue;
            }

            round_it.push(r#box);
        }

        let mut first = area.position[along] + WALL;
        let mut last = area.end()[along] - WALL;
        if first > last {
            first = (area.position[along] + area.end()[along]) * 0.5;
            last = first;
        }

        let mut at = first;
        while at <= last + LEVEL {
            let mut cuts: Vec<Vec2> = round_it
                .iter()
                .filter(|r#box| r#box.position[along] <= at && at <= r#box.end()[along])
                .map(|r#box| Vec2::new(r#box.position[across], r#box.end()[across]))
                .collect();
            cuts.sort_by(|a, b| Vec2::compare(*a, *b));
            let mut widest: f64 = 0.0;
            let mut reached = low - body;
            cuts.push(Vec2::new(high + body, high + body).held());
            for cut in cuts {
                if cut.x > reached && cut.x > low && reached < high {
                    widest = SimMath::max(widest, cut.x - reached);
                }

                reached = SimMath::max(reached, cut.y);
            }

            if widest < body {
                found.push(format!(
                    "{} at {}: {} m clear, narrower than a body ({} m)",
                    room.name,
                    text2(area.position),
                    hundredths(widest),
                    hundredths(body)
                ));
                break;
            }

            at += HEADROOM_STEP;
        }
    }

    found
}

/// Every reason a bonus spot of a layout's (#308) is not where a bonus can lie, described: each
/// lies in one of her rooms below her main deck, inside its area at its floor's height, on a
/// platform there, on no stair or ramp and in no blocker or wall.
fn spot_problems(layout: &ShipLayout) -> Vec<String> {
    let step = deck::rules().step_height;
    let surfaces = surfaces_of(layout);
    let mut found = Vec::new();
    for (index, spot) in layout.bonus_spots.iter().enumerate() {
        let named = format!("bonus spot {index} at {}", text3(spot.point));
        if spot.room < 0 || spot.room as usize >= layout.rooms.len() {
            found.push(format!("{named}: in no room of hers"));
            continue;
        }

        let room = &layout.rooms[spot.room as usize];
        if room.floor_height >= 0.0 {
            found.push(format!(
                "{named}: in {}, not below her main deck",
                room.name
            ));
        }

        if !room.holds(spot.point, step) {
            found.push(format!("{named}: outside {}", room.name));
        }

        let under = surfaces.under(spot.point, step, Surfaces::NONE);
        let on_ramp = under != Surfaces::NONE && surfaces.is_ramp(under);
        if on_ramp || on_a_stair(layout, spot.point, step) {
            found.push(format!("{named}: on a stair or a ramp"));
        } else if in_a_blocker(layout, spot.point, step) {
            found.push(format!("{named}: inside a blocker or a wall"));
        } else if under == Surfaces::NONE
            || under >= surfaces.platform_count()
            || SimMath::abs(surfaces.height_at(under, spot.point) - spot.point.y) > LEVEL
        {
            found.push(format!("{named}: on no floor"));
        }
    }

    found
}

/// Whether a point lies on or under one of a layout's stairs and ramps: inside its plan, from
/// a step under its foot up to a step over it there.
fn on_a_stair(layout: &ShipLayout, point: Vec3, step: f64) -> bool {
    layout.ramps.iter().any(|ramp| {
        ramp.contains(point.x, point.z)
            && point.y >= ramp.base() - step
            && point.y <= ramp.height_at(point.x, point.z) + step
    })
}

/// Whether a point lies in one of a layout's blockers: inside its plan, standing from no higher
/// than a step over the point to above it — one flush under its floor is under it.
fn in_a_blocker(layout: &ShipLayout, point: Vec3, step: f64) -> bool {
    let at = Vec2::new(point.x, point.z);
    layout.blockers.iter().any(|blocker| {
        let inside = if blocker.shape == BlockerShape::Cylinder {
            at.distance_to(blocker.centre) < blocker.radius
        } else {
            blocker.area.has_point(at)
        };
        inside && blocker.bottom <= point.y + step && blocker.top > point.y + LEVEL
    })
}

/// Every room of a layout's below her main deck without exactly one bonus spot (#312).
fn room_spot_problems(layout: &ShipLayout) -> Vec<String> {
    let mut spots = vec![0; layout.rooms.len()];
    for spot in &layout.bonus_spots {
        if spot.room >= 0 && (spot.room as usize) < layout.rooms.len() {
            spots[spot.room as usize] += 1;
        }
    }

    let mut found = Vec::new();
    for (index, room) in layout.rooms.iter().enumerate() {
        if room.floor_height < 0.0 && spots[index] != 1 {
            found.push(format!(
                "room {index}, {}: {} bonus spots, not one",
                room.name, spots[index]
            ));
        }
    }

    found
}

#[test]
fn layouts_are_found() {
    assert!(has(&format!("{SHIPS}/flat_deck.json")));
    assert!(has(&format!("{SHIPS}/steamer.json")));
}

#[test]
fn ramps_join_platforms_at_their_heights() {
    for (path, layout) in layouts() {
        let surfaces = surfaces_of(layout);
        for ramp in 0..layout.ramps.len() {
            let joined = surfaces.joins(surfaces.ramp_surface(ramp as i32));
            let heights = [
                layout.ramps[ramp].start_height,
                layout.ramps[ramp].end_height,
            ];
            for end in 0..2 {
                assert_ne!(
                    joined[end],
                    Surfaces::NONE,
                    "{path}: ramp {ramp} end {end} joins nothing"
                );
                assert_eq!(layout.platforms[joined[end] as usize].height, heights[end]);
            }

            assert_ne!(
                joined[0], joined[1],
                "{path}: ramp {ramp} joins two platforms"
            );
        }
    }
}

#[test]
fn spawns_stand_on_platforms() {
    let step = deck::rules().step_height;
    for (path, layout) in layouts() {
        let surfaces = surfaces_of(layout);
        for &spawn in &layout.spawns {
            let surface = surfaces.under(spawn, step, Surfaces::NONE);
            let named = format!("{path}: spawn {}", text3(spawn));
            assert_ne!(surface, Surfaces::NONE, "{named} stands on nothing");
            assert!(!surfaces.is_ramp(surface), "{named} is on a ramp");
            assert!(
                (surfaces.height_at(surface, spawn) - spawn.y).abs() <= 0.0001,
                "{named}"
            );
        }
    }
}

/// A body set down at a seat stands clear: no blocker, crate or edge holds it back there.
#[test]
fn spawns_stand_clear_of_every_blocker() {
    let rules = deck::rules();
    for (path, layout) in layouts() {
        let surfaces = surfaces_of(layout);
        for &spawn in &layout.spawns {
            let contacts = surfaces.obstacle_contacts(
                &ObstacleBody {
                    ship_point: spawn,
                    radius: rules.body_radius,
                    body_height: rules.body_height,
                    step: rules.step_height,
                    except_prop: Surfaces::NONE,
                    crawl_height: f64::INFINITY,
                    crawl_reach: -1.0,
                    there: false,
                },
                None,
            );
            assert!(
                contacts.is_empty(),
                "{path}: spawn {} is held back",
                text3(spawn)
            );
        }
    }
}

#[test]
fn no_overlapping_same_height_platforms() {
    for (path, layout) in layouts() {
        let platforms = &layout.platforms;
        for first in 0..platforms.len() {
            for second in first + 1..platforms.len() {
                let a = &platforms[first];
                let b = &platforms[second];
                let same_height = SimMath::is_equal_approx(a.height, b.height);

                // Rectangles are single precision: two that abut may meet by a hair.
                assert!(
                    !(same_height && a.area.grow(-0.001).intersects(b.area, false)),
                    "{path}: platforms {first} and {second} overlap"
                );
            }
        }
    }
}

#[test]
fn every_room_has_a_door() {
    // Or a stair up out of it: the steamer's stokehold is left by the stairs to its galleries
    // (#74). A door is any gap a body gets through, crawling if it must.
    let rules = deck::rules();
    let mut rooms = 0;
    for (path, layout) in layouts() {
        let mut surfaces = surfaces_of(layout);
        for room in &layout.rooms {
            rooms += 1;
            let mut wide = room
                .doors(&mut surfaces, rules.crawl_height, rules.step_height)
                .iter()
                .filter(|door| door.width() >= rules.body_radius * 2.0)
                .count();
            for ramp in &layout.ramps {
                let low = if ramp.start_height < ramp.end_height {
                    0
                } else {
                    1
                };
                if room.holds(ramp.end_point(low), rules.step_height) {
                    wide += 1;
                }
            }

            assert!(wide > 0, "{path}: {} has no door", room.name);
        }
    }

    assert!(rooms > 0, "the steamer has rooms");
}

#[test]
fn doors_are_at_least_a_metre_wide() {
    let rules = deck::rules();
    for (path, layout) in layouts() {
        let mut surfaces = surfaces_of(layout);
        for room in &layout.rooms {
            for door in room.doors(&mut surfaces, rules.crawl_height, rules.step_height) {
                assert!(
                    door.width() >= MIN_DOOR,
                    "{path}: {} has a gap of {} m at {}",
                    room.name,
                    hundredths(door.width()),
                    text2(door.middle())
                );
            }
        }
    }
}

/// Every floor of a layout's rooms that takes no body: under crawl_height, or under standing and
/// not a crawl space; and a crawl space with nowhere too low to stand. Looked at every
/// HEADROOM_STEP, a body's radius in from the walls.
fn headroom_problems(layout: &ShipLayout) -> Vec<String> {
    let rules = deck::rules();
    let step = rules.step_height;
    let surfaces = surfaces_of(layout);
    let mut found = Vec::new();
    for room in &layout.rooms {
        let inner = room.area.grow(-(rules.body_radius + (WALL * 0.5)));
        let mut crawled = false;
        let mut x = inner.position.x;
        while x <= inner.end().x {
            let mut z = inner.position.y;
            while z <= inner.end().y {
                let mut feet = Vec3::new(x, room.floor_height, z).held();
                let under = surfaces.under(feet, step, Surfaces::NONE);
                z += HEADROOM_STEP;
                if under == Surfaces::NONE || under >= surfaces.platform_count() {
                    continue;
                }

                feet = feet.with_y(surfaces.height_at(under, feet)).held();
                let headroom = rules.headroom(&surfaces, feet);
                if headroom < rules.crawl_height {
                    found.push(format!(
                        "{}: {} m over {}, too low to crawl",
                        room.name,
                        hundredths(headroom),
                        text3(feet)
                    ));
                } else if headroom < rules.body_height && !room.crawl_space {
                    found.push(format!(
                        "{}: {} m over {}, not a crawl space",
                        room.name,
                        hundredths(headroom),
                        text3(feet)
                    ));
                }

                crawled = crawled || headroom < rules.body_height;
            }

            x += HEADROOM_STEP;
        }

        if room.crawl_space && !crawled {
            found.push(format!(
                "{}: a crawl space with headroom to stand everywhere",
                room.name
            ));
        }
    }

    found
}

#[test]
fn every_floor_in_a_room_has_headroom_to_stand_or_is_a_crawl_space() {
    for (path, layout) in layouts() {
        let found = headroom_problems(layout);
        assert!(found.is_empty(), "{path}: {found:?}");
    }
}

#[test]
fn the_headroom_rule_bites() {
    // The flat deck with a roof over x 0…4 and a room under it — test data. A metre's headroom
    // is a crawl space's, 0.6 m nobody's; a room in the open is no crawl space.
    let roofed = |roof_height: f64, crawl_space: bool| {
        let mut layout = deck::layout("flat_deck");
        let roof = ShipPlatform {
            area: Rect2::from_xywh(0.0, -4.0, 4.0, 8.0),
            height: roof_height,
            ..ShipPlatform::default()
        };
        layout.rooms = vec![ShipRoom {
            name: "under the roof".into(),
            area: roof.area,
            crawl_space,
            ..ShipRoom::default()
        }];
        layout.platforms.push(roof);
        layout
    };
    assert!(
        headroom_problems(&roofed(1.0, true)).is_empty(),
        "a crawl space"
    );
    let unmarked = headroom_problems(&roofed(1.0, false));
    assert!(!unmarked.is_empty(), "unmarked, it is too low");
    assert!(unmarked[0].contains("not a crawl space"));
    let low = headroom_problems(&roofed(0.6, true));
    assert!(!low.is_empty(), "under crawl_height, it takes nobody");
    assert!(low[0].contains("too low to crawl"));
    assert_eq!(
        headroom_problems(&roofed(3.0, true)),
        vec!["under the roof: a crawl space with headroom to stand everywhere"]
    );
}

#[test]
fn every_room_is_at_least_a_body_wide() {
    for (path, layout) in layouts() {
        let found = clear_width_problems(layout);
        assert!(found.is_empty(), "{path}: {found:?}");
    }
}

#[test]
fn the_clear_width_rule_bites() {
    // The flat deck with a strip along her and a room beside it, test data: walled both sides
    // 0.85 m apart it is 0.65 m clear; open along one side it counts the room beside it; 1.2 m
    // apart it is wide enough. A closet's sides in a room, or a wall across one, narrow nothing.
    let strip = |width: f64, walled_beside: bool| {
        let mut layout = deck::layout("flat_deck");
        let mut sides = vec![0.0, width + 1.2];
        if walled_beside {
            sides.push(width);
        }

        layout.blockers = sides
            .iter()
            .map(|&z| ShipBlocker {
                area: Rect2::from_xywh(-3.0, z - (WALL * 0.5), 6.0, WALL),
                top: 2.5,
                ..ShipBlocker::default()
            })
            .collect();
        layout.rooms = vec![
            ShipRoom {
                name: "strip".into(),
                area: Rect2::from_xywh(-3.0, 0.0, 6.0, width),
                ..ShipRoom::default()
            },
            ShipRoom {
                name: "beside".into(),
                area: Rect2::from_xywh(-3.0, width, 6.0, 1.2),
                ..ShipRoom::default()
            },
        ];
        layout
    };
    assert_eq!(
        clear_width_problems(&strip(0.85, true)),
        vec!["strip at (-3.0, 0.0): 0.65 m clear, narrower than a body (0.80 m)"],
        "walled both sides"
    );
    assert!(
        clear_width_problems(&strip(0.85, false)).is_empty(),
        "open beside"
    );
    assert!(
        clear_width_problems(&strip(1.2, true)).is_empty(),
        "wide enough"
    );
    let mut closeted = strip(1.6, true);
    for r#box in [
        Rect2::from_xywh(-1.0, 0.6, 1.0, 0.06),
        Rect2::from_xywh(-1.0, 0.6, 0.06, 0.5),
        Rect2::from_xywh(2.0, 0.0, 0.06, 1.6),
    ] {
        closeted.blockers.push(ShipBlocker {
            area: r#box,
            top: 2.5,
            ..ShipBlocker::default()
        });
    }

    assert!(
        clear_width_problems(&closeted).is_empty(),
        "a closet, a wall across"
    );
}

#[test]
fn every_bonus_spot_lies_on_a_floor_in_a_room_below_her_main_deck() {
    for (path, layout) in layouts() {
        let found = spot_problems(layout);
        assert!(found.is_empty(), "{path}: {found:?}");
    }
}

/// Every ship has one bonus spot in each room below her main deck (#312), so bonuses come
/// aboard whichever ship is picked.
#[test]
fn every_room_below_her_main_deck_has_one_bonus_spot() {
    let mut below = 0;
    for (path, layout) in layouts() {
        let found = room_spot_problems(layout);
        assert!(found.is_empty(), "{path}: {found:?}");
        below += layout
            .rooms
            .iter()
            .filter(|room| room.floor_height < 0.0)
            .count();
    }

    assert!(below > 0, "her rooms below her main deck");
}

#[test]
fn the_bonus_spot_rule_bites() {
    // The flat deck with a hold under it, test data: its floor running on aft of it and short of
    // its fore end, a stair up out of it to port, a wall across it, a girder under it flush with
    // its floor, and a deckhouse on her main deck. One spot where a bonus can lie, then the rest.
    let spotted = |point: Vec3, room: i32| {
        let mut layout = deck::layout("flat_deck");
        layout.platforms.push(ShipPlatform {
            name: "hold".into(),
            area: Rect2::from_xywh(-8.0, -3.0, 12.0, 6.0),
            height: -4.4,
            ..ShipPlatform::default()
        });
        layout.ramps = vec![ShipRamp {
            area: Rect2::from_xywh(-3.0, 1.9, 3.0, 1.1),
            start_height: -4.4,
            ..ShipRamp::default()
        }];
        layout.blockers = vec![
            ShipBlocker {
                area: Rect2::from_xywh(1.9, -3.0, 0.2, 3.0),
                bottom: -4.4,
                ..ShipBlocker::default()
            },
            ShipBlocker {
                area: Rect2::from_xywh(-6.0, -1.1, 12.0, 0.2),
                bottom: -5.3,
                top: -4.4,
                ..ShipBlocker::default()
            },
        ];
        layout.rooms = vec![
            ShipRoom {
                name: "hold".into(),
                area: Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0),
                floor_height: -4.4,
                ..ShipRoom::default()
            },
            ShipRoom {
                name: "deckhouse".into(),
                area: Rect2::from_xywh(8.0, -3.0, 4.0, 6.0),
                ..ShipRoom::default()
            },
        ];
        layout.bonus_spots = vec![ShipBonusSpot { point, room }];
        layout
    };
    assert!(
        spot_problems(&spotted(Vec3::new(-2.0, -4.4, -1.0).held(), 0)).is_empty(),
        "on the hold's floor"
    );
    let cases = [
        (Vec3::new(5.0, -4.4, 0.0).held(), 0, "on no floor"),
        (
            Vec3::new(2.0, -4.4, -1.0).held(),
            0,
            "inside a blocker or a wall",
        ),
        (Vec3::new(-2.8, -4.4, 2.5).held(), 0, "on a stair or a ramp"),
        (Vec3::new(-7.0, -4.4, 0.0).held(), 0, "outside hold"),
        (
            Vec3::new(10.0, 0.0, 0.0),
            1,
            "in deckhouse, not below her main deck",
        ),
        (Vec3::new(-2.0, -4.4, -1.0).held(), 2, "in no room of hers"),
    ];
    for (point, room, told) in cases {
        assert_eq!(
            spot_problems(&spotted(point, room)),
            vec![format!("bonus spot 0 at {}: {told}", text3(point))]
        );
    }
}

/// A room below her main deck has one bonus spot (#312): with none, or with two, the lint fails
/// it; a room on her main deck needs none. The flat deck with a deckhouse and a hold, test data.
#[test]
fn the_one_spot_per_room_rule_bites() {
    let mut layout = deck::layout("flat_deck");
    layout.rooms = vec![
        ShipRoom {
            name: "deckhouse".into(),
            area: Rect2::from_xywh(8.0, -3.0, 4.0, 6.0),
            ..ShipRoom::default()
        },
        ShipRoom {
            name: "hold".into(),
            area: Rect2::from_xywh(-6.0, -3.0, 12.0, 6.0),
            floor_height: -4.4,
            ..ShipRoom::default()
        },
    ];
    let told: [Vec<&str>; 3] = [
        vec!["room 1, hold: 0 bonus spots, not one"],
        vec![],
        vec!["room 1, hold: 2 bonus spots, not one"],
    ];
    for (count, told) in told.iter().enumerate() {
        layout.bonus_spots = (0..count)
            .map(|_| ShipBonusSpot {
                point: Vec3::new(-2.0, -4.4, -1.0).held(),
                room: 1,
            })
            .collect();
        assert_eq!(room_spot_problems(&layout), *told, "{count} in the hold");
    }
}

#[test]
fn no_wall_crosses_a_stair_or_an_opening() {
    // Nothing thin and solid stands where a body on a stair would meet it — on the stair, in the
    // opening over it, or in a body's width before either end.
    let rules = deck::rules();
    let lead = rules.body_radius * 2.0;
    for (path, layout) in layouts() {
        let walls = walls(layout);
        for (index, ramp) in layout.ramps.iter().enumerate() {
            let area = ramp.area;
            let (before, past) = if ramp.axis == RampAxis::X {
                (
                    Rect2::from_xywh(area.position.x - lead, area.position.y, lead, area.size.y),
                    Rect2::from_xywh(area.end().x, area.position.y, lead, area.size.y),
                )
            } else {
                (
                    Rect2::from_xywh(area.position.x, area.position.y - lead, area.size.x, lead),
                    Rect2::from_xywh(area.position.x, area.end().y, area.size.x, lead),
                )
            };

            for wall in &walls {
                for place in [area, before, past] {
                    if !place.grow(-0.001).intersects(wall.area, false) {
                        continue;
                    }

                    // The heights a body's feet take there: along the stair, or held at the
                    // height of the end it stands beyond.
                    let overlap = intersection(place, wall.area);
                    let one = ramp.height_at(overlap.position.x, overlap.position.y);
                    let other = ramp.height_at(overlap.end().x, overlap.end().y);
                    let low = SimMath::min(one, other);
                    let high = SimMath::max(one, other);
                    assert!(
                        !(wall.bottom < high + rules.body_height
                            && wall.top > low + rules.step_height),
                        "{path}: the wall at {} crosses ramp {index}",
                        text_rect(wall.area)
                    );
                }
            }
        }
    }
}

/// Godot's Rect2.intersection: what two rectangles share, an empty one where they do not meet.
fn intersection(a: Rect2, b: Rect2) -> Rect2 {
    if !a.intersects(b, false) {
        return Rect2::from_xywh(0.0, 0.0, 0.0, 0.0);
    }

    let position = Vec2::new(
        SimMath::max(a.position.x, b.position.x),
        SimMath::max(a.position.y, b.position.y),
    );
    let a_end = a.end();
    let b_end = b.end();
    let end = Vec2::new(
        SimMath::min(a_end.x, b_end.x),
        SimMath::min(a_end.y, b_end.y),
    );
    Rect2::new(position, end - position)
}

/// How far the spans a–b and c–d run together along one line; 0 when they do not share it.
fn shared(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f64 {
    let along = (b - a).held().normalized().held();
    let across = Vec2::new(-along.y, along.x);
    let to_c = (c - a).held();
    let to_d = (d - a).held();
    if SimMath::abs(to_c.dot(across)) > 0.01 || SimMath::abs(to_d.dot(across)) > 0.01 {
        return 0.0;
    }

    let from = SimMath::min(to_c.dot(along), to_d.dot(along));
    let to = SimMath::max(to_c.dot(along), to_d.dot(along));
    SimMath::max(
        0.0,
        SimMath::min(to, a.distance_to(b)) - SimMath::max(from, 0.0),
    )
}

#[test]
fn no_railing_crosses_a_stair_end() {
    // A stair's end is open onto the deck at its height: no railing on that deck runs across it
    // (the Titanic's forecastle stairs, railed over at their heads).
    for (path, layout) in layouts() {
        for (index, ramp) in layout.ramps.iter().enumerate() {
            for end in 0..2 {
                let edge = ramp.end_edge(end);
                let height = if end == 0 {
                    ramp.start_height
                } else {
                    ramp.end_height
                };
                for railing in &layout.railings {
                    if !SimMath::is_equal_approx(
                        layout.platforms[railing.platform as usize].height,
                        height,
                    ) {
                        continue;
                    }

                    assert!(
                        shared(edge[0], edge[1], railing.from, railing.to) < 0.05,
                        "{path}: the railing {}–{} crosses ramp {index}'s end {end}",
                        text2(railing.from),
                        text2(railing.to)
                    );
                }
            }
        }
    }
}

/// Every prop of hers (#273) starts where it can: on the deck, on a surface at its height and
/// held back by nothing; hung, on its span's line between its ends, at its deck's height.
#[test]
fn props_start_on_a_surface_clear_of_blockers_or_on_their_span() {
    let step = deck::rules().step_height;
    for (path, layout) in layouts() {
        let surfaces = surfaces_of(layout);
        for (index, prop) in layout.props.iter().enumerate() {
            let named = format!("{path}: prop {index} at {}", text3(prop.pos));
            if prop.railing != -1 {
                let span = &layout.railings[prop.railing as usize];
                let at = Vec2::new(prop.pos.x, prop.pos.z);
                let on = Geometry2D::get_closest_point_to_segment(at, span.from, span.to);
                assert!(on.distance_to(at) <= 0.001, "{named}: on its span");
                let deck = layout.platforms[span.platform as usize].height;
                assert!(
                    (prop.pos.y - deck).abs() <= 0.001,
                    "{named}: at its deck's height"
                );
                continue;
            }

            let surface = surfaces.under(prop.pos, step, index as i32);
            assert_ne!(surface, Surfaces::NONE, "{named} stands on nothing");
            assert!(
                (surfaces.height_at(surface, prop.pos) - prop.pos.y).abs() <= 0.0001,
                "{named}"
            );
            let contacts = surfaces.obstacle_contacts(
                &ObstacleBody {
                    ship_point: prop.pos,
                    radius: prop.radius,
                    body_height: prop.height,
                    step,
                    except_prop: index as i32,
                    crawl_height: f64::INFINITY,
                    crawl_reach: -1.0,
                    there: false,
                },
                None,
            );
            assert!(contacts.is_empty(), "{named} is held back");
        }
    }
}

/// How many ramps join each open deck of a layout — the platforms of one height that touch —
/// by the deck's zone in a graph.
fn routes(layout: &ShipLayout, surfaces: &Shared<Surfaces>, graph: &WalkGraph) -> Vec<i32> {
    let mut routes = vec![0; graph.zone_count() as usize];
    let surfaces = surfaces.borrow();
    for ramp in 0..layout.ramps.len() as i32 {
        for platform in surfaces.joins(surfaces.ramp_surface(ramp)) {
            if platform != Surfaces::NONE {
                routes[graph.deck_of(platform) as usize] += 1;
            }
        }
    }

    routes
}

fn graph(layout: &Arc<ShipLayout>, surfaces: &Shared<Surfaces>) -> WalkGraph {
    WalkGraph::new(
        Arc::clone(layout),
        surfaces.clone(),
        Arc::new(deck::rules()),
    )
}

/// Every flight of a layout's a body cannot walk end to end (#360), described: stacked under
/// another or under a floor too low to crawl under (WayThrough.FlightFault), or one a solid
/// stands in more than a step over its treads (WayThrough.SolidIn, #541).
fn flight_problems(layout: &ShipLayout) -> Vec<String> {
    let rules = Arc::new(deck::rules());
    let layout = Arc::new(layout.clone());
    let surfaces = deck::surfaces(&layout);
    let mut found = Vec::new();
    for index in 0..layout.ramps.len() {
        let mut fault = WayThrough::flight_fault(&surfaces, &rules, &layout, index as i32);
        if fault.is_empty() {
            let held = WayThrough::solid_in(&surfaces, &rules, &layout, index as i32);
            if held != Vec3::INF {
                fault = format!("a solid stands in its run at {}", text3(held));
            }
        }

        if !fault.is_empty() {
            found.push(format!(
                "ramp {index} at {}: {fault}",
                text2(layout.ramps[index].area.position)
            ));
        }
    }

    found
}

/// Every room of a layout's with a doorway onto a floor and none a body goes out through, or
/// none it comes in through, described: a doorway onto a flight, and a flight's end in the room,
/// are its ways both ways; a doorway onto no floor is not counted.
fn room_way_problems(layout: &ShipLayout) -> Vec<String> {
    let layout = Arc::new(layout.clone());
    let surfaces = shared_surfaces(&layout);
    let rules = Arc::new(deck::rules());
    let mut found = Vec::new();
    for room in &layout.rooms {
        let mut onto_floor = false;
        let mut goes_out = false;
        let mut comes_in = false;
        for ramp in &layout.ramps {
            for end in 0..2 {
                if room.holds(ramp.end_point(end), rules.step_height) {
                    goes_out = true;
                    comes_in = true;
                }
            }
        }

        let doors = room.doors(
            &mut surfaces.borrow_mut(),
            rules.crawl_height,
            rules.step_height,
        );
        for door in doors {
            let lead = door.middle() + (door.outward * rules.body_radius * 2.0);
            let (onto, ramp) = {
                let deck = surfaces.borrow();
                let onto = deck.under(
                    Vec3::new(lead.x, room.floor_height, lead.y),
                    rules.step_height,
                    Surfaces::NONE,
                );
                (onto, onto != Surfaces::NONE && deck.is_ramp(onto))
            };
            if door.width() < rules.body_radius * 2.0 || onto == Surfaces::NONE {
                continue;
            }

            if ramp {
                goes_out = true;
                comes_in = true;
                continue;
            }

            onto_floor = true;
            let through = |outward: Vec2| {
                let doorway = Doorway {
                    surfaces: &surfaces,
                    rules: &rules,
                    door: &door,
                    floor_height: room.floor_height,
                    begins: None,
                };
                WayThrough::doorway(
                    &doorway,
                    outward,
                    true,
                    WayThrough::STRIDE,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                )
            };
            if !through(door.outward).is_nan() {
                goes_out = true;
            }

            if !through(-door.outward).is_nan() {
                comes_in = true;
            }
        }

        let mut missing = Vec::new();
        if !goes_out {
            missing.push("out");
        }

        if !comes_in {
            missing.push("in");
        }

        if onto_floor && !missing.is_empty() {
            found.push(format!(
                "{} at {}: no doorway a body goes {} through",
                room.name,
                text2(room.area.position),
                missing.join(" or ")
            ));
        }
    }

    found
}

/// The first platform standing at the main deck's height — the origin's (D6).
fn main_deck(layout: &ShipLayout) -> i32 {
    layout
        .platforms
        .iter()
        .position(|platform| SimMath::is_zero_approx(platform.height))
        .map_or(Surfaces::NONE, |index| index as i32)
}

#[test]
fn every_elevated_platform_has_a_ramp() {
    // A deck may be several platforms that touch (the main deck round its stair openings): the
    // deck needs a ramp, not each of its rectangles.
    for (path, layout) in layouts() {
        let surfaces = shared_surfaces(layout);
        let graph = graph(layout, &surfaces);
        let routes = routes(layout, &surfaces, &graph);
        let mut lowest = f64::INFINITY;
        for platform in &layout.platforms {
            lowest = SimMath::min(lowest, platform.height);
        }

        for (index, platform) in layout.platforms.iter().enumerate() {
            if platform.height > lowest {
                assert!(
                    routes[graph.deck_of(index as i32) as usize] > 0,
                    "{path}: platform {index} has no ramp"
                );
            }
        }
    }
}

#[test]
fn poop_deck_has_two_routes() {
    let mut poop_decks = 0;
    for (path, layout) in layouts() {
        let surfaces = shared_surfaces(layout);
        let graph = graph(layout, &surfaces);
        let routes = routes(layout, &surfaces, &graph);
        for (index, platform) in layout.platforms.iter().enumerate() {
            if platform.name == "poop deck" {
                poop_decks += 1;
                assert!(
                    routes[graph.deck_of(index as i32) as usize] >= 2,
                    "{path}: the poop deck needs two routes"
                );
            }
        }
    }

    assert!(poop_decks > 0, "the steamer has a poop deck");
}

/// The perches of a layout under a scenario's sinking with fewer than two routes, by name: a
/// perch is a platform that, at some second of the sinking, is the highest one standing and dry.
fn lone_perches(layout: &ShipLayout, scenario: &SinkScenario) -> Vec<String> {
    let layout = Arc::new(layout.clone());
    let surfaces = shared_surfaces(&layout);
    let graph = graph(&layout, &surfaces);
    let routes = routes(&layout, &surfaces, &graph);
    let schedule = SinkSchedule::new(
        Arc::new(scenario.clone()),
        layout.freeboard,
        Some(SeedStreams::derive(1, "sink")),
        layout.structure.clone(),
        None,
        None,
        Some(deck::root()),
    );
    let mut lone: Vec<String> = Vec::new();
    let mut tick = 0;
    while tick < schedule.end_tick() {
        let pose = schedule.pose_at(tick);
        tick += Ticks::RATE;
        surfaces.borrow_mut().honour(&pose, None, None, false);
        let deck = surfaces.borrow();
        let perch = deck.highest_platform(&pose);
        if perch == Surfaces::NONE || deck.flooded(perch, &pose) {
            continue;
        }

        let perch_name = &layout.platforms[perch as usize].name;
        if routes[graph.deck_of(perch) as usize] < 2 && !lone.contains(perch_name) {
            lone.push(perch_name.clone());
        }
    }

    lone
}

#[test]
fn no_single_route_perch() {
    // Q6, from SH26: every perch the sinking leaves highest has two ways up — the steamer's
    // bridge, its two stairs side by side down its forward face; from SH27, by the stern, her
    // forecastle, its two stairs.
    let layout = deck::layout("steamer");
    let mut scenario = sinking::scenario("steamer_open_sea");
    scenario.explicit_hit = Some(Arc::new(sinking::hit("fast")));
    assert!(lone_perches(&layout, &scenario).is_empty());
    let mut one_way = deck::layout("steamer");
    let ramps: Vec<ShipRamp> = layout
        .ramps
        .iter()
        .filter(|ramp| {
            !(SimMath::is_equal_approx(ramp.start_height, 4.7) && ramp.area.position.y > 0.0)
        })
        .cloned()
        .collect();
    assert_eq!(
        ramps.len(),
        layout.ramps.len() - 1,
        "the bridge has its starboard stair"
    );
    one_way.ramps = ramps;
    assert_eq!(
        lone_perches(&one_way, &scenario),
        vec!["bridge"],
        "without it, the rule bites"
    );
}

#[test]
fn no_sealed_room() {
    // Every room, and every platform, can be walked to from the main deck: through doorways and
    // up and down ramps, on a level ship.
    let rules = deck::rules();
    for (path, layout) in layouts() {
        let surfaces = shared_surfaces(layout);
        let mut graph = graph(layout, &surfaces);

        // Level, every cell of hers dry: a deck under her waterline is dry inside her (the
        // trawler's lower deck, rev 4).
        let level: Arc<ShipPose> = if layout.structure.is_some() {
            bots::flooded(layout, -layout.freeboard, &IndexMap::new())
        } else {
            SinkSchedule::new(
                Arc::new(sinking::scenario_of(&[[0.0, 0.0, 0.0, 0.0]], 0.0)),
                layout.freeboard,
                Some(SeedStreams::derive(1, "sink")),
                None,
                None,
                None,
                Some(deck::root()),
            )
            .pose_at(0)
        };
        let main_deck = main_deck(layout);
        assert_ne!(main_deck, Surfaces::NONE, "{path}: a main deck");
        let middle = layout.platforms[main_deck as usize].area.get_center();
        let start = Vec3::new(middle.x, 0.0, middle.y);
        let start_surface = surfaces
            .borrow()
            .under(start, rules.step_height, Surfaces::NONE);
        let start_zone = graph.zone_at(start, start_surface);
        let reached: Vec<bool> = (0..graph.zone_count())
            .map(|zone| {
                let route = graph.route(start, start_surface, zone, &level, false);
                zone == start_zone || !route.is_empty()
            })
            .collect();
        for (room, at) in layout.rooms.iter().enumerate() {
            assert!(reached[room], "{path}: {} is sealed", at.name);
        }

        for (index, platform) in layout.platforms.iter().enumerate() {
            let mut walkable = reached[graph.deck_of(index as i32) as usize];
            for (room, on_it) in layout.rooms.iter().enumerate() {
                if SimMath::is_equal_approx(on_it.floor_height, platform.height) {
                    walkable =
                        walkable || (reached[room] && on_it.area.intersects(platform.area, false));
                }
            }

            assert!(walkable, "{path}: platform {index} cannot be walked to");
        }
    }
}

#[test]
fn every_flight_is_walked_end_to_end() {
    for (path, layout) in layouts() {
        let found = flight_problems(layout);
        assert!(found.is_empty(), "{path}: {found:?}");
    }
}

#[test]
fn the_flight_rule_bites() {
    // The flat deck with a flight up a metre over x 0…4 — test data — under a roof, or with
    // another flight stacked over it on up from its head to two metres.
    let built = |roof_height: f64, stacked: bool| {
        let mut layout = deck::layout("flat_deck");
        layout.platforms.push(ShipPlatform {
            area: Rect2::from_xywh(0.0, -4.0, 4.0, 8.0),
            height: roof_height,
            ..ShipPlatform::default()
        });
        let mut flights = vec![Vec2::new(0.0, 1.0)];
        if stacked {
            flights.push(Vec2::new(2.0, 1.0));
        }

        layout.ramps = flights
            .iter()
            .map(|heights| ShipRamp {
                area: Rect2::from_xywh(0.0, -1.0, 4.0, 2.0),
                axis: RampAxis::X,
                start_height: heights.x,
                end_height: heights.y,
                ..ShipRamp::default()
            })
            .collect();
        layout
    };
    assert!(
        flight_problems(&built(3.0, false)).is_empty(),
        "a roof high over it"
    );
    let low = flight_problems(&built(1.6, false));
    assert_eq!(low.len(), 1, "0.6 m over its head is too low for anybody");
    assert!(low[0].contains("too low to crawl"));

    assert_eq!(
        flight_problems(&built(3.0, true)),
        vec!["ramp 0 at (0.0, -1.0): stacked under another flight"]
    );

    // And a block across its run over x 1.5…2.5, from the deck up to a metre: more than a step
    // over the treads there, so a body walks into its face (#541).
    let mut blocked = built(3.0, false);
    blocked.blockers = vec![ShipBlocker {
        area: Rect2::from_xywh(1.5, -1.2, 1.0, 2.4),
        top: 1.0,
        ..ShipBlocker::default()
    }];
    let solid = flight_problems(&blocked);
    assert_eq!(solid.len(), 1, "a solid standing in its run");
    assert!(solid[0].contains("a solid stands in its run"));
}

#[test]
fn every_room_has_a_doorway_a_body_goes_out_and_in_through() {
    // The rule bites: the flat deck with a cabin walled round over x -3…0, z -3…0, its one door
    // to starboard, and a flight down along her outside it, test data: beside the door, its side
    // fills the door's mouth; a metre further out, a body walks out and back in.
    let cabin = |flight_at: f64| {
        let mut layout = deck::layout("flat_deck");
        let boxes = [
            Rect2::from_xywh(-3.1, -3.1, 3.2, WALL),
            Rect2::from_xywh(-3.1, -3.1, WALL, 3.2),
            Rect2::from_xywh(-0.1, -3.1, WALL, 3.2),
            Rect2::from_xywh(-3.1, -0.1, 1.05, WALL),
            Rect2::from_xywh(-0.95, -0.1, 1.05, WALL),
        ];
        layout.blockers = boxes
            .iter()
            .map(|&area| ShipBlocker {
                area,
                top: 2.5,
                ..ShipBlocker::default()
            })
            .collect();
        layout.rooms = vec![ShipRoom {
            name: "cabin".into(),
            area: Rect2::from_xywh(-3.0, -3.0, 3.0, 3.0),
            ..ShipRoom::default()
        }];
        layout.ramps = vec![ShipRamp {
            area: Rect2::from_xywh(-3.0, flight_at, 4.0, 1.2),
            axis: RampAxis::X,
            start_height: 1.6,
            end_height: 0.0,
            ..ShipRamp::default()
        }];
        layout
    };
    assert_eq!(
        room_way_problems(&cabin(0.1)),
        vec!["cabin at (-3.0, -3.0): no doorway a body goes out or in through"],
        "the flight's side in the door's mouth"
    );
    assert!(room_way_problems(&cabin(1.1)).is_empty(), "clear of it");
    for (path, layout) in layouts() {
        let found = room_way_problems(layout);
        assert!(found.is_empty(), "{path}: {found:?}");
    }
}

/// Two stairs out of one deck whose heads stand nearer than this are one way up (ADR 0117):
/// a fight at one corks the other.
const ONE_WAY: f64 = 3.0;

/// A deck of less floor than this may have one way up (ADR 0117): a store or a passage.
const SMALL_DECK: f64 = 20.0;

/// Ships left as the reference laid them out (ADR 0117): a deck of theirs needs two stairs up,
/// side by side or not, as the reference's lint had it.
const LAID_OUT_BY_THE_REFERENCE: [&str; 2] = ["ships/titanic.json", "ships/small_titanic.json"];

/// The middle of a stair's upper edge, in plan.
fn stair_head(ramp: &ShipRamp) -> Vec2 {
    let area = ramp.area;
    let climbs_to_end = ramp.end_height > ramp.start_height;
    match (ramp.axis, climbs_to_end) {
        (RampAxis::X, true) => Vec2::new(area.end().x, area.get_center().y),
        (RampAxis::X, false) => Vec2::new(area.position.x, area.get_center().y),
        (_, true) => Vec2::new(area.get_center().x, area.end().y),
        (_, false) => Vec2::new(area.get_center().x, area.position.y),
    }
}

/// How many ways up the heads of a deck's stairs make: heads nearer than `ONE_WAY`, one to
/// the next, are one way.
fn ways_up(heads: &[Vec2]) -> usize {
    let mut way: Vec<usize> = (0..heads.len()).collect();
    fn root(way: &mut [usize], at: usize) -> usize {
        let mut at = at;
        while way[at] != at {
            at = way[at];
        }
        at
    }
    for a in 0..heads.len() {
        for b in a + 1..heads.len() {
            if (heads[a] - heads[b]).length() < ONE_WAY {
                let (ra, rb) = (root(&mut way, a), root(&mut way, b));
                way[ra] = rb;
            }
        }
    }
    (0..heads.len())
        .filter(|&at| root(&mut way, at) == at)
        .count()
}

#[test]
fn stairs_side_by_side_are_one_way_up() {
    let at = |x: f64, z: f64| Vec2::new(x, z);
    assert_eq!(
        ways_up(&[at(0.0, -0.65), at(0.0, 0.65)]),
        1,
        "a pair that touches"
    );
    assert_eq!(
        ways_up(&[at(0.0, -2.55), at(0.0, 2.55)]),
        2,
        "port and starboard"
    );
    assert_eq!(
        ways_up(&[at(0.0, 0.0), at(2.0, 0.0), at(4.0, 0.0)]),
        1,
        "a row of heads, each near the next"
    );
    assert_eq!(ways_up(&[]), 0);
}

#[test]
fn every_lower_deck_has_two_ways_up() {
    let mut lower_decks = 0;
    let mut short = Vec::new();
    for (path, layout) in layouts() {
        let surfaces = shared_surfaces(layout);
        let graph = graph(layout, &surfaces);

        // Per deck below the main deck, its floor and the heads of the stairs out of it.
        let mut floor: BTreeMap<i32, f64> = BTreeMap::new();
        for (index, platform) in layout.platforms.iter().enumerate() {
            if platform.height < 0.0 {
                *floor.entry(graph.deck_of(index as i32)).or_default() += platform.area.get_area();
            }
        }

        let mut heads: BTreeMap<i32, Vec<Vec2>> = BTreeMap::new();
        for (ramp, each) in layout.ramps.iter().enumerate() {
            let joined = {
                let deck = surfaces.borrow();
                deck.joins(deck.ramp_surface(ramp as i32))
            };
            if joined.contains(&Surfaces::NONE) {
                continue;
            }

            let low = if each.start_height < each.end_height {
                0
            } else {
                1
            };
            let deck = graph.deck_of(joined[low]);
            if floor.contains_key(&deck) {
                heads.entry(deck).or_default().push(stair_head(each));
            }
        }

        for (deck, area) in floor {
            lower_decks += 1;
            let deck_heads = heads.get(&deck).map_or(&[][..], Vec::as_slice);
            let ways = if LAID_OUT_BY_THE_REFERENCE.contains(&path.as_str()) {
                deck_heads.len()
            } else {
                ways_up(deck_heads)
            };
            let needed = if area < SMALL_DECK && !LAID_OUT_BY_THE_REFERENCE.contains(&path.as_str())
            {
                1
            } else {
                2
            };
            if ways < needed {
                short.push(format!(
                    "{path}: the deck of zone {deck} ({area:.1} m²) needs {needed} ways up, \
                     stairs whose heads stand {ONE_WAY} m apart; it has {ways}"
                ));
            }
        }
    }

    assert!(lower_decks > 0, "the steamer has a lower deck");
    assert!(short.is_empty(), "{}", short.join("\n"));
}
