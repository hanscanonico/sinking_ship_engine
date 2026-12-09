//! BotFloorWayTests and WalkPiecesTests (both of the C# `BotFloorWayTests.cs`).
//!
//! BotFloorWayTests, from the Godot tests/unit/ai/test_bot_floor_way.gd: a bot's way over the
//! floor to its next portal (BotFloorWay, #491), on the Titanic's G deck aft of O: the passage
//! there holds the foot of the stair down from F deck and, beside it, the head of the stair on
//! down to her after hold, and its door aft lies behind both. And on her forecastle, round her
//! deck gear (#497): to its target there, and to the step up onto her head.
//!
//! WalkPiecesTests, from the Godot tests/unit/ai/test_walk_pieces.gd: a room's floor in the
//! pieces a body walks between (WalkPieces, #501). The fourth test there compares the native
//! extension's reading with the GDScript's, and there is no extension here.

mod common;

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

/// The fore side of her foremast, standing on her centreline forward of the windlass.
const FOREMAST_FORE_SIDE: f64 = 95.875;

/// How far round its feet a walk's step is looked at for what stands on her deck: a way round is
/// walked straight as far as a body Lean of its radius round gets, and between the points a
/// straight walk is looked at, a step may graze what that body would slide along.
const FEET: f64 = 0.05;

fn held(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z).held()
}

/// In the passage, just off the foot of the stair down from F deck.
fn stair_foot() -> Vec3 {
    held(-110.6, G_DECK, 0.3)
}

/// In the passage to the two-berth room, past its door aft.
fn past_the_door() -> Vec3 {
    held(-117.5, G_DECK, 1.2)
}

/// In the passage, aft of both stairs, a body's width in front of that door.
fn before_the_door() -> Vec3 {
    held(-115.0, G_DECK, 1.2)
}

/// On her forecastle, a body's width in from the head of the ladder up from her forward well to
/// port, and by the head of the starboard ladder.
fn port_ladder_head() -> Vec3 {
    held(92.4, FORECASTLE, -4.86)
}

fn starboard_ladder_head() -> Vec3 {
    held(95.0, FORECASTLE, 6.0)
}

/// On her forecastle abaft No. 1 hatch's port corner, beside the steam winch; inside the hatch's
/// coaming; and on her head, up the step forward.
fn by_no1_hatch() -> Vec3 {
    held(103.2, FORECASTLE, -1.8)
}

fn in_no1_hatch() -> Vec3 {
    held(105.5, FORECASTLE, 0.0)
}

fn on_her_head() -> Vec3 {
    held(113.0, 4.9375, 5.0)
}

/// D deck's third-class open space forward of B: just off the foot of the ladder down from the
/// third-class ladderway on C deck; and past the open space's 8 m join aft, behind the ladder.
fn ladder_foot() -> Vec3 {
    held(97.2, D_DECK, -5.9)
}

fn behind_the_ladder() -> Vec3 {
    held(90.5, D_DECK, -6.75)
}

/// B deck's second-class entrance aft, beside the head of the stair down to C deck, where a walk
/// straight at the head runs across the railing along the stair's starboard side.
fn beside_the_stair_head() -> [Vec3; 4] {
    [
        held(-90.3, B_DECK, -0.6),
        held(-90.2, B_DECK, -0.2),
        held(-90.0, B_DECK, 0.3),
        held(-90.3, B_DECK, 0.2),
    ]
}

/// Off the stair's foot, on C deck.
fn off_the_stair_foot() -> Vec3 {
    held(-86.6, 0.0, -2.1)
}

/// A ship, her walk graph, and the rules they were made by.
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

    /// The portal from the zone at a point into the zone at another, or none.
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

    /// Walks a leg from a point by a way the way a bot follows it, at most so many looks, a
    /// quarter metre toward each aim: every point it walks through, each with the surface under it.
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

    /// Walks a way at a point in the zone another stands in, the way a bot walks at its target
    /// there, at most so many looks, a quarter metre toward each aim: every point it walks through.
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

/// A quarter metre from a point toward an aim, over the floor.
fn stepped(at: Vec3, aim: Vec3) -> Vec3 {
    let flat = Vec2::new(aim.x - at.x, aim.z - at.z).held();
    (at + limit_length(Vec3::new(flat.x, 0.0, flat.y), 0.25)).held()
}

fn flat(at: Vec3, to: Vec3) -> f64 {
    Vec2::new(at.x - to.x, at.z - to.z).held().length()
}

/// From the foot of the stair it came down, the door aft's point is behind that stair, and a walk
/// straight at it runs onto the stair on down; its way round leads along the passage's far side of
/// the stair it came down and up to the door, every step on her G deck's floor.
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

/// Off the foot of the ladder it came down, a bot's route goes on through a join 8 m wide behind
/// that ladder, whose point (WalkGraph.Toward) stays a body's width ahead along the bot's own
/// line: it goes round the ladder by the floor, every step on her D deck's floor, to the join
/// (#501 rows 20 and 21).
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

/// Where a walk straight at the route's point holds, it is the point the bot walks to.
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

/// On her forecastle, from the head of the ladder up out of her forward well to port, a seat by
/// the starboard ladder's head stands behind the steam windlass: the way round to it goes forward
/// of the windlass and round her foremast's fore side, never a step into what stands on her deck
/// (#497).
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
            feet,
            FEET,
            rules.body_height,
            rules.step_height,
            Surfaces::NONE,
            rules.crawl_height,
            -1.0,
            false,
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

/// A way round to inside No. 1 hatch's coaming, where no body stands: no square round it stands,
/// so no search could end there, and none is made. One that gives the way to the square it came
/// nearest (shortBy) still looks.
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

/// A look from where no body could stand — inside No. 1 hatch's coaming — finds no way round and
/// walks at the route's point; the next, from where it stands, still finds the way round the
/// hatch to the step up onto her head (#497).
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

/// Beside the head of B deck's stair aft, a walk straight at the head runs across the railing
/// along the stair's side: the bot walks at a point of a way round by the floor instead, and not
/// across a railing (#550, #555).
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

/// On the steamer's main deck aft, starboard, a bot's route goes on up the bridge's starboard
/// stair, whose foot lies forward; its way round is back through the saloon. From aft, further
/// than Narrow off the stair's foot, no way round is found all the way, and the bot walks on
/// forward; nearing the foot it looks again, and walks back aft round by the saloon (#567).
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

    // Walked on at its aim, half a metre a look, it turns back aft before the stair's foot.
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

/// The steamer's aft stores: between her wells, and by the foot of a stair down into them.
const STEAMER_STORES: f64 = -3.1;

/// HeldPose.Flooded with no water: her level and dry, her main deck at her freeboard.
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

/// TestData.FixtureLayout: a test-only ship's layout, loaded anew.
fn fixture_layout(name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(&deck::root()).expect("the kinds"));
    let file = format!("ships/{name}.json");
    let mut layout = ShipLoaders::read_ship_layout(&flooding::fixture(&file), &file, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// The room of a layout whose floor a point stands on.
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

/// Whether a route from a graph's main deck reaches a zone, her held dry and level.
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

/// Every piece of a room on the Titanic and on her sisters is one a route from her main deck
/// reaches: her layout leaves no pocket to put back into its room (#531).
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

#[test]
fn a_room_cut_between_railed_wells_is_held_whole() {
    assert_held_whole(
        deck::layout("steamer"),
        held(-17.5, STEAMER_STORES, 0.0),
        held(-15.2, STEAMER_STORES, -2.0),
    );
}
