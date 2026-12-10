//! TitanicWaysTests.cs: FlushTopsTests (a wall's top flush with the deck over it, #558),
//! TitanicStallLanesTests (lanes on the Titanic a bot stalled in, #501, #505) and
//! TitanicWaysDownTests (ways down through the Titanic a body walks, #501).

use crate::common;

use sim::surfaces::ObstacleBody;
use std::sync::Arc;

use common::bots::{self, dry, graph_over, platform_named};
use common::{deck, sims};
use sim::ai::walk_graph::Portal;
use sim::ai::way_through::Doorway;
use sim::ai::{BotFloorWay, WalkGraph, WayThrough};
use sim::ship_ramp::RampAxis;
use sim::sim_math::SimMath;
use sim::{
    BrawlRules, Rect2, Shared, ShipBlocker, ShipLayout, ShipPlatform, ShipRamp, Surfaces, Ticks,
    Vec2, Vec3,
};

/// Godot's Vector3.limit_length.
fn limit_length(vector: Vec3, length: f64) -> Vec3 {
    let had = vector.length();
    let mut vector = vector;
    if had > 0.0 && length < had {
        vector = (vector * (1.0 / had)).held() * length;
    }

    vector.held()
}

/// A quarter metre from a point toward an aim, over the floor (C#'s FloorSteps.Toward).
fn step_toward(at: Vec3, aim: Vec3) -> Vec3 {
    let flat = Vec2::new(aim.x - at.x, aim.z - at.z).held();
    (at + limit_length(Vec3::new(flat.x, 0.0, flat.y), 0.25)).held()
}

fn flat(at: Vec3, to: Vec3) -> f64 {
    Vec2::new(at.x - to.x, at.z - to.z).held().length()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect2 {
    Rect2::new(Vec2::new(x, y), Vec2::new(w, h))
}

fn platform(name: &str, area: Rect2, height: f64) -> ShipPlatform {
    ShipPlatform {
        name: name.into(),
        area,
        height,
        ..ShipPlatform::default()
    }
}

fn rules() -> Arc<BrawlRules> {
    Arc::new(deck::rules())
}

fn titanic() -> Arc<ShipLayout> {
    Arc::new(deck::layout("titanic"))
}

// FlushTopsTests

const DECK: f64 = 0.0;
const LOWER: f64 = -2.6;
const PASSAGE: f64 = -1.0;

/// The awning over the deck, lower than a body is tall.
const AWNING: f64 = 1.5;

/// A floor at a height no float32 holds, which one rounds down (2.29999995), and a box on it.
const RAISED: f64 = 2.3;

/// On the wall's bare top, by the passage; and on the deck beside it.
fn on_the_wall() -> Vec3 {
    Vec3::new(0.0, DECK, 2.0)
}

fn on_the_deck() -> Vec3 {
    Vec3::new(-0.5, DECK, 2.0)
}

/// Test data: a deck at 0 m under an awning, aft of z 1 only to port of the wall; a passage a
/// metre lower to starboard aft; a lower deck under all; and the wall from the lower deck up to
/// the deck, x −0.1 to 0.1, z −3 to 3.
fn flush_layout() -> ShipLayout {
    ShipLayout {
        freeboard: 3.0,
        min_seats: 1,
        max_seats: 1,
        platforms: vec![
            platform("deck fore", rect(-4.0, -3.0, 8.0, 4.0), DECK),
            platform("deck aft", rect(-4.0, 1.0, 3.9, 2.0), DECK),
            platform("passage", rect(0.1, 1.0, 3.9, 2.0), PASSAGE),
            platform("lower", rect(-4.0, -3.0, 8.0, 6.0), LOWER),
            platform("awning", rect(-4.0, -3.0, 8.0, 6.0), AWNING),
        ],
        blockers: vec![ShipBlocker {
            area: rect(-0.1, -3.0, 0.2, 6.0),
            bottom: LOWER,
            top: DECK,
            ..ShipBlocker::default()
        }],
        ..ShipLayout::default()
    }
}

#[test]
fn a_walls_bare_top_flush_with_a_deck_is_walked_as_that_deck() {
    let layout = Arc::new(flush_layout());
    let (surfaces, graph) = graph_over(&layout);
    let rules = rules();
    let deck = surfaces.borrow();
    let top = deck.under(on_the_wall(), rules.step_height, Surfaces::NONE);
    assert_eq!(top, layout.platforms.len() as i32, "on the wall's top");
    let fore = platform_named(&layout, "deck fore");
    assert_eq!(
        deck.footing(top),
        fore,
        "the deck over its middle, not the one it stands on"
    );
    assert_eq!(
        rules.height_at(&deck, on_the_wall()),
        rules.height_at(&deck, on_the_deck()),
        "a body crawls under the awning there as on the deck beside it"
    );
    assert_eq!(
        rules.height_at(&deck, on_the_deck()),
        rules.crawl_height,
        "which is low"
    );
    let graph = graph.borrow();
    let deck_zone = graph.deck_of(fore);
    assert_eq!(
        graph.deck_of(platform_named(&layout, "deck aft")),
        deck_zone,
        "one deck"
    );
    assert_eq!(
        graph.zone_at(on_the_wall(), top),
        deck_zone,
        "in the deck's zone"
    );
    assert_ne!(
        deck_zone,
        graph.deck_of(platform_named(&layout, "lower")),
        "not below"
    );
}

#[test]
fn a_box_stands_on_a_floor_a_float32_rounds_under() {
    let layout = Arc::new(ShipLayout {
        freeboard: 3.0,
        platforms: vec![
            platform("floor", rect(-4.0, -4.0, 8.0, 8.0), 0.0),
            platform("raised", rect(-2.0, -2.0, 4.0, 4.0), RAISED),
        ],
        blockers: vec![ShipBlocker {
            area: rect(-0.5, -0.5, 1.0, 1.0),
            bottom: RAISED,
            top: RAISED + 0.6,
            ..ShipBlocker::default()
        }],
        ..ShipLayout::default()
    });
    let surfaces = deck::surfaces(&layout);
    assert!(
        Vec3::new(0.0, RAISED, 0.0).held().y < RAISED,
        "the float32 rounds it under"
    );
    assert_eq!(
        surfaces.footing(layout.platforms.len() as i32),
        platform_named(&layout, "raised"),
        "on the raised floor, not the one under it"
    );
}

/// A step's riser stands half under the edge of the floor it climbs to, its top flush with that
/// floor: past the edge a body on it is over the floor below, which it stands on, not on the one
/// above.
#[test]
fn a_steps_riser_top_past_the_floor_it_climbs_to_is_the_floor_below() {
    let layout = Arc::new(ShipLayout {
        freeboard: 3.0,
        platforms: vec![
            platform("upper", rect(-4.0, -3.0, 4.0, 6.0), 0.5),
            platform("lower", rect(0.0, -3.0, 4.0, 6.0), 0.0),
        ],
        blockers: vec![ShipBlocker {
            area: rect(-0.1, -3.0, 0.2, 6.0),
            bottom: 0.0,
            top: 0.5,
            ..ShipBlocker::default()
        }],
        ..ShipLayout::default()
    });
    let surfaces = deck::surfaces(&layout);
    let past_the_edge = Vec3::new(0.05, 0.5, 0.0).held();
    let top = surfaces.under(past_the_edge, deck::rules().step_height, Surfaces::NONE);
    assert_eq!(top, layout.platforms.len() as i32, "on the riser's top");
    assert_eq!(
        surfaces.footing(top),
        platform_named(&layout, "lower"),
        "below"
    );
}

// TitanicStallLanesTests

const B_DECK: f64 = 2.75;

/// D deck aft of P, at P's top (#503).
const D_AFT: f64 = -2.1875;
const G_DECK: f64 = -11.0;

/// B deck's open after end, starboard and port of her middle, walked along her after rail.
fn past_the_ladder_feet() -> [Vec3; 3] {
    [
        Vec3::new(-90.0, B_DECK, 5.3).held(),
        Vec3::new(-90.1, B_DECK, 5.3).held(),
        Vec3::new(-90.0, B_DECK, -5.3).held(),
    ]
}

/// How far along her after rail the walk gets: past the ladder's foot, z ±6.06 … ±7.06.
const BEYOND_THE_FOOT: f64 = 7.4;

/// G deck: the passage aft of K, and the passage along the casing past its mouth.
fn in_the_passage() -> Vec3 {
    Vec3::new(-43.0, G_DECK, -12.4).held()
}

const ALONG_THE_CASING: f64 = -9.5;

/// D deck aft of P: the passage's lanes starboard and port of the trunk, from its after side, and
/// how far forward past its forward side, x -122.47, the walk gets.
fn abaft_the_trunk() -> [Vec3; 2] {
    [
        Vec3::new(-126.75, D_AFT, -0.99).held(),
        Vec3::new(-126.75, D_AFT, 0.99).held(),
    ]
}

const FORWARD_OF_THE_TRUNK: f64 = -122.3;

/// C deck: by the doorway into the second-class entrance aft, and a target beyond it.
fn by_the_doorway() -> Vec3 {
    Vec3::new(-90.4, 0.0, -7.93).held()
}

fn past_the_doorway() -> Vec3 {
    Vec3::new(-89.0, 0.0, -7.375).held()
}

/// A body this thin touches only what a body walks into (test_bot_floor_way).
const FEET: f64 = 0.05;

/// Where a body placed at a point on her, held dry and level, stands after walking along a move
/// for so many seconds.
fn walked(layout: &Arc<ShipLayout>, from: Vec3, move_: Vec2, seconds: f64) -> Vec3 {
    let mut sim = sims::sim(2, None, Some((**layout).clone()));
    sims::place(&mut sim, 0, from, 0.0);
    sims::place(&mut sim, 1, Vec3::ZERO, 0.0);
    bots::hold(&mut sim, &dry(layout));
    sims::step_frame(
        &mut sim,
        sims::frame(0, move_, 0, f64::NAN),
        Ticks::from_seconds(seconds),
    );
    sim.state.seats[0].pos
}

#[test]
fn a_body_walks_past_the_foot_of_a_decks_after_ladders() {
    let layout = titanic();
    for from in past_the_ladder_feet() {
        let way = SimMath::sign(from.z);
        let at = walked(&layout, from, Vec2::new(0.0, way), 1.5);
        assert!(
            at.z * way > BEYOND_THE_FOOT,
            "from {from:?} along her after rail"
        );
        assert!((at.y - B_DECK).abs() <= 0.01, "on B deck");
    }
}

#[test]
fn a_body_walks_out_of_the_passage_aft_of_k_onto_the_casings() {
    let at = walked(&titanic(), in_the_passage(), Vec2::new(0.0, 1.0), 1.5);
    assert!(at.z > ALONG_THE_CASING, "through the passage's mouth");
}

#[test]
fn a_body_walks_past_the_trunk_in_d_decks_passage_aft_of_p() {
    let layout = titanic();
    for from in abaft_the_trunk() {
        let at = walked(&layout, from, Vec2::new(1.0, 0.0), 1.5);
        assert!(at.x > FORWARD_OF_THE_TRUNK, "from {from:?} along its lane");
    }
}

#[test]
fn a_bot_finds_its_way_round_past_a_doorway_a_body_just_fits() {
    let layout = titanic();
    let rules = rules();
    let (surfaces, graph) = graph_over(&layout);
    let mut way = BotFloorWay::new(graph, Arc::clone(&rules), 1);
    let mut at = by_the_doorway();
    for _ in 0..80 {
        let on = surfaces
            .borrow()
            .under(at, rules.step_height, Surfaces::NONE);
        let aim = way.toward(at, on, None, past_the_doorway());
        at = step_toward(at, aim);
        let deck = surfaces.borrow();
        let surface = deck.under(at, rules.step_height, Surfaces::NONE);
        assert_ne!(surface, Surfaces::NONE, "on a floor at {at:?}");
        let feet = Vec3::new(at.x, deck.height_at(surface, at), at.z).held();
        let held = deck.obstacle_contacts(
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
        assert!(held.is_empty(), "never into a wall at {at:?}");
        if flat(at, past_the_doorway()) < 0.5 {
            break;
        }
    }

    assert!(flat(at, past_the_doorway()) < 0.5, "at it");
}

// TitanicWaysDownTests

/// D deck aft of bulkhead N, stepped up to her sheer there.
const D_DECK_AFT: f64 = -2.9375;
const E_DECK: f64 = -5.9375;
const F_DECK: f64 = -8.5625;
const DOUBLE_BOTTOM: f64 = -19.8125;

/// A point in each lane of the after second-class stairway's well: D deck's flight down to E comes
/// down to port, E deck's down to F to starboard, F deck's down to G to port.
fn d_flight() -> Vec2 {
    Vec2::new(-92.5, -1.8).held()
}

fn e_flight() -> Vec2 {
    Vec2::new(-91.5, 2.1).held()
}

fn f_flight() -> Vec2 {
    Vec2::new(-91.0, -1.8).held()
}

/// On D deck in the after second-class entrance, aft of the stairway's well, and on G deck in its
/// entrance.
fn on_d_deck() -> Vec3 {
    Vec3::new(-94.0, D_DECK_AFT, 0.15625)
}

fn on_g_deck() -> Vec3 {
    Vec3::new(-89.0, G_DECK, -1.0)
}

/// How far off a flight's end a body stands on the deck there.
const OFF_THE_END: f64 = 0.45;

/// Her, her Surfaces and her walk graph (C#'s OneTimeSetUp).
struct WaysDown {
    layout: Arc<ShipLayout>,
    surfaces: Shared<Surfaces>,
    graph: Shared<WalkGraph>,
}

impl WaysDown {
    fn new() -> Self {
        let layout = titanic();
        let (surfaces, graph) = graph_over(&layout);
        WaysDown {
            layout,
            surfaces,
            graph,
        }
    }

    fn flight(&self, point: Vec2, base: f64) -> i32 {
        self.layout
            .ramps
            .iter()
            .position(|ramp| {
                ramp.area.has_point(point) && SimMath::is_equal_approx(ramp.base(), base)
            })
            .map_or(WalkGraph::NONE, |index| index as i32)
    }

    fn flights(&self) -> [i32; 3] {
        [
            self.flight(d_flight(), E_DECK),
            self.flight(e_flight(), F_DECK),
            self.flight(f_flight(), G_DECK),
        ]
    }

    fn under(&self, at: Vec3) -> i32 {
        self.surfaces
            .borrow()
            .under(at, deck::rules().step_height, Surfaces::NONE)
    }

    fn zone(&self, at: Vec3) -> i32 {
        let on = self.under(at);
        self.graph.borrow().zone_at(at, on)
    }

    /// The portal along a ramp from its high end, or None.
    fn down(&self, ramp: i32) -> Option<Portal> {
        self.graph
            .borrow()
            .portals()
            .iter()
            .find(|portal| portal.ramp == ramp && portal.entry.y > portal.exit.y)
            .cloned()
    }

    /// Walks toward a leg from a point by the floor as a bot follows it, a quarter metre a look:
    /// whether it comes within half a metre of the leg's entry.
    fn walks_to(&self, leg: &Portal, from: Vec3) -> bool {
        let mut way = BotFloorWay::new(self.graph.clone(), rules(), 1);
        let mut at = from;
        for _ in 0..160 {
            let surface = self.under(at);
            let toward = self.graph.borrow().toward(leg, at, surface);
            let aim = way.toward(at, surface, Some(leg), toward);
            at = step_toward(at, aim);
            let on = self.under(at);
            at = at.with_y(self.surfaces.borrow().height_at(on, at)).held();
            if flat(at, leg.entry) < 0.5 {
                return true;
            }
        }

        false
    }
}

/// Where a body stands on the deck off a ramp's high end, or its low end.
fn off(ramp: &ShipRamp, high: bool) -> Vec3 {
    let end = if (ramp.end_height > ramp.start_height) == high {
        1
    } else {
        0
    };
    let point = ramp.end_point(end).held();
    let away = ((point - ramp.end_point(1 - end).held()).held() * Vec3::new(1.0, 0.0, 1.0)).held();
    (point + (away.normalized().held() * OFF_THE_END).held()).held()
}

#[test]
fn her_after_second_class_flights_alternate_the_way_they_rise() {
    let her = WaysDown::new();
    let flights = her.flights();
    for flight in flights {
        assert_ne!(flight, WalkGraph::NONE, "a flight in each lane of the well");
    }

    for index in 0..2 {
        let upper = &her.layout.ramps[flights[index] as usize];
        let lower = &her.layout.ramps[flights[index + 1] as usize];
        assert_eq!(upper.axis, RampAxis::X, "along her");
        let rises_forward = upper.end_height > upper.start_height;
        let next_rises_forward = lower.end_height > lower.start_height;
        assert_ne!(
            rises_forward,
            next_rises_forward,
            "flight {index} against flight {}",
            index + 1
        );
    }
}

#[test]
fn a_body_off_each_flights_foot_walks_round_onto_the_next_ones_head() {
    let her = WaysDown::new();
    let flights = her.flights();
    for index in 0..2 {
        let leg = her
            .down(flights[index + 1])
            .unwrap_or_else(|| panic!("a way down flight {}", index + 1));
        let foot = off(&her.layout.ramps[flights[index] as usize], false);
        assert!(
            her.walks_to(&leg, foot),
            "off flight {index}'s foot onto the next"
        );
    }
}

#[test]
fn her_bots_route_from_d_deck_to_g_deck_down_the_stairway() {
    let her = WaysDown::new();
    let dry = dry(&her.layout);
    let on = her.under(on_d_deck());
    let goal = her.zone(on_g_deck());
    let legs = her
        .graph
        .borrow_mut()
        .route(on_d_deck(), on, goal, &dry, false);
    let down: Vec<i32> = legs
        .iter()
        .filter(|leg| leg.ramp != WalkGraph::NONE)
        .map(|leg| leg.ramp)
        .collect();
    assert_eq!(
        down,
        her.flights().to_vec(),
        "down its three flights and no other"
    );
}

#[test]
fn no_manhole_stands_in_a_passage_through_her_coal() {
    let layout = titanic();
    let passages: Vec<Rect2> = layout
        .rooms
        .iter()
        .filter(|room| room.name.starts_with("passage, tank top"))
        .map(|room| room.area)
        .collect();
    assert!(!passages.is_empty(), "her passages through her coal");
    for ramp in &layout.ramps {
        if SimMath::is_equal_approx(ramp.base(), DOUBLE_BOTTOM) {
            for passage in &passages {
                assert!(
                    !ramp.area.intersects(*passage, false),
                    "a manhole at {:?}",
                    ramp.area
                );
            }
        }
    }
}

#[test]
fn every_passage_through_her_coal_opens_both_ways_at_its_ends() {
    let her = WaysDown::new();
    let rules = rules();
    let mut doors = 0;
    for room in &her.layout.rooms {
        if !room.name.starts_with("passage, tank top") {
            continue;
        }

        let found = room.doors(
            &mut her.surfaces.borrow_mut(),
            rules.crawl_height,
            rules.step_height,
        );
        for door in found {
            doors += 1;
            for way in [door.outward, -door.outward] {
                let doorway = Doorway {
                    surfaces: &her.surfaces,
                    rules: &rules,
                    door: &door,
                    floor_height: room.floor_height,
                    begins: None,
                };
                let off = WayThrough::doorway(
                    &doorway,
                    way,
                    true,
                    WayThrough::STRIDE,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                );
                assert!(
                    !off.is_nan(),
                    "{}'s end at {:?}, {way:?}",
                    room.name,
                    door.middle()
                );
            }
        }
    }

    assert!(doors > 0, "their ends");
}
