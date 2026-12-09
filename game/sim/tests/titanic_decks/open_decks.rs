//! TitanicOpenDecksTests (from the Godot tests/unit/ai/test_titanic_open_decks.gd): below her main
//! deck every floor a body walks is a room's (#549), on her and her sisters; and on any deck no
//! doorway opens onto nothing (#565) nor over an unrailed drop (#570).

use sim::surfaces::ObstacleBody;
use sim::surfaces::RailBody;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use indexmap::IndexMap;

use crate::common::{deck, sinking};
use crate::text;
use sim::ai::{BotFloorWay, WalkGraph};
use sim::ship_ramp::RampAxis;
use sim::sim_math::SimMath;
use sim::{
    BrawlRules, Rect2, Shared, ShipLayout, ShipPlatform, ShipRailing, ShipRamp, ShipRoom, Surfaces,
    Vec2, Vec3,
};

const SHIPS: [&str; 3] = ["titanic", "titanic_britannic", "titanic_olympic_1913"];

/// How far past a stair's end or a doorway's gap the floor stepped onto is read.
const PAST: f64 = 0.02;

/// The points read across each, as shares of its width.
const ACROSS: [f64; 5] = [0.1, 0.3, 0.5, 0.7, 0.9];

/// The flat deck's lower deck (test data): under the gap in her railing to starboard.
const LOWER: f64 = -2.5;

fn rules() -> Arc<BrawlRules> {
    static RULES: OnceLock<Arc<BrawlRules>> = OnceLock::new();
    Arc::clone(RULES.get_or_init(|| Arc::new(sinking::rules())))
}

/// A layout's walk graph over Surfaces of its own.
fn graph_of(layout: &Arc<ShipLayout>) -> WalkGraph {
    WalkGraph::new(
        Arc::clone(layout),
        Shared::new(deck::surfaces(layout)),
        rules(),
    )
}

type Built = Vec<(Arc<ShipLayout>, WalkGraph)>;

/// Each ship's layout and walk graph, built once for every test, which take them in turn: the
/// graphs' Surfaces are borrowed to find a room's doors.
fn ships() -> MutexGuard<'static, Built> {
    static SHIPS_BUILT: OnceLock<Mutex<Built>> = OnceLock::new();
    SHIPS_BUILT
        .get_or_init(|| {
            Mutex::new(
                SHIPS
                    .iter()
                    .map(|&name| {
                        let layout = Arc::new(if name == "titanic" {
                            deck::layout(name)
                        } else {
                            sinking::fixture_layout(name)
                        });
                        let graph = graph_of(&layout);
                        (layout, graph)
                    })
                    .collect(),
            )
        })
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn below_her_main_deck_every_way_is_room_to_room() {
    for (name, (layout, graph)) in SHIPS.iter().zip(ships().iter()) {
        let ways = ways_onto_open_decks(layout, graph);
        assert!(ways.is_empty(), "{name}: {ways:#?}");
    }
}

#[test]
fn below_her_main_deck_no_stair_or_doorway_opens_onto_floor_no_room_holds() {
    for (name, (layout, graph)) in SHIPS.iter().zip(ships().iter()) {
        let opened = opened_onto_open_decks(layout, graph);
        assert!(opened.is_empty(), "{name}: {opened:#?}");
    }
}

#[test]
fn on_any_deck_no_doorway_opens_onto_nothing() {
    for (name, (layout, graph)) in SHIPS.iter().zip(ships().iter()) {
        let found = opened_onto_nothing(layout, &graph.surfaces());
        assert!(found.is_empty(), "{name}: {found:#?}");
    }
}

#[test]
fn on_any_deck_no_doorway_opens_over_an_unrailed_drop() {
    for (name, (layout, graph)) in SHIPS.iter().zip(ships().iter()) {
        let found = opened_over_drops(layout, &graph.surfaces());
        assert!(found.is_empty(), "{name}: {found:#?}");
    }
}

fn room(name: &str, area: Rect2, floor_height: f64) -> ShipRoom {
    ShipRoom {
        name: name.to_string(),
        area,
        floor_height,
        ..ShipRoom::default()
    }
}

fn surfaces_of(layout: ShipLayout) -> (Arc<ShipLayout>, Shared<Surfaces>) {
    let layout = Arc::new(layout);
    let surfaces = Shared::new(deck::surfaces(&layout));
    (layout, surfaces)
}

/// A room on the flat deck to its starboard edge, the railing there taken away, and a deck 2.5 m
/// under it there (test data): its doorway along that edge opens over a drop. Railed across, it
/// does not; nor with a flight down from under it instead, which a body walks.
#[test]
fn a_doorway_over_an_unrailed_drop_is_found() {
    let built = |railed: bool, flight: bool| {
        let mut layout = deck::layout("flat_deck");
        let deck = layout.platforms[0].clone();
        let edge = deck.area.end().y;
        layout.rooms = vec![room(
            "cabin",
            Rect2::from_xywh(0.0, edge - 3.0, 3.0, 3.0),
            deck.height,
        )];
        layout.railings = if railed {
            vec![ShipRailing {
                from: Vec2::new(0.0, edge),
                to: Vec2::new(3.0, edge),
                ..ShipRailing::default()
            }]
        } else {
            Vec::new()
        };
        let lower = ShipPlatform {
            area: Rect2::from_xywh(0.0, edge + if flight { 2.0 } else { 0.0 }, 3.0, 2.0),
            height: LOWER,
            ..ShipPlatform::default()
        };
        layout.platforms = vec![deck, lower];
        if flight {
            layout.ramps = vec![ShipRamp {
                area: Rect2::from_xywh(0.0, edge, 3.0, 2.0),
                axis: RampAxis::Z,
                start_height: -1.0,
                end_height: LOWER,
                ..ShipRamp::default()
            }];
        }

        surfaces_of(layout)
    };

    let (open, surfaces) = built(false, false);
    let found = opened_over_drops(&open, &surfaces);
    assert_eq!(found.len(), 1, "the doorway along her edge: {found:?}");
    assert!(found[0].contains("cabin's doorway"), "{found:?}");
    for (railed, flight) in [(true, false), (false, true)] {
        let (layout, surfaces) = built(railed, flight);
        let found = opened_over_drops(&layout, &surfaces);
        assert!(found.is_empty(), "{railed}, {flight}: {found:?}");
    }
}

/// A room on the flat deck to its starboard edge, the railing there taken away (test data): its
/// doorway along that edge opens onto nothing. With a deck under it there, onto that.
#[test]
fn a_doorway_onto_nothing_is_found() {
    let built = |under: bool| {
        let mut layout = deck::layout("flat_deck");
        layout.railings = Vec::new();
        let deck = layout.platforms[0].clone();
        let edge = deck.area.end().y;
        layout.rooms = vec![room(
            "cabin",
            Rect2::from_xywh(0.0, edge - 3.0, 3.0, 3.0),
            deck.height,
        )];
        if under {
            let lower = ShipPlatform {
                area: Rect2::from_xywh(0.0, edge, 3.0, 2.0),
                height: LOWER,
                ..ShipPlatform::default()
            };
            layout.platforms = vec![deck, lower];
        }

        surfaces_of(layout)
    };

    let (open, surfaces) = built(false);
    let found = opened_onto_nothing(&open, &surfaces);
    assert_eq!(found.len(), 1, "the doorway along her edge: {found:?}");
    assert!(found[0].contains("cabin's doorway"), "{found:?}");
    let (over, surfaces) = built(true);
    let found = opened_onto_nothing(&over, &surfaces);
    assert!(found.is_empty(), "a deck under: {found:?}");
}

/// The flat deck and a deck 2.5 m under it to starboard from z 7, a flight down to it through the
/// gap in her railing, its foot at z 7, and a room on the lower deck from room_from on: from the
/// foot the deck is the room's; a quarter or a metre short, the rules find the strip before it.
#[test]
fn the_rules_bite() {
    let built = |room_from: f64| {
        let mut layout = deck::layout("flat_deck");
        let lower = ShipPlatform {
            area: Rect2::from_xywh(2.0, 7.0, 2.0, 3.0),
            height: LOWER,
            ..ShipPlatform::default()
        };
        layout.platforms = vec![layout.platforms[0].clone(), lower];
        layout.ramps = vec![ShipRamp {
            area: Rect2::from_xywh(2.0, 4.0, 2.0, 3.0),
            axis: RampAxis::Z,
            start_height: 0.0,
            end_height: LOWER,
            ..ShipRamp::default()
        }];
        layout.rooms = vec![room(
            "store",
            Rect2::from_xywh(2.0, room_from, 2.0, 10.0 - room_from),
            LOWER,
        )];
        Arc::new(layout)
    };

    let mut found = Vec::new();
    for room_from in [7.0, 7.25, 8.0] {
        let layout = built(room_from);
        let graph = graph_of(&layout);
        found.push((
            ways_onto_open_decks(&layout, &graph),
            opened_onto_open_decks(&layout, &graph),
        ));
    }

    assert!(found[0].0.is_empty(), "the room from the foot");
    assert!(found[0].1.is_empty(), "the room from the foot");
    assert!(found[1].0.is_empty(), "the graph's ways a quarter short");
    for (at, room_from) in [(1, 7.25), (2, 8.0)] {
        let opened = &found[at].1;
        assert_eq!(
            opened.len(),
            2,
            "{room_from}: the foot and the doorway: {opened:?}"
        );
        assert!(opened[0].contains("ramp 0's foot"), "{opened:?}");
        assert!(opened[1].contains("store's doorway"), "{opened:?}");
    }

    let ways = &found[2].0;
    assert_eq!(
        ways.len(),
        2,
        "the flight and the doorway a metre short: {ways:?}"
    );
    assert!(ways[0].contains("ramp 0 onto the open deck"), "{ways:?}");
    assert!(ways[1].contains("a doorway onto the open deck"), "{ways:?}");
}

/// Every way of a graph's onto an open deck under a layout's main deck: each portal into a zone
/// no room is, whose platforms stand below her main deck.
fn ways_onto_open_decks(layout: &ShipLayout, graph: &WalkGraph) -> Vec<String> {
    let mut height_of: IndexMap<i32, f64> = IndexMap::new();
    for (platform, data) in layout.platforms.iter().enumerate() {
        height_of.insert(graph.deck_of(platform as i32), data.height);
    }

    let mut found = Vec::new();
    for portal in graph.portals() {
        let zone = portal.to_zone;
        let height = height_of.get(&zone).copied().unwrap_or(0.0);
        if graph.room_of(zone) != WalkGraph::NONE || height >= 0.0 {
            continue;
        }

        let way = if portal.ramp == WalkGraph::NONE {
            "a doorway".to_string()
        } else {
            format!("ramp {}", portal.ramp)
        };
        found.push(format!(
            "{way} onto the open deck at {height:.4}, at {}, {:.3} m wide",
            text::vec3(portal.exit),
            portal.half_width * 2.0
        ));
    }

    found
}

/// Every stair's end and every room's doorway below a layout's main deck that opens onto floor
/// no room holds: where, a hair past it across its width, a body stands clear of every blocker on
/// a floor the graph puts in no room.
fn opened_onto_open_decks(layout: &ShipLayout, graph: &WalkGraph) -> Vec<String> {
    let surfaces = graph.surfaces();
    let mut found = Vec::new();
    for (ramp, data) in layout.ramps.iter().enumerate() {
        for end in 0..2 {
            let height = if end == 0 {
                data.start_height
            } else {
                data.end_height
            };
            if height >= 0.0 {
                continue;
            }

            let edge = data.end_edge(end);
            let other = data.end_edge(1 - end);
            let way = ((edge[0] + edge[1]).held() - (other[0] + other[1]).held())
                .held()
                .normalized()
                .held();
            let at = open_deck_past(&surfaces, graph, edge[0], edge[1], way, height);
            if at != Vec3::INF {
                let low = height
                    < if end == 0 {
                        data.end_height
                    } else {
                        data.start_height
                    };
                found.push(format!(
                    "ramp {ramp}'s {} opens onto floor no room holds at {}",
                    if low { "foot" } else { "head" },
                    text::vec3(at)
                ));
            }
        }
    }

    let rules = rules();
    for room in &layout.rooms {
        if room.floor_height >= 0.0 {
            continue;
        }

        let doors = room.doors(
            &mut surfaces.borrow_mut(),
            rules.crawl_height,
            rules.step_height,
        );
        for door in doors {
            let at = open_deck_past(
                &surfaces,
                graph,
                door.from,
                door.to,
                door.outward,
                room.floor_height,
            );
            if at != Vec3::INF {
                found.push(format!(
                    "the {}'s doorway at {} opens onto floor no room holds at {}",
                    room.name,
                    text::vec2(door.middle()),
                    text::vec3(at)
                ));
            }
        }
    }

    found
}

/// A hair past a gap's point at a share of its width, the way out, as Godot's 32-bit vector has it.
fn past_gap(from: Vec2, to: Vec2, share: f64, way: Vec2, far: f64) -> Vec2 {
    (from.held().lerp(to.held(), share).held() + (way.held() * far).held()).held()
}

/// Every room's doorway on a layout, on any deck, that opens onto nothing: a hair past its gap,
/// across its width, no floor within a step of the room's, and no deck or stair under it.
fn opened_onto_nothing(layout: &ShipLayout, surfaces: &Shared<Surfaces>) -> Vec<String> {
    let rules = rules();
    let mut found = Vec::new();
    for room in &layout.rooms {
        let doors = room.doors(
            &mut surfaces.borrow_mut(),
            rules.crawl_height,
            rules.step_height,
        );
        for door in doors {
            for share in ACROSS {
                let point = past_gap(door.from, door.to, share, door.outward, PAST);
                let probe = Vec3::new(point.x, room.floor_height, point.y).held();
                if surfaces
                    .borrow()
                    .under(probe, rules.step_height, Surfaces::NONE)
                    != Surfaces::NONE
                {
                    continue;
                }

                if stands_under(layout, point, room.floor_height) {
                    continue;
                }

                found.push(format!(
                    "the {}'s doorway at {}, {:.2} m wide, opens onto nothing at {}",
                    room.name,
                    text::vec2(door.middle()),
                    door.from.distance_to(door.to),
                    text::vec3(probe)
                ));
                break;
            }
        }
    }

    found
}

/// Every room's doorway on a layout, on any deck, that opens over a drop of more than a step onto
/// a deck with nothing across it: no floor a hair past its gap within a step of the room's, a
/// deck under it there (deck_under), and a body snug in the gap touching no railing or blocker.
fn opened_over_drops(layout: &ShipLayout, surfaces: &Shared<Surfaces>) -> Vec<String> {
    let rules = rules();
    let snug = rules.body_radius * BotFloorWay::SNUG;
    let step = rules.step_height;
    let mut found = Vec::new();
    for room in &layout.rooms {
        let doors = room.doors(&mut surfaces.borrow_mut(), rules.crawl_height, step);
        let surfaces = surfaces.borrow();
        for door in doors {
            for share in ACROSS {
                let gap = door.from.held().lerp(door.to.held(), share).held();
                let point = (gap + (door.outward.held() * PAST).held()).held();
                let probe = Vec3::new(point.x, room.floor_height, point.y).held();
                if surfaces.under(probe, step, Surfaces::NONE) != Surfaces::NONE {
                    continue;
                }

                let deck = deck_under(layout, point, room.floor_height);
                if deck.is_nan() || room.floor_height - deck <= step {
                    continue;
                }

                let inside = (gap - (door.outward.held() * PAST).held()).held();
                let feet = Vec3::new(inside.x, room.floor_height, inside.y).held();
                let on = surfaces.under(feet, step, Surfaces::NONE);
                let blocked = surfaces.obstacle_contacts(
                    &ObstacleBody {
                        ship_point: feet,
                        radius: snug,
                        body_height: rules.body_height,
                        step,
                        except_prop: Surfaces::NONE,
                        crawl_height: rules.crawl_height,
                        crawl_reach: -1.0,
                        there: false,
                    },
                    None,
                );
                let railed = surfaces.rail_contacts(
                    &RailBody {
                        ship_point: feet,
                        radius: snug,
                        surface: on,
                        step,
                        railing_height: rules.railing_height,
                    },
                    None,
                    None,
                );
                if !(blocked.is_empty() && railed.is_empty()) {
                    continue;
                }

                found.push(format!(
                    "the {}'s doorway at {}, {:.2} m wide, opens over a {:.2} m drop at {}",
                    room.name,
                    text::vec2(door.middle()),
                    door.from.distance_to(door.to),
                    room.floor_height - deck,
                    text::vec3(probe)
                ));
                break;
            }
        }
    }

    found
}

/// The height of the highest of a layout's decks under a point at or below a height: NaN where
/// nothing stands under it there, or where a stair of hers stands over every deck there.
fn deck_under(layout: &ShipLayout, point: Vec2, height: f64) -> f64 {
    let mut deck = f64::NEG_INFINITY;
    for platform in &layout.platforms {
        if platform.height <= height && platform.area.has_point(point) {
            deck = SimMath::max(deck, platform.height);
        }
    }

    for ramp in &layout.ramps {
        if ramp.contains(point.x, point.y) {
            let at = ramp.height_at(point.x, point.y);
            if at <= height && at >= deck {
                return f64::NAN;
            }
        }
    }

    if deck > f64::NEG_INFINITY {
        deck
    } else {
        f64::NAN
    }
}

/// Whether a deck or a stair of a layout stands under a point at or below a height.
fn stands_under(layout: &ShipLayout, point: Vec2, height: f64) -> bool {
    layout
        .platforms
        .iter()
        .any(|platform| platform.height <= height && platform.area.has_point(point))
        || layout
            .ramps
            .iter()
            .any(|ramp| ramp.base() <= height && ramp.contains(point.x, point.y))
}

/// The first point a hair past the line from..to at a height, the way out, where a body stands —
/// snug, clear of every blocker and railing (BotFloorWay::SNUG) — on a floor of the graph's in no
/// room; Vec3::INF where there is none.
fn open_deck_past(
    surfaces: &Shared<Surfaces>,
    graph: &WalkGraph,
    from: Vec2,
    to: Vec2,
    way: Vec2,
    height: f64,
) -> Vec3 {
    let rules = rules();
    let snug = rules.body_radius * BotFloorWay::SNUG;
    for share in ACROSS {
        let point = past_gap(from, to, share, way, PAST);
        let probe = Vec3::new(point.x, height, point.y).held();
        let (surface, feet) = {
            let surfaces = surfaces.borrow();
            let surface = surfaces.under(probe, rules.step_height, Surfaces::NONE);
            if surface == Surfaces::NONE || surfaces.is_ramp(surface) {
                continue;
            }

            let feet = Vec3::new(point.x, surfaces.height_at(surface, probe), point.y).held();
            (surface, feet)
        };
        if graph.room_of(graph.zone_at(feet, surface)) != WalkGraph::NONE {
            continue;
        }

        let surfaces = surfaces.borrow();
        let blocked = surfaces.obstacle_contacts(
            &ObstacleBody {
                ship_point: feet,
                radius: snug,
                body_height: rules.body_height,
                step: rules.step_height,
                except_prop: Surfaces::NONE,
                crawl_height: rules.crawl_height,
                crawl_reach: -1.0,
                there: false,
            },
            None,
        );
        let railed = surfaces.rail_contacts(
            &RailBody {
                ship_point: feet,
                radius: snug,
                surface,
                step: rules.step_height,
                railing_height: rules.railing_height,
            },
            None,
            None,
        );
        if blocked.is_empty() && railed.is_empty() {
            return feet;
        }
    }

    Vec3::INF
}
