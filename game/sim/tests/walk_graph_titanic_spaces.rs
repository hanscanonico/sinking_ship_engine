//! WalkGraphTitanicSpacesTests, from the Godot tests/unit/ai/test_walk_graph_titanic_spaces.gd: the
//! Titanic's old voids and empty spaces made places (#148): from every space fitted into them the
//! bots' walk graph finds a way up to her forward well deck; a body crawls up out of No. 3 hold's
//! double bottom and the turbine room's through a manhole, walks up the firemen's passage's stair
//! into No. 2 hold and along the working passage on E deck aft through a bulkhead's door; once a
//! space's floor is under, no route goes down into it.
//!
//! And DoorwayWaysTests, from test_doorway_ways.gd: every way the walk graph keeps through a
//! doorway beside a stair, on the Titanic and her two sisters, is one a body walks in the sim
//! (#561, #575).

mod common;

use std::sync::Arc;

use common::bots::{self, dry, flooded, graph_of, platform_named, room};
use common::{deck, sims, sinking};
use indexmap::IndexMap;
use sim::ai::walk_graph::Portal;
use sim::ai::WalkGraph;
use sim::player_state::PlayerBody;
use sim::sim_math::SimMath;
use sim::{MatchSim, Shared, ShipLayout, Surfaces, Vec2, Vec3};

const TANK_TOP: f64 = -18.1875;
const PASSAGE_TOP: f64 = -15.75;
const ORLOP: f64 = -13.4375;
const F_DECK: f64 = -8.5625;
const E_DECK: f64 = -5.9375;
const D_DECK: f64 = -3.1875;
const KEEL: f64 = -19.8125;
const ENGINE_TANK_TOP: f64 = -17.9375;

type Spaces = Vec<(&'static str, Vec3)>;

fn s(name: &'static str, x: f64, y: f64, z: f64) -> (&'static str, Vec3) {
    (name, Vec3::new(x, y, z).held())
}

/// Each space by name, and a point on its floor clear of its stairs, holes and machinery.
fn spaces() -> Spaces {
    vec![
        s("boiler room 6", 66.5, TANK_TOP, 7.0),
        s("firemen's passage, by its door", 69.5, TANK_TOP, 0.0),
        s("mail room", 75.0, -12.9375, 3.0),
        s("bulk store", -83.5, ORLOP, -7.5),
        s("electric engine room", -80.0, TANK_TOP, 1.0),
        s("turbine engine room", -50.0, TANK_TOP, 1.0),
        s("reciprocating engine room", -30.0, ENGINE_TANK_TOP, 0.0),
        s("shaft tunnel, O to N", -97.5, TANK_TOP, 0.0),
    ]
}

/// Her estimated spaces, as the Small Titanic keeps them.
fn estimated_spaces() -> Spaces {
    vec![
        s("boiler room 6", 55.5, TANK_TOP, 4.0),
        s("coal bunker 6", 69.3, TANK_TOP, 0.0),
        s("firemen's passage", 80.0, TANK_TOP, 3.34),
        s("No. 3 hold, port", 78.9, TANK_TOP, -4.5),
        s("No. 3 hold, starboard", 78.0, TANK_TOP, 5.0),
        s("No. 2 hold, port", 95.0, TANK_TOP, -2.5),
        s("No. 3 hold", 79.0, PASSAGE_TOP, 0.0),
        s("No. 2 hold", 94.0, PASSAGE_TOP, -2.5),
        s("No. 1 hold", 102.5, TANK_TOP, 1.5),
        s("No. 1 hold, forward", 113.0, TANK_TOP, 0.0),
        s("No. 1 hold, orlop", 109.5, ORLOP, 0.0),
        s("No. 1 hold, orlop, forward", 113.0, ORLOP, 0.0),
        s("firemen's quarters", 105.0, D_DECK, -5.0),
        s("forepeak tank", 117.5, TANK_TOP, 0.0),
        s("forepeak stores", 119.0, ORLOP, 0.0),
        s("boiler room 6 double bottom", 60.0, KEEL, 0.0),
        s("No. 3 hold double bottom", 78.9, KEEL, 0.0),
        s("No. 2 hold double bottom", 90.0, KEEL, 0.0),
        s("No. 1 hold double bottom", 105.9, KEEL, -0.5),
        s("No. 1 hold double bottom, forward", 113.0, KEEL, 0.0),
        s("boiler room 1", -21.4, TANK_TOP, 0.0),
        s("coal bunker 1", -17.5, TANK_TOP, 5.0),
        s("engine room", -47.0, ENGINE_TANK_TOP, 0.0),
        s("turbine engine room", -50.0, TANK_TOP, 0.0),
        s("electric engine room", -84.3, TANK_TOP, 2.5),
        s("after hold, forward", -90.0, TANK_TOP, 0.0),
        s("after hold, forward, orlop", -96.0, ORLOP, -2.0),
        s("after hold, aft", -102.3, TANK_TOP, 2.2),
        s("after hold, aft, orlop", -102.4, ORLOP, -2.7),
        s("boiler room 1 double bottom", -24.0, KEEL, 0.0),
        s("engine room double bottom", -40.0, KEEL, 0.0),
        s("turbine room double bottom", -57.0, KEEL, 0.0),
        s("electric room double bottom", -76.0, KEEL, 0.0),
        s("after hold, forward, double bottom", -90.0, KEEL, 0.0),
        s("after hold, aft, double bottom", -104.0, KEEL, -1.0),
        s("after hold, aft, after end", -114.0, TANK_TOP, 0.0),
        s("after hold, aft, orlop, after end", -114.0, ORLOP, 0.0),
        s("after peak tank", -120.5, TANK_TOP, 0.0),
        s("coal bunker 2", 0.5, TANK_TOP, 0.0),
        s("coal bunker 3", 18.5, TANK_TOP, 0.0),
        s("coal bunker 4", 35.5, TANK_TOP, 0.0),
        s("coal bunker 5", 53.3, TANK_TOP, 0.0),
        s("boiler room 2 double bottom", -8.0, KEEL, 0.0),
        s("boiler room 3 double bottom", 8.0, KEEL, 0.0),
        s("boiler room 4 double bottom", 26.0, KEEL, 0.0),
        s("boiler room 5 double bottom", 44.0, KEEL, 0.0),
    ]
}

/// The working passages E and F decks had before their plates laid them, kept by her smaller
/// sister.
fn small_spaces() -> Spaces {
    vec![
        s("F deck working corridor, boiler room 6", 58.0, F_DECK, -4.0),
        s(
            "F deck working corridor, boiler room 1",
            -18.0,
            F_DECK,
            -6.0,
        ),
        s("E deck working passage, engine room", -30.0, E_DECK, -6.0),
        s("E deck working passage, turbine room", -55.0, E_DECK, -6.0),
        s("E deck working passage, electric room", -80.0, E_DECK, -6.0),
        s(
            "E deck working passage, after hold, forward",
            -95.0,
            E_DECK,
            -6.0,
        ),
        s(
            "E deck working passage, after hold, aft",
            -106.0,
            E_DECK,
            -5.0,
        ),
    ]
}

fn at(spaces: &Spaces, name: &str) -> Vec3 {
    spaces
        .iter()
        .find(|(space, _)| *space == name)
        .map(|(_, at)| *at)
        .unwrap_or_else(|| panic!("{name}"))
}

fn small() -> Arc<ShipLayout> {
    Arc::new(deck::layout("small_titanic"))
}

#[test]
fn every_new_space_has_a_way_up_to_the_forward_well_deck() {
    let titanic = sinking::fleet()
        .layout("titanic")
        .unwrap()
        .expect("the titanic");
    has_a_way_up(&Arc::new(titanic), &spaces());
}

#[test]
fn the_small_titanics_estimated_spaces_have_a_way_up_to_the_forward_well_deck() {
    has_a_way_up(&small(), &estimated_spaces());
}

#[test]
fn the_small_titanics_working_passages_have_a_way_up_to_the_forward_well_deck() {
    has_a_way_up(&small(), &small_spaces());
}

fn under(graph: &Shared<WalkGraph>, at: Vec3, step: f64) -> i32 {
    let surfaces = graph.borrow().surfaces();
    let on = surfaces.borrow().under(at, step, Surfaces::NONE);
    on
}

fn has_a_way_up(layout: &Arc<ShipLayout>, spaces: &Spaces) {
    // Level and dry inside her, as the physics has her before the hit.
    let graph = graph_of(layout);
    let step = deck::rules().step_height;
    let deck_zone = graph
        .borrow()
        .deck_of(platform_named(layout, "forward well deck"));
    let dry = dry(layout);
    for &(space, start) in spaces {
        let on = under(&graph, start, step);
        assert_ne!(
            room(layout, space),
            WalkGraph::NONE,
            "{space} is one of her rooms"
        );
        assert_eq!(
            graph.borrow().zone_at(start, on),
            room(layout, space),
            "it starts in the {space}"
        );
        let route = graph.borrow_mut().route(start, on, deck_zone, &dry, false);
        assert!(!route.is_empty(), "a way up out of the {space}");
        assert_eq!(
            route.last().unwrap().to_zone,
            deck_zone,
            "from the {space} to the forward well"
        );
    }
}

/// A sim of two on a layout held dry, seat 0 at a point and seat 1 out of the way.
fn walker(layout: &Arc<ShipLayout>, at: Vec3) -> MatchSim {
    let mut sim = sims::sim(2, None, Some((**layout).clone()));
    sims::place(&mut sim, 0, at, 0.0);
    sims::place(&mut sim, 1, Vec3::new(60.0, 0.0, 9.0), 0.0);
    bots::hold(&mut sim, &dry(layout));
    sim
}

#[test]
fn a_body_crawls_out_of_no3_holds_double_bottom_and_none_goes_into_it_flooded() {
    // Out from under No. 3 hold's tank top on hands and knees and up through a manhole into the
    // hold's port part.
    let layout = small();
    let graph = graph_of(&layout);
    let double_bottom = room(&layout, "No. 3 hold double bottom");
    let hold = room(&layout, "No. 3 hold, port");
    let dry = dry(&layout);
    let mut sim = walker(&layout, at(&estimated_spaces(), "No. 3 hold double bottom"));
    let (passed, crawled) = bots::walk(&mut sim, &graph, hold, 30.0);
    assert_eq!(passed[0], double_bottom);
    assert!(crawled, "it crawled under the tank top");
    assert_eq!(
        *passed.last().unwrap(),
        hold,
        "crawled out of it into the hold"
    );

    let step = deck::rules().step_height;
    let start = at(&estimated_spaces(), "No. 3 hold, port");
    let on = under(&graph, start, step);
    assert!(
        !graph
            .borrow_mut()
            .route(start, on, double_bottom, &dry, false)
            .is_empty(),
        "down into it, dry"
    );
    let mut waters = IndexMap::new();
    waters.insert("db_hold_3", vec![-18.5]);
    let flooded = flooded(&layout, -layout.freeboard, &waters);
    assert!(
        graph.borrow_mut().flooded(double_bottom, &flooded),
        "its floor under"
    );
    assert!(
        graph
            .borrow_mut()
            .route(start, on, double_bottom, &flooded, false)
            .is_empty(),
        "never flooded"
    );
}

#[test]
fn a_body_walks_up_the_firemens_passages_stair_into_no2_hold() {
    let layout = small();
    let graph = graph_of(&layout);
    let hold = room(&layout, "No. 2 hold");
    let mut sim = walker(&layout, at(&estimated_spaces(), "firemen's passage"));
    let (passed, _) = bots::walk(&mut sim, &graph, hold, 40.0);
    assert_eq!(passed[0], room(&layout, "firemen's passage"));
    assert_eq!(*passed.last().unwrap(), hold, "up out of the passage");
}

#[test]
fn a_body_crawls_out_of_the_turbine_rooms_double_bottom() {
    let layout = small();
    let graph = graph_of(&layout);
    let turbine_room = room(&layout, "turbine engine room");
    let mut sim = walker(
        &layout,
        at(&estimated_spaces(), "turbine room double bottom"),
    );
    let (passed, crawled) = bots::walk(&mut sim, &graph, turbine_room, 40.0);
    assert_eq!(passed[0], room(&layout, "turbine room double bottom"));
    assert!(crawled, "it crawled under the tank top");
    assert_eq!(
        *passed.last().unwrap(),
        turbine_room,
        "crawled out of it into the turbine room"
    );
}

#[test]
fn a_body_walks_aft_along_the_working_passage_through_a_bulkheads_door() {
    // From over the electric room through bulkhead N's E deck door (wtd_e_n) to over the forward
    // after hold.
    let layout = small();
    let graph = graph_of(&layout);
    let goal = room(&layout, "E deck working passage, after hold, forward");
    let mut sim = walker(
        &layout,
        at(&small_spaces(), "E deck working passage, electric room"),
    );
    let (passed, _) = bots::walk(&mut sim, &graph, goal, 30.0);
    assert_eq!(
        passed[0],
        room(&layout, "E deck working passage, electric room")
    );
    assert_eq!(*passed.last().unwrap(), goal, "through the bulkhead's door");
}

/// A body standing still in the depth of a door through a bulkhead — floor in no room, between the
/// rooms either side, each stopping at its own wall: bulkhead D's and C's on F deck (wtd_f_d,
/// wtd_f_c) — stands in the room nearer it, and walks on through the door into the other, either
/// way.
#[test]
fn a_body_standing_in_a_bulkhead_doors_depth_walks_on_through_it() {
    let layout = small();
    let graph = graph_of(&layout);
    let doors = [
        (
            "wtd_f_d",
            "F deck working corridor, boiler room 6",
            "third-class berths",
        ),
        ("wtd_f_c", "F deck landing corridor", "squash court gallery"),
    ];
    for (door, aft_name, fore_name) in doors {
        let aft = room(&layout, aft_name);
        let fore = room(&layout, fore_name);
        let from_x = layout.rooms[aft as usize].area.end().x;
        let depth = layout.rooms[fore as usize].area.position.x - from_x;
        assert!(depth > 0.1, "{door}'s depth is in neither room");

        // A quarter of the way through from each side, bound for the room across.
        let centre_z = layout
            .structure
            .as_ref()
            .unwrap()
            .openings
            .iter()
            .find(|opening| opening.name == door)
            .unwrap_or_else(|| panic!("{door}"))
            .centre
            .z;
        for (nearer, across, part) in [(aft, fore, 0.25), (fore, aft, 0.75)] {
            let start = Vec3::new(from_x + (depth * part), F_DECK, centre_z).held();
            let mut sim = walker(&layout, start);
            let (passed, _) = bots::walk(&mut sim, &graph, across, 10.0);
            assert_eq!(passed[0], nearer, "in {door}'s depth at x {}", start.x);
            assert_eq!(
                *passed.last().unwrap(),
                across,
                "on through {door} from x {}",
                start.x
            );
        }
    }
}

/// How many lines either side of a portal's middle a body is tried along, spread evenly out to
/// SPARE past either side of its width; and how far back from its line on each a body is set down.
const LINES: i32 = 8;
const SPARE: f64 = 0.2;
const BACKS: [f64; 3] = [0.5, 0.8, 1.2];

/// How long a body walks along a portal's way on each try, in ticks: two seconds.
const WALK_TICKS: i32 = 60;

/// How far past a doorway's line a body stands to have gone through it, in metres.
const PAST: f64 = 0.001;

/// How much less than a body's radius round its feet a blocker it is pressed into reaches (#561).
const PRESSED: f64 = 0.02;

/// How near a stair's area, grown by this, a doorway portal's line stands to be tried; and how far
/// out of the stair's heights its floor may stand.
const NEAR: f64 = 1.2;
const STOREY: f64 = 0.5;

/// How many ticks one sim is walked before a fresh one is made.
const FRESH: i32 = 20000;

/// Where the other body stands out of the way: on her poop deck, aft.
fn astern() -> Vec3 {
    Vec3::new(-137.9, 3.3125, 0.0).held()
}

#[test]
fn every_way_through_a_doorway_by_a_stair_is_walked() {
    let ships = [
        ("titanic", deck::layout("titanic")),
        (
            "titanic_britannic",
            sinking::fixture_layout("titanic_britannic"),
        ),
        (
            "titanic_olympic_1913",
            sinking::fixture_layout("titanic_olympic_1913"),
        ),
    ];
    for (name, layout) in ships {
        let layout = Arc::new(layout);
        let graph = graph_of(&layout);
        let mut sim = doorway_sim(&layout);
        let mut tried = 0;
        let mut dead: Vec<String> = Vec::new();
        let portals: Vec<Portal> = graph.borrow().portals().to_vec();
        for portal in &portals {
            if portal.ramp != WalkGraph::NONE || !by_a_stair(&layout, portal) {
                continue;
            }

            if sim.is_over() || sim.state.tick > FRESH {
                sim = doorway_sim(&layout);
            }

            tried += 1;
            if !walked(&mut sim, &graph, portal) {
                dead.push(format!(
                    "{} -> {} at {:?}",
                    portal.from_zone, portal.to_zone, portal.entry
                ));
            }
        }

        assert!(tried > 0, "{name} has doorways by a stair");
        assert!(
            dead.is_empty(),
            "{name}'s ways no body walks: {}",
            dead.join(", ")
        );
    }
}

/// A sim of a layout with two bodies, her held level and dry.
fn doorway_sim(layout: &Arc<ShipLayout>) -> MatchSim {
    let mut sim = sims::sim(2, None, Some((**layout).clone()));
    bots::hold(&mut sim, &dry(layout));
    sim
}

/// Whether a portal's line stands within NEAR of a stair of a layout, its floor within STOREY of
/// the stair's heights.
fn by_a_stair(layout: &ShipLayout, portal: &Portal) -> bool {
    let at = Vec2::new(portal.entry.x, portal.entry.z);
    layout.ramps.iter().any(|ramp| {
        let low = SimMath::min(ramp.start_height, ramp.end_height) - STOREY;
        let high = SimMath::max(ramp.start_height, ramp.end_height) + STOREY;
        portal.entry.y >= low && portal.entry.y <= high && ramp.area.grow(NEAR).has_point(at)
    })
}

/// Whether a body in a sim's seat 0 walks through a portal of a graph its own way on any try.
fn walked(sim: &mut MatchSim, graph: &Shared<WalkGraph>, portal: &Portal) -> bool {
    let rules = deck::rules();
    let way = portal.along.normalized().held();
    let aside = Vec3::new(-way.y, 0.0, way.x);
    let half = portal.half_width + SPARE;
    let line = Vec2::new(portal.entry.x, portal.entry.z);
    for index in 0..(LINES * 2) + 1 {
        let side = if index % 2 == 0 { 1.0 } else { -1.0 };
        let off = half * (index as f64 * 0.5).ceil() * side / LINES as f64;
        for back in BACKS {
            let start = (portal.entry + (aside * off).held()).held();
            let start = (start - (Vec3::new(way.x, 0.0, way.y) * back).held()).held();
            let height = {
                let surfaces = sim.surfaces.borrow();
                let surface = surfaces.under(start, rules.step_height, Surfaces::NONE);
                if surface == Surfaces::NONE {
                    continue;
                }

                surfaces.height_at(surface, start)
            };
            let start = start.with_y(height).held();
            sims::place(sim, 0, start, 0.0);
            sims::place(sim, 1, astern(), 0.0);
            if graph.borrow().zone_at(start, sim.state.seats[0].surface) != portal.from_zone {
                continue;
            }

            if walks_through(sim, graph, portal, way, line) {
                return true;
            }
        }
    }

    false
}

/// Whether the body in a sim's seat 0, walked WALK_TICKS ticks along a way, comes to stand in a
/// portal's to zone PAST a line, never PRESSED before.
fn walks_through(
    sim: &mut MatchSim,
    graph: &Shared<WalkGraph>,
    portal: &Portal,
    way: Vec2,
    line: Vec2,
) -> bool {
    let rules = deck::rules();
    let frame = sims::frame(0, way, 0, f64::NAN);
    for _ in 0..WALK_TICKS {
        sims::step_frame(sim, frame, 1);
        let seat = &sim.state.seats[0];
        if seat.surface == Surfaces::NONE {
            continue;
        }

        let pressed = sim.surfaces.borrow().obstacle_contacts(
            seat.pos,
            rules.body_radius - PRESSED,
            rules.body_height,
            rules.step_height,
            Surfaces::NONE,
            rules.crawl_height,
            -1.0,
            false,
            None,
        );
        if seat.body == PlayerBody::Grounded && !pressed.is_empty() {
            return false;
        }

        let past = (Vec2::new(seat.pos.x, seat.pos.z) - line).held().dot(way);
        if graph.borrow().zone_at(seat.pos, seat.surface) == portal.to_zone && past >= PAST {
            return true;
        }
    }

    false
}
