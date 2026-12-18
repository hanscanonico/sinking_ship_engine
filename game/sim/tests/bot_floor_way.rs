//! BotFloorWay on the Titanic's G deck and forecastle; WalkPieces.

use crate::common;

use sim::surfaces::ObstacleBody;
use std::sync::Arc;

use common::{deck, flooding};
use sim::ai::{walk_graph::Portal, BotFloorWay, WalkGraph, WalkPieces};
use sim::data::ShipLoaders;
use sim::sinking::CellMap;
use sim::{
    Basis, BrawlRules, PropKinds, Shared, ShipLayout, ShipPose, SimMath, Surfaces, Transform3D,
    Vec2, Vec3,
};

const G_DECK: f64 = -11.0;
const FORECASTLE: f64 = 4.3125;
const D_DECK: f64 = -1.25;
const B_DECK: f64 = 2.75;

const FOREMAST_FORE_SIDE: f64 = 95.875;

/// Not the body's radius: a way round may graze what a body would slide along.
const FEET: f64 = 0.05;

fn held(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z).held()
}

/// Off the foot of the stair down from F deck.
fn stair_foot() -> Vec3 {
    held(-110.6, G_DECK, 0.3)
}

/// Past the two-berth room's door aft.
fn past_the_door() -> Vec3 {
    held(-117.5, G_DECK, 1.2)
}

fn before_the_door() -> Vec3 {
    held(-115.0, G_DECK, 1.2)
}

/// The ladders up from her forward well.
fn port_ladder_head() -> Vec3 {
    held(92.4, FORECASTLE, -4.86)
}

fn starboard_ladder_head() -> Vec3 {
    held(95.0, FORECASTLE, 6.0)
}

fn by_no1_hatch() -> Vec3 {
    held(103.2, FORECASTLE, -1.8)
}

fn in_no1_hatch() -> Vec3 {
    held(105.5, FORECASTLE, 0.0)
}

fn on_her_head() -> Vec3 {
    held(113.0, 4.9375, 5.0)
}

/// D deck's third-class open space, off the ladder down from C deck; then past its 8 m join aft.
fn ladder_foot() -> Vec3 {
    held(97.2, D_DECK, -5.9)
}

fn behind_the_ladder() -> Vec3 {
    held(90.5, D_DECK, -6.75)
}

/// Where a walk straight at the stair's head runs across its starboard railing.
fn beside_the_stair_head() -> [Vec3; 4] {
    [
        held(-90.3, B_DECK, -0.6),
        held(-90.2, B_DECK, -0.2),
        held(-90.0, B_DECK, 0.3),
        held(-90.3, B_DECK, 0.2),
    ]
}

fn off_the_stair_foot() -> Vec3 {
    held(-86.6, 0.0, -2.1)
}

struct Ship {
    layout: Arc<ShipLayout>,
    graph: Shared<WalkGraph>,
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
}

fn ship_of(layout: ShipLayout) -> Ship {
    let layout = Arc::new(layout);
    let rules = Arc::new(deck::rules());
    let surfaces = Shared::new(deck::surfaces(&layout));
    let graph = Shared::new(WalkGraph::new(
        Arc::clone(&layout),
        surfaces.clone(),
        Arc::clone(&rules),
    ));
    Ship {
        layout,
        graph,
        surfaces,
        rules,
    }
}

fn titanic() -> Ship {
    ship_of(deck::layout("titanic"))
}

impl Ship {
    fn under(&self, at: Vec3) -> i32 {
        self.surfaces
            .borrow()
            .under(at, self.rules.step_height, Surfaces::NONE)
    }

    fn zone(&self, at: Vec3) -> i32 {
        let surface = self.under(at);
        self.graph.borrow().zone_at(at, surface)
    }

    fn way(&self) -> BotFloorWay {
        BotFloorWay::new(self.graph.clone(), Arc::clone(&self.rules), 1)
    }

    fn toward(&self, leg: &Portal, at: Vec3, surface: i32) -> Vec3 {
        self.graph.borrow().toward(leg, at, surface)
    }

    fn portal(&self, from: Vec3, into: Vec3) -> Option<Portal> {
        let out_of = self.zone(from);
        let to = self.zone(into);
        self.graph
            .borrow()
            .portals()
            .iter()
            .find(|portal| portal.from_zone == out_of && portal.to_zone == to)
            .cloned()
    }

    /// As a bot follows it, a quarter metre a look.
    fn walk(
        &self,
        way: &mut BotFloorWay,
        leg: &Portal,
        from: Vec3,
        looks: i32,
    ) -> Vec<(Vec3, i32)> {
        let mut at = from;
        let mut stood = Vec::new();
        for _ in 0..looks {
            let surface = self.under(at);
            let to = self.toward(leg, at, surface);
            let aim = way.toward(at, surface, Some(leg), to);
            at = stepped(at, aim);
            stood.push((at, self.under(at)));
            if flat(at, leg.entry) < 0.5 {
                break;
            }
        }

        stood
    }

    /// As a bot walks at a target in its own zone, a quarter metre a look.
    fn walk_at(&self, way: &mut BotFloorWay, from: Vec3, to: Vec3, looks: i32) -> Vec<Vec3> {
        let mut at = from;
        let mut stood = Vec::new();
        for _ in 0..looks {
            let aim = way.toward(at, self.under(at), None, to);
            at = stepped(at, aim);
            stood.push(at);
            if flat(at, to) < 0.5 {
                break;
            }
        }

        stood
    }
}

/// Godot's Vector3.limit_length.
fn limit_length(vector: Vec3, length: f64) -> Vec3 {
    let had = vector.length();
    let mut vector = vector;
    if had > 0.0 && length < had {
        vector = (vector * (1.0 / had)).held() * length;
    }

    vector.held()
}

/// Godot's Vector3.move_toward.
fn move_toward(from: Vec3, to: Vec3, delta: f64) -> Vec3 {
    let way = (to - from).held();
    let length = way.length();
    if length <= delta || length < SimMath::EPSILON {
        to
    } else {
        (from + (way * (delta / length))).held()
    }
}

fn stepped(at: Vec3, aim: Vec3) -> Vec3 {
    let flat = Vec2::new(aim.x - at.x, aim.z - at.z).held();
    (at + limit_length(Vec3::new(flat.x, 0.0, flat.y), 0.25)).held()
}

fn flat(at: Vec3, to: Vec3) -> f64 {
    Vec2::new(at.x - to.x, at.z - to.z).held().length()
}

/// A walk straight at the door would run onto the stair on down.
#[test]
fn a_bot_goes_round_the_stairs_in_the_passage_to_its_door() {
    let ship = titanic();
    let leg = ship
        .portal(stair_foot(), past_the_door())
        .expect("a door from the passage aft");
    let mut way = ship.way();
    let stood = ship.walk(&mut way, &leg, stair_foot(), 120);
    let last = stood[stood.len() - 1].0;
    assert!(flat(last, leg.entry) < 0.5, "at the door");
    let mut furthest_round = f64::INFINITY;
    let surfaces = ship.surfaces.borrow();
    for &(point, surface) in &stood {
        assert_ne!(surface, Surfaces::NONE, "on a floor at {point}");
        assert!(!surfaces.is_ramp(surface), "on no stair at {point}");
        furthest_round = SimMath::min(furthest_round, point.z);
    }

    assert!(
        furthest_round < -0.625,
        "round the far side of the stair from F deck"
    );
}

/// The join's point (WalkGraph.Toward) stays a body's width ahead along its line.
#[test]
fn a_bot_goes_round_the_ladder_it_came_down_to_a_wide_join_behind_it() {
    let ship = titanic();
    let leg = ship
        .portal(ladder_foot(), behind_the_ladder())
        .expect("the join aft");
    assert!(leg.half_width > 2.0, "a wide one");
    let mut way = ship.way();
    let mut at = ladder_foot();
    let mut through = false;
    for _ in 0..160 {
        let surface = ship.under(at);
        let to = ship.toward(&leg, at, surface);
        let aim = way.toward(at, surface, Some(&leg), to);
        at = stepped(at, aim);
        let under = ship.under(at);
        assert_ne!(under, Surfaces::NONE, "on a floor at {at}");
        assert!(
            !ship.surfaces.borrow().is_ramp(under),
            "on no stair at {at}"
        );
        through = Vec2::new(at.x - leg.entry.x, at.z - leg.entry.z)
            .held()
            .dot(leg.along)
            > 0.0;
        if through {
            break;
        }
    }

    assert!(through, "through the join, at {at}");
}

#[test]
fn a_bot_walks_straight_where_it_can() {
    let ship = titanic();
    let leg = ship
        .portal(before_the_door(), past_the_door())
        .expect("the same door");
    let surface = ship.under(before_the_door());
    let to = ship.toward(&leg, before_the_door(), surface);
    let mut way = ship.way();
    assert_eq!(
        way.toward(before_the_door(), surface, Some(&leg), to),
        to,
        "straight at it"
    );
    assert!(
        !way.holds(Some(&leg), before_the_door()),
        "with no way round"
    );
}

/// The target stands behind the steam windlass: round forward of it and her foremast.
#[test]
fn a_bot_goes_round_the_windlass_to_its_target_on_her_forecastle() {
    let ship = titanic();
    let rules = &ship.rules;
    let mut way = ship.way();
    let stood = ship.walk_at(&mut way, port_ladder_head(), starboard_ladder_head(), 120);
    let last = stood[stood.len() - 1];
    assert!(flat(last, starboard_ladder_head()) < 0.5, "at it");
    let mut furthest_fore = f64::NEG_INFINITY;
    let surfaces = ship.surfaces.borrow();
    for &point in &stood {
        let surface = surfaces.under(point, rules.step_height, Surfaces::NONE);
        assert_ne!(surface, Surfaces::NONE, "on a floor at {point}");
        let feet = Vec3::new(point.x, surfaces.height_at(surface, point), point.z).held();
        let held = surfaces.obstacle_contacts(
            &ObstacleBody {
                ship_point: feet,
                radius: FEET,
                body_height: rules.body_height,
                step: rules.step_height,
                except_prop: Surfaces::NONE,
                crawl_height: rules.crawl_height,
                crawl_reach: -1.0,
                there: false,
            },
            None,
        );
        assert!(held.is_empty(), "never in her gear at {point}");
        furthest_fore = SimMath::max(furthest_fore, point.x);
    }

    assert!(
        furthest_fore > FOREMAST_FORE_SIDE,
        "round her foremast's fore side"
    );
}

/// Inside No. 1 hatch's coaming; one asking for the nearest square (shortBy) still looks.
#[test]
fn no_way_is_searched_for_to_where_no_body_stands() {
    let ship = titanic();
    let mut way = ship.way();
    let keep = [ship.under(by_no1_hatch())];
    for fine in [false, true] {
        assert!(
            way.find(by_no1_hatch(), in_no1_hatch(), &keep, fine, 0.0)
                .is_empty(),
            "no way in, fine {fine}"
        );
        assert_eq!(way.settled(), 0, "no square settled, fine {fine}");
    }

    way.find(by_no1_hatch(), in_no1_hatch(), &keep, false, 1.0);
    assert!(
        way.settled() > 100,
        "a way to the nearest square looked for"
    );
}

/// #497.
#[test]
fn a_look_from_where_no_body_stands_leaves_the_leg_its_ways_round() {
    let ship = titanic();
    let leg = ship
        .portal(by_no1_hatch(), on_her_head())
        .expect("the step up onto her head");
    let mut way = ship.way();
    let inside = ship.under(in_no1_hatch());
    let to = ship.toward(&leg, in_no1_hatch(), inside);
    assert_eq!(
        way.toward(in_no1_hatch(), inside, Some(&leg), to),
        to,
        "walks at the route's point"
    );
    let by = ship.under(by_no1_hatch());
    let to = ship.toward(&leg, by_no1_hatch(), by);
    assert_ne!(
        way.toward(by_no1_hatch(), by, Some(&leg), to),
        to,
        "round the hatch"
    );
    assert!(way.holds(Some(&leg), by_no1_hatch()), "on its way round");
}

/// #550, #555.
#[test]
fn a_bot_beside_a_stairs_head_never_walks_across_its_railing() {
    let ship = titanic();
    for from in beside_the_stair_head() {
        let leg = ship
            .portal(from, off_the_stair_foot())
            .unwrap_or_else(|| panic!("the stair down from {from}"));
        let mut way = ship.way();
        let on = ship.under(from);
        let aim = way.toward(from, on, Some(&leg), leg.entry);
        let under = ship.under(aim);
        let surfaces = ship.surfaces.borrow();
        let across = surfaces.railed(from, aim, on, &ship.rules)
            || surfaces.railed(from, aim, under, &ship.rules);
        assert!(!across, "from {from}: across a railing to {aim}");
        assert!(way.holds(Some(&leg), from), "from {from}: on a way round");
    }
}

/// Further than Narrow off the stair's foot none is found; nearing it, round by the saloon.
#[test]
fn a_bot_looks_again_for_a_way_round_once_near_its_legs_end() {
    let ship = ship_of(deck::layout("steamer"));
    let aft = held(-0.93, 0.0, 3.77);
    let forward = held(3.2, 0.0, 4.1);
    let from_zone = ship.zone(aft);
    let leg = ship
        .graph
        .borrow()
        .portals()
        .iter()
        .rfind(|portal| portal.from_zone == from_zone && portal.ramp == 3)
        .cloned()
        .expect("the bridge's starboard stair");
    assert!(flat(aft, leg.entry) > BotFloorWay::NARROW);
    let mut way = ship.way();
    let mut on = ship.under(aft);
    let mut to = ship.toward(&leg, aft, on);
    assert!(
        way.toward(aft, on, Some(&leg), to).x > aft.x,
        "walks on forward from aft"
    );

    let mut at = aft;
    let mut aim = to;
    for _ in 0..40 {
        on = ship.under(at);
        to = ship.toward(&leg, at, on);
        aim = way.toward(at, on, Some(&leg), to);
        if aim.x < at.x || at.x >= forward.x {
            break;
        }

        at = move_toward(at, Vec3::new(aim.x, at.y, aim.z), 0.5);
    }

    assert!(
        aim.x < at.x,
        "back aft, round by the saloon: at {at} for {aim}"
    );
    assert!(way.holds(Some(&leg), at), "on its way round");
}

// WalkPiecesTests

const E_DECK: f64 = -5.9375;

const STEAMER_STORES: f64 = -3.1;

/// HeldPose.Flooded with no water.
fn dry(layout: &ShipLayout) -> Arc<ShipPose> {
    let origin = layout.freeboard;
    let mut pose = ShipPose::new(
        0.0,
        0.0,
        0.0,
        Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, origin, 0.0).held()),
    );
    if let Some(structure) = layout.structure.clone() {
        pose.cells = Some(Arc::new(CellMap::new(Arc::clone(&structure))));
        for cell in &structure.cells {
            pose.levels.push(cell.low.y + origin);
            pose.pockets.push(0.0);
        }
    }

    Arc::new(pose)
}

/// TestData.FixtureLayout.
fn fixture_layout(name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(&deck::root()).expect("the kinds"));
    let file = format!("ships/{name}.json");
    let mut layout = ShipLoaders::read_ship_layout(&flooding::fixture(&file), &file, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

fn room(layout: &ShipLayout, rules: &BrawlRules, at: Vec3) -> i32 {
    layout
        .rooms
        .iter()
        .position(|data| {
            data.area.has_point(Vec2::new(at.x, at.z))
                && (data.floor_height - at.y).abs() <= rules.step_height
        })
        .map_or(WalkGraph::NONE, |room| room as i32)
}

/// From her main deck, her held dry and level.
fn reached(ship: &Ship, zone: i32) -> bool {
    let level = dry(&ship.layout);
    for platform in &ship.layout.platforms {
        if SimMath::is_zero_approx(platform.height) {
            let middle = platform.area.get_center();
            let start = Vec3::new(middle.x, 0.0, middle.y);
            let surface = ship.under(start);
            return !ship
                .graph
                .borrow_mut()
                .route(start, surface, zone, &level, false)
                .is_empty();
        }
    }

    false
}

#[test]
fn a_passage_three_flights_cut_is_two_zones_a_route_reaches() {
    let ship = titanic();
    let off_the_stair_up = held(103.0, E_DECK, -2.55);
    let off_the_stair_down = held(101.9375, E_DECK, 3.0);
    let up = ship.zone(off_the_stair_up);
    let down = ship.zone(off_the_stair_down);
    assert_ne!(up, down, "a zone either side of the flights");
    let room = room(&ship.layout, &ship.rules, off_the_stair_up);
    assert_eq!(ship.layout.rooms[room as usize].name, "passage, E deck aft");
    assert_eq!(ship.graph.borrow().room_of(up), room, "both of the passage");
    assert_eq!(ship.graph.borrow().room_of(down), room);
    assert!(reached(&ship, up), "a route to the one");
    assert!(reached(&ship, down), "and to the other");
}

/// Read on its own, the room splits; in the graph, the piece no route reaches is its room's.
fn assert_held_whole(layout: ShipLayout, one: Vec3, other: Vec3) {
    let ship = ship_of(layout);
    let room = room(&ship.layout, &ship.rules, one);
    assert_eq!(room_of_point(&ship, other), room, "one room");
    let pieces = WalkPieces::new(
        Arc::clone(&ship.layout),
        Shared::new(deck::surfaces(&ship.layout)),
        Arc::clone(&ship.rules),
    );
    assert_ne!(
        pieces.zone(room, Vec2::new(one.x, one.z)),
        pieces.zone(room, Vec2::new(other.x, other.z)),
        "read in pieces"
    );
    assert_eq!(
        ship.zone(one),
        ship.zone(other),
        "{} held whole",
        ship.layout.rooms[room as usize].name
    );
    assert!(reached(&ship, ship.zone(one)), "a route to it");
}

fn room_of_point(ship: &Ship, at: Vec3) -> i32 {
    room(&ship.layout, &ship.rules, at)
}

/// Every piece is one a route from her main deck reaches (#531).
#[test]
fn no_piece_of_the_titanic_or_her_sisters_is_put_back() {
    let ships = [
        ("titanic", deck::layout("titanic")),
        ("titanic_britannic", fixture_layout("titanic_britannic")),
        (
            "titanic_olympic_1913",
            fixture_layout("titanic_olympic_1913"),
        ),
    ];
    for (name, layout) in ships {
        let ship = ship_of(layout);
        let mut pieces = 0;
        let zones = ship.graph.borrow().zone_count();
        for zone in 0..zones {
            let room = ship.graph.borrow().room_of(zone);
            if room == WalkGraph::NONE || zone == room {
                continue;
            }

            pieces += 1;
            let data = &ship.layout.rooms[room as usize];
            assert!(
                reached(&ship, zone),
                "{name}: a piece of {} at {}",
                data.name,
                data.area
            );
        }

        assert!(pieces > 0, "{name} read in pieces");
    }
}

/// The reference's steamer: ours has a single hatch in her aft stores (ADR 0117).
#[test]
fn a_room_cut_between_railed_wells_is_held_whole() {
    crate::common::on_reference(|| {
        assert_held_whole(
            deck::layout("steamer"),
            held(-17.5, STEAMER_STORES, 0.0),
            held(-15.2, STEAMER_STORES, -2.0),
        );
    });
}

/// The trawler's galley: beside its stairwell, a strip a body wide between a railing and a wall.
#[test]
fn a_bot_in_a_lane_no_square_fits_makes_for_the_nearest_open_floor() {
    let ship = ship_of(deck::layout("trawler"));
    let mut at = Vec3::new(-4.96, 0.0, 3.10);
    let stair_up = Vec3::new(-4.2, 0.0, 0.0);
    let leg = ship.portal(at, Vec3::new(-6.0, 2.3, 0.0));
    let mut way = ship.way();
    assert!(
        way.find(at, stair_up, &[], true, 0.0).is_empty(),
        "no square fits the lane"
    );

    let first = way.toward(at, ship.under(at), leg.as_ref(), stair_up);
    assert_ne!(first, stair_up, "not straight at it, through the railing");
    assert!((first.z - at.z).abs() <= 0.15, "along the lane: {first:?}");
    // Followed a quarter metre a look, it is out of the lane and at the stair's foot.
    let mut out_at = None;
    for look in 0..60 {
        let aim = way.toward(at, ship.under(at), leg.as_ref(), stair_up);
        let flat = Vec2::new(aim.x - at.x, aim.z - at.z);
        if flat.length() > 1e-6 {
            let step = flat.normalized() * SimMath::min(flat.length(), 0.25);
            at = Vec3::new(at.x + step.x, at.y, at.z + step.y);
        }
        if out_at.is_none() && at.x > -4.3 {
            out_at = Some(look);
        }
        if Vec2::new(stair_up.x - at.x, stair_up.z - at.z).length() < 0.3 {
            break;
        }
    }
    assert!(
        out_at.is_some_and(|look| look < 10),
        "out of the lane at look {out_at:?}"
    );
    let off = Vec2::new(stair_up.x - at.x, stair_up.z - at.z).length();
    assert!(off < 0.3, "{off} m from the stair's foot, at {at:?}");
}
