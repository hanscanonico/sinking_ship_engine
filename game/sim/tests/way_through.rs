//! WayThroughTests, from the Godot tests/unit/ai/test_way_through.gd: the walk graph's portals are
//! only where a body could get through (WayThrough, #501). A flight stacked under another in one
//! well is no way, nor one a solid stands in (#537, #541), and a doorway onto a stair's foot gives
//! onto the stair, never the deck under it. On the Titanic a doorway over a stair's head, across the
//! railing along its side, lets no body through (#561). A join beside a flight's side lets none
//! through either way. Every doorway of hers that opened onto a flight's side or high end, or onto
//! a solid's face, is laid so a body goes through it, or walled (#514). Her other ships lose no
//! portal.

mod common;

use std::sync::Arc;

use common::bots::{self, dry, pose_of};
use common::{deck, sims, sinking};
use indexmap::IndexSet;
use sim::ai::{WalkGraph, WayThrough};
use sim::ship_ramp::RampAxis;
use sim::ship_room::{Door, ShipRoom};
use sim::sim_math::SimMath;
use sim::{
    BrawlRules, MatchSim, Rect2, Shared, ShipBlocker, ShipLayout, ShipPlatform, ShipPose, ShipRamp,
    Surfaces, Ticks, Vec2, Vec3,
};

const B_DECK: f64 = 2.75;

/// D deck aft of O, at O's top, and either side of P, at P's (#503).
const D_AFT_O: f64 = -2.6875;
const D_AFT_P: f64 = -2.1875;
const E_DECK: f64 = -5.9375;
const F_DECK: f64 = -8.5625;
const G_DECK: f64 = -11.0;
const ORLOP_AFT: f64 = -13.4375;
const ORLOP_FORWARD: f64 = -12.9375;
const TANK_TOP: f64 = -18.1875;
const DOUBLE_BOTTOM: f64 = -19.8125;

/// The stacked well's decks (stacked_well), and its flights.
const TWEEN: f64 = 2.5;
const TOP: f64 = 5.0;
const UNDER: i32 = 0;
const OVER_IT: i32 = 1;
const ANOTHER_WAY: i32 = 2;

fn p(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z).held()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect2 {
    Rect2::new(Vec2::new(x, y), Vec2::new(w, h))
}

/// The join between the orlop's cargo hold forward of B and its starboard after piece, along the
/// well of the hold ladder up from No. 2 hold's tank top; a point in each clear of it.
fn beside_the_stair() -> Vec3 {
    p(94.09, ORLOP_FORWARD, 3.0)
}

fn in_the_passage() -> Vec3 {
    p(94.0, ORLOP_FORWARD, 5.0)
}

fn in_the_other_passage() -> Vec3 {
    p(92.5, ORLOP_FORWARD, -2.0)
}

/// Doorways that opened onto a flight's side or high end (#514).
fn off_the_flights() -> Vec<Vec3> {
    vec![
        p(-72.625, E_DECK, -2.875),
        p(-108.625, D_AFT_O, -2.75),
        p(-108.625, D_AFT_O, 3.0625),
        p(95.6875, E_DECK, 7.8713),
        p(89.4375, E_DECK, 4.6875),
        p(89.4375, E_DECK, 7.3125),
        p(84.125, E_DECK, 4.6875),
        p(74.125, F_DECK, -4.375),
        p(78.4375, F_DECK, -9.79),
        p(72.1875, G_DECK, -6.25),
        p(-88.5, F_DECK, -4.6875),
        p(-114.375, F_DECK, 2.875),
        p(-65.0, E_DECK, -10.875),
        p(100.8125, E_DECK, 3.375),
        p(92.25, F_DECK, 6.625),
        p(-94.0275, ORLOP_AFT, -2.75),
        p(110.0, DOUBLE_BOTTOM, 0.0),
    ]
}

/// Rooms' edges a solid stands flush against, once read as doorways onto it through a hair's gap
/// (#514).
fn against_solids() -> Vec<Vec3> {
    vec![
        p(-27.7109, E_DECK, -3.156),
        p(13.81, F_DECK, -6.0),
        p(-48.6328, -18.1875, -5.44),
        p(69.3477, TANK_TOP, -2.3125),
    ]
}

/// The third-class women's lavatory on D deck either side of P's line, and its W.C.s standing over
/// that line (#514): their join inside the W.C.s; and its stretch outside them, to port.
fn inside_the_wcs() -> Vec3 {
    p(-118.9688, D_AFT_P, 8.48)
}

fn beside_the_wcs() -> Vec3 {
    p(-118.9688, D_AFT_P, 5.8)
}

/// The after second-class entrance's doorway to port on B deck, over the head of its stair down to
/// C deck and across the railing along the stair's side; and its doorway to starboard.
fn onto_the_railed_hole() -> Vec3 {
    p(-90.375, B_DECK, -2.875)
}

fn the_way_to_starboard() -> Vec3 {
    p(-90.375, B_DECK, 3.0)
}

/// The T.R.S. on D deck forward of B: its doorway aft, into the passage.
fn out_of_the_trs() -> Vec3 {
    p(98.875, -1.25, -2.5)
}

/// E deck aft of bulkhead C, to port (#514).
fn aft_of_c() -> Vec<Vec3> {
    vec![
        p(72.1875, E_DECK, -5.75),
        p(81.25, E_DECK, -7.75),
        p(82.25, E_DECK, -7.15625),
    ]
}

/// Points on the middles of the ladders down from D deck to E deck aft of C, to port and to
/// starboard: in the port one's run stood a solid up to D deck (#537, #541).
fn port_ladder() -> Vec2 {
    Vec2::new(80.0, -4.9).held()
}

fn starboard_ladder() -> Vec2 {
    Vec2::new(80.0, 6.375).held()
}

/// In the passage by the cross passage's ladder down to F deck, the four-berth room and the men's
/// lavatory.
fn by_the_ladder() -> Vec3 {
    p(73.5, E_DECK, -4.4)
}

fn in_the_four_berth_room() -> Vec3 {
    p(81.25, E_DECK, -9.6)
}

fn in_the_lavatory() -> Vec3 {
    p(83.5, E_DECK, -8.8)
}

/// Doorways a stair runs under or through, each with a point on its line, one in the zone its way
/// out of a room would begin in, and one in the zone it would lead into (#551).
fn stairs_through_doorways() -> Vec<[Vec3; 3]> {
    vec![
        [
            p(78.4375, F_DECK, -4.94),
            p(79.0, F_DECK, -3.7),
            p(76.5, F_DECK, -5.0),
        ],
        [
            p(99.3125, ORLOP_FORWARD, 0.4375),
            p(98.5, ORLOP_FORWARD, 0.1875),
            p(100.5, ORLOP_FORWARD, 0.0),
        ],
        [
            p(-65.48, E_DECK, 3.125),
            p(-65.48, E_DECK, 2.6),
            p(-65.48, E_DECK, 3.6),
        ],
        [
            p(78.25, E_DECK, -4.906),
            p(78.6, E_DECK, -4.9),
            p(77.6, E_DECK, -4.9),
        ],
        [
            p(-44.4375, F_DECK, -9.546),
            p(-45.0, F_DECK, -9.5),
            p(-44.0, F_DECK, -9.5),
        ],
    ]
}

/// In F deck's passage aft of C to starboard, along the railing of the stair's well (#551).
fn along_the_well() -> Vec3 {
    p(79.0, F_DECK, -3.7)
}

/// The middle of the orlop's cargo hold's doorway into the firemen's spiral trunk (#551).
fn between_the_ladder_wells() -> Vec3 {
    p(99.3125, ORLOP_FORWARD, 0.1875)
}

/// Her, her Surfaces and walk graph, and her held dry and level (C#'s OneTimeSetUp).
struct Titanic {
    layout: Arc<ShipLayout>,
    surfaces: Shared<Surfaces>,
    graph: Shared<WalkGraph>,
    dry: Arc<ShipPose>,
    rules: Arc<BrawlRules>,
}

impl Titanic {
    fn new() -> Self {
        let layout = Arc::new(deck::layout("titanic"));
        let (surfaces, graph) = bots::graph_over(&layout);
        let dry = dry(&layout);
        Titanic {
            layout,
            surfaces,
            graph,
            dry,
            rules: Arc::new(deck::rules()),
        }
    }

    fn under(&self, at: Vec3) -> i32 {
        self.surfaces
            .borrow()
            .under(at, self.rules.step_height, Surfaces::NONE)
    }

    fn zone(&self, at: Vec3) -> i32 {
        let on = self.under(at);
        self.graph.borrow().zone_at(at, on)
    }

    fn doorways_at(&self, at: Vec3) -> usize {
        self.graph
            .borrow()
            .portals()
            .iter()
            .filter(|portal| portal.ramp == WalkGraph::NONE && portal.entry.distance_to(at) < 0.6)
            .count()
    }

    /// The doorway of hers whose middle stands at a point, or None.
    fn door_at(&self, at: Vec3) -> Option<Door> {
        for room in &self.layout.rooms {
            let doors = room.doors(
                &mut self.surfaces.borrow_mut(),
                self.rules.crawl_height,
                self.rules.step_height,
            );
            for door in doors {
                if door.middle().distance_to(Vec2::new(at.x, at.z)) < 0.1 {
                    return Some(door);
                }
            }
        }

        None
    }

    fn doorway(&self, door: &Door, floor: f64, way: Vec2) -> f64 {
        doorway(&self.surfaces, &self.rules, door, floor, way, true)
    }

    /// A match of two on her held dry, seat 1 at her middle.
    fn sim(&self) -> MatchSim {
        let mut sim = sims::sim(2, None, Some((*self.layout).clone()));
        sims::place(&mut sim, 1, Vec3::ZERO, 0.0);
        bots::hold(&mut sim, &self.dry);
        sim
    }

    /// Whether the body in a sim's seat 0, steered along the graph's way to a goal, stands in it
    /// off any stair within so many seconds.
    fn walks(&self, sim: &mut MatchSim, goal: i32, seconds: f64) -> bool {
        for _ in 0..Ticks::from_seconds(seconds) {
            let (pos, surface) = {
                let walker = &sim.state.seats[0];
                (walker.pos, walker.surface)
            };
            if self.graph.borrow().zone_at(pos, surface) == goal
                && !sim.surfaces.borrow().is_ramp(surface)
            {
                return true;
            }

            let toward = self.graph.borrow_mut().steer(pos, surface, goal, &self.dry);
            let move_ = match toward.first() {
                Some(point) => Vec2::new(point.x - pos.x, point.z - pos.z).normalized(),
                None => Vec2::ZERO,
            };
            sims::step_frame(sim, sims::frame(0, move_, 0, f64::NAN), 1);
        }

        false
    }

    /// The ramp of hers whose area holds a point over E deck, or None.
    fn ladder(&self, point: Vec2) -> i32 {
        self.layout
            .ramps
            .iter()
            .position(|ramp| {
                ramp.area.has_point(point) && SimMath::is_equal_approx(ramp.base(), E_DECK)
            })
            .map_or(WalkGraph::NONE, |index| index as i32)
    }
}

fn doorway(
    surfaces: &Shared<Surfaces>,
    rules: &Arc<BrawlRules>,
    door: &Door,
    floor: f64,
    way: Vec2,
    rails: bool,
) -> f64 {
    WayThrough::doorway(
        surfaces,
        rules,
        door,
        floor,
        way,
        rails,
        WayThrough::STRIDE,
        f64::NEG_INFINITY,
        f64::INFINITY,
        None,
    )
}

fn both_ways(door: &Door) -> [Vec2; 2] {
    [door.outward, -door.outward]
}

fn platform(named: &str, area: Rect2, height: f64) -> ShipPlatform {
    ShipPlatform {
        name: named.into(),
        area,
        height,
        ..ShipPlatform::default()
    }
}

/// A wall over an area, from the deck at 0 up 2.5 m.
fn wall(area: Rect2) -> ShipBlocker {
    ShipBlocker {
        area,
        top: 2.5,
        ..ShipBlocker::default()
    }
}

/// A flight along x over an area from one height to another.
fn flight(area: Rect2, start: f64, end: f64) -> ShipRamp {
    ShipRamp {
        area,
        axis: RampAxis::X,
        start_height: start,
        end_height: end,
        ..ShipRamp::default()
    }
}

fn room_over(named: &str, area: Rect2) -> ShipRoom {
    ShipRoom {
        name: named.into(),
        area,
        ..ShipRoom::default()
    }
}

/// Whether a graph has a way along a ramp.
fn along(graph: &Shared<WalkGraph>, ramp: i32) -> bool {
    graph
        .borrow()
        .portals()
        .iter()
        .any(|portal| portal.ramp == ramp)
}

fn level(layout: &ShipLayout) -> Arc<ShipPose> {
    pose_of(layout, sinking::calm())
}

fn layout_of(platforms: Vec<ShipPlatform>) -> ShipLayout {
    ShipLayout {
        freeboard: 6.0,
        platforms,
        ..ShipLayout::default()
    }
}

/// A test layout's Surfaces and walk graph, and the rules.
fn made(layout: ShipLayout) -> (Arc<ShipLayout>, Shared<Surfaces>, Shared<WalkGraph>) {
    let layout = Arc::new(layout);
    let (surfaces, graph) = bots::graph_over(&layout);
    (layout, surfaces, graph)
}

fn rules() -> Arc<BrawlRules> {
    Arc::new(deck::rules())
}

/// A hold, a tween deck over it and a landing over that — test data. Two flights stand in one well
/// of the tween deck, x -2…4: one up from the hold rising forward to the tween deck (UNDER), one on
/// up from the tween deck rising aft to the landing (OVER_IT), its wedge over the first's (#514).
/// Aft of the well, x -10…-4, another flight up from the hold rises aft to the tween deck
/// (ANOTHER_WAY).
fn stacked_well() -> ShipLayout {
    let mut layout = layout_of(vec![
        platform("hold", rect(-12.0, -4.0, 24.0, 8.0), 0.0),
        platform("tween deck aft", rect(-12.0, -4.0, 2.0, 8.0), TWEEN),
        platform("tween deck forward", rect(4.0, -4.0, 8.0, 8.0), TWEEN),
        platform("tween deck to port", rect(-10.0, -4.0, 14.0, 3.0), TWEEN),
        platform(
            "tween deck to starboard",
            rect(-10.0, 1.0, 14.0, 3.0),
            TWEEN,
        ),
        platform("tween deck between", rect(-4.0, -1.0, 2.0, 2.0), TWEEN),
        platform("landing", rect(-4.0, -1.0, 2.0, 2.0), TOP),
    ]);
    layout.ramps = vec![
        flight(rect(-2.0, -1.0, 6.0, 2.0), 0.0, TWEEN),
        flight(rect(-2.0, -1.0, 6.0, 2.0), TOP, TWEEN),
        flight(rect(-10.0, -1.0, 6.0, 2.0), TWEEN, 0.0),
    ];
    layout
}

#[test]
fn a_flight_stacked_under_another_in_one_well_is_no_way() {
    let (layout, surfaces, graph) = made(stacked_well());
    let rules = rules();
    {
        let deck = surfaces.borrow();
        assert!(
            !WayThrough::flight(&deck, &rules, &layout, UNDER),
            "the flight under is no way"
        );
        assert!(
            WayThrough::flight(&deck, &rules, &layout, OVER_IT),
            "the flight over it is"
        );
        assert!(
            WayThrough::flight(&deck, &rules, &layout, ANOTHER_WAY),
            "nor is the other one"
        );
    }
    assert!(
        !along(&graph, UNDER),
        "no portal runs along the flight under the other"
    );
    assert!(along(&graph, OVER_IT), "the flight over it is still a way");
    let start = Vec3::new(8.0, TWEEN, 0.0);
    let on = surfaces
        .borrow()
        .under(start, rules.step_height, Surfaces::NONE);
    let hold = Vec3::new(0.0, 0.0, -3.0);
    let at_hold = surfaces
        .borrow()
        .under(hold, rules.step_height, Surfaces::NONE);
    let goal = graph.borrow().zone_at(hold, at_hold);
    let legs = graph
        .borrow_mut()
        .route(start, on, goal, &level(&layout), false);
    assert!(!legs.is_empty(), "the hold is reached another way");
    for leg in &legs {
        assert_ne!(leg.ramp, UNDER, "and never down the flight under the other");
    }
}

#[test]
fn a_doorway_no_body_gets_through_has_no_portal_and_a_way_round() {
    let her = Titanic::new();
    let door = her
        .door_at(beside_the_stair())
        .expect("the join beside the stair's side");
    for way in both_ways(&door) {
        let off = her.doorway(&door, beside_the_stair().y, way);
        assert!(off.is_nan(), "no body gets through it");
    }

    let offs = WayThrough::crossings(
        &her.surfaces,
        &her.rules,
        &door,
        beside_the_stair().y,
        f64::NEG_INFINITY,
        f64::INFINITY,
        2,
        None,
    );
    assert!(offs[0].is_nan() && offs[1].is_nan(), "no way either way");
    assert_eq!(
        her.doorways_at(beside_the_stair()),
        0,
        "no portal through it"
    );
    let from = her.under(in_the_passage());
    let other = her.zone(in_the_other_passage());
    assert!(
        !her.graph
            .borrow_mut()
            .route(in_the_passage(), from, other, &her.dry, false)
            .is_empty(),
        "a way round"
    );
}

#[test]
fn doorways_once_onto_a_flight_let_a_body_through_both_ways() {
    let her = Titanic::new();
    for at in off_the_flights() {
        let door = her
            .door_at(at)
            .unwrap_or_else(|| panic!("a doorway at {at:?}"));
        for way in both_ways(&door) {
            let off = her.doorway(&door, at.y, way);
            assert!(
                !off.is_nan(),
                "a body goes through the doorway at {at:?}, {way:?}"
            );
        }
    }
}

#[test]
fn a_rooms_edge_a_solid_stands_flush_against_is_walled() {
    let her = Titanic::new();
    for at in against_solids() {
        assert!(
            her.door_at(at).is_none(),
            "no doorway onto the solid at {at:?}"
        );
    }
}

/// The join of the third-class women's lavatory's two rooms on P's line runs on inside the W.C.s
/// standing over the line: walled there, its stretch to port of them lets a body through both ways
/// (#514).
#[test]
fn the_womens_lavatorys_join_inside_its_wcs_is_walled() {
    let her = Titanic::new();
    assert!(
        her.door_at(inside_the_wcs()).is_none(),
        "no doorway inside the W.C.s"
    );
    let door = her
        .door_at(beside_the_wcs())
        .expect("the join beside the W.C.s");
    for way in both_ways(&door) {
        let off = her.doorway(&door, D_AFT_P, way);
        assert!(
            !off.is_nan(),
            "a body goes through the join beside the W.C.s, {way:?}"
        );
    }

    assert_eq!(
        her.doorways_at(beside_the_wcs()),
        2,
        "a portal through it either way"
    );
}

#[test]
fn e_decks_doorways_aft_of_c_let_a_body_through_both_ways() {
    let her = Titanic::new();
    for at in aft_of_c() {
        let door = her
            .door_at(at)
            .unwrap_or_else(|| panic!("a doorway at {at:?}"));
        for way in both_ways(&door) {
            let off = her.doorway(&door, E_DECK, way);
            assert!(
                !off.is_nan(),
                "a body goes through the doorway at {at:?}, {way:?}"
            );
        }

        assert_eq!(her.doorways_at(at), 2, "a portal through it either way");
    }
}

#[test]
fn a_body_at_rest_walks_into_e_decks_rooms_aft_of_c_and_back_out() {
    // Along the ladderway's lane, past E deck's ladder down to F and D deck's ladder down.
    let her = Titanic::new();
    let mut sim = her.sim();
    let walks = [
        (by_the_ladder(), in_the_four_berth_room()),
        (by_the_ladder(), in_the_lavatory()),
        (in_the_four_berth_room(), by_the_ladder()),
    ];
    for (from, to) in walks {
        sims::place(&mut sim, 0, from, 0.0);
        let goal = her.zone(to);
        assert!(her.walks(&mut sim, goal, 15.0), "from {from:?} to {to:?}");
    }
}

/// The after second-class entrance's doorway to port on B deck opens over the head of its stair
/// down to C deck, across the railing along the stair's side: no body walks out through the
/// doorway, nor in, and the graph has no portal through it (#561). Its doorway to starboard lets a
/// body through both ways, and her deck past the doorway to port is reached round by another.
#[test]
fn a_doorway_over_a_railed_stairs_head_lets_no_body_through() {
    let her = Titanic::new();
    let door = her
        .door_at(onto_the_railed_hole())
        .expect("the entrance's doorway to port");
    let unrailed = doorway(
        &her.surfaces,
        &her.rules,
        &door,
        B_DECK,
        door.outward,
        false,
    );
    assert!(
        !unrailed.is_nan(),
        "but for the railing a body on the stair's head walks out"
    );
    for way in both_ways(&door) {
        let off = her.doorway(&door, B_DECK, way);
        assert!(
            off.is_nan(),
            "the railing holds a body back the way {way:?}, at {off}"
        );
    }

    assert_eq!(
        her.doorways_at(onto_the_railed_hole()),
        0,
        "no portal through the doorway to port"
    );
    assert_eq!(
        her.doorways_at(the_way_to_starboard()),
        2,
        "its doorway to starboard, both ways"
    );
    let in_the_entrance = (the_way_to_starboard() + Vec3::new(-1.0, 0.0, -1.0)).held();
    let on_her_deck = (onto_the_railed_hole() + Vec3::new(0.0, 0.0, -0.8).held()).held();
    let entrance = her.zone(in_the_entrance);
    let deck_zone = her.zone(on_her_deck);
    assert_ne!(
        entrance, deck_zone,
        "the doorway joins the entrance and her deck"
    );
    for (from, to) in [(in_the_entrance, deck_zone), (on_her_deck, entrance)] {
        let on = her.under(from);
        assert!(
            !her.graph
                .borrow_mut()
                .route(from, on, to, &her.dry, false)
                .is_empty(),
            "a way round from {from:?}"
        );
    }
}

/// A portal's room end is the piece a body walking in through the doorway first stands in. Into
/// the T.R.S. through its doorway aft the solid under the stair's head pushes a body aside onto the
/// floor by the doorway, and that floor is the way's end. The doorway keeps a portal either way
/// (#561).
#[test]
fn a_way_in_pushed_aside_by_a_stairs_solid_ends_beside_it() {
    let her = Titanic::new();
    assert_eq!(
        her.doorways_at(out_of_the_trs()),
        2,
        "a portal through the T.R.S.'s doorway either way"
    );
}

/// A way through a doorway begins where a body stands in the zone it leads out of. Where a stair
/// runs under or through a doorway, a body walking through it there stands on the stair, and a body
/// on a stair is in the zone of the end it is nearer in height: the graph has no portal there
/// (#551).
#[test]
fn no_doorways_way_through_begins_on_a_stair_out_of_another_zone() {
    let her = Titanic::new();
    for row in stairs_through_doorways() {
        let from = her.zone(row[1]);
        let to = her.zone(row[2]);
        assert_ne!(from, to, "the doorway at {:?} joins two zones", row[0]);
        for portal in her.graph.borrow().portals() {
            let through = portal.from_zone == from && portal.to_zone == to;
            if portal.ramp == WalkGraph::NONE && through {
                assert!(
                    portal.entry.distance_to(row[0]) > 0.3,
                    "no way from {:?} to {:?} through the doorway at {:?}",
                    row[1],
                    row[2],
                    row[0]
                );
            }
        }
    }
}

/// The orlop's cargo hold opens into the firemen's spiral trunk across the wells of its two
/// ladders up from the tank top; between their railings the hold's floor is narrower than a body:
/// no body walks out of the hold through the doorway (#551).
#[test]
fn no_body_walks_out_of_the_orlop_hold_between_its_ladder_wells() {
    let her = Titanic::new();
    let door = her
        .door_at(between_the_ladder_wells())
        .expect("the hold's doorway into the trunk");
    assert_eq!(door.outward, Vec2::new(1.0, 0.0), "out of the hold, aft");
    let off = her.doorway(&door, ORLOP_FORWARD, door.outward);
    assert!(off.is_nan(), "no body walks out through it, at {off}");
}

#[test]
fn a_body_along_a_stairs_well_on_f_deck_aft_of_c_walks_round_it_to_port() {
    // From the passage to starboard of the well of the stair down to the orlop, its railing along
    // the passage's side, into the passage west of it: along the passage aft of C to port, never
    // across the well.
    let her = Titanic::new();
    let mut sim = her.sim();
    sims::place(&mut sim, 0, along_the_well(), 0.0);
    let to = stairs_through_doorways()[0][2];
    let goal = her.zone(to);
    assert!(
        her.walks(&mut sim, goal, 10.0),
        "into the passage west of the well"
    );
}

#[test]
fn her_other_ships_lose_no_portal() {
    let rules = rules();
    for ship in ["steamer", "trawler", "tug", "barque", "ferry", "freighter"] {
        let layout = Arc::new(deck::layout(ship));
        let surfaces = Shared::new(deck::surfaces(&layout));
        for index in 0..layout.ramps.len() as i32 {
            assert!(
                WayThrough::flight(&surfaces.borrow(), &rules, &layout, index),
                "{ship}'s ramp {index} is walked"
            );
        }

        for room in &layout.rooms {
            let doors = room.doors(
                &mut surfaces.borrow_mut(),
                rules.crawl_height,
                rules.step_height,
            );
            for door in doors {
                // Only a doorway the graph puts a portal through: onto a floor (WalkGraph's lead).
                let beyond = (door.middle() + (door.outward * rules.body_radius * 2.0)).held();
                let outside = Vec3::new(beyond.x, room.floor_height, beyond.y).held();
                let onto = surfaces
                    .borrow()
                    .under(outside, rules.step_height, Surfaces::NONE);
                if door.width() < rules.body_radius * 2.0 || onto == Surfaces::NONE {
                    continue;
                }

                if surfaces.borrow().is_ramp(onto) {
                    continue;
                }

                for way in both_ways(&door) {
                    let off = doorway(&surfaces, &rules, &door, room.floor_height, way, true);
                    assert!(
                        !off.is_nan(),
                        "{ship}'s {} has a doorway a body goes through",
                        room.name
                    );
                }
            }
        }
    }
}

#[test]
fn a_flight_under_a_deck_too_low_to_crawl_under_is_no_way() {
    // A deck at 0, x -6…6, a landing a metre up forward of x 4, and a flight up to it over x 0…4 —
    // test data — under a roof: 0.6 m over the flight's head is too low for anybody, 2 m over it is
    // not.
    let rules = rules();
    for roof in [1.6, 3.0] {
        let mut layout = layout_of(vec![
            platform("deck", rect(-6.0, -4.0, 10.0, 8.0), 0.0),
            platform("landing", rect(4.0, -4.0, 2.0, 8.0), 1.0),
            platform("roof", rect(0.0, -4.0, 4.0, 8.0), roof),
        ]);
        layout.ramps = vec![flight(rect(0.0, -1.0, 4.0, 2.0), 0.0, 1.0)];
        let (layout, surfaces, graph) = made(layout);
        let walked = roof > 2.0;
        assert_eq!(
            WayThrough::flight(&surfaces.borrow(), &rules, &layout, 0),
            walked,
            "under {roof} m"
        );
        assert_eq!(along(&graph, 0), walked, "a way along it under {roof} m");
    }
}

#[test]
fn a_flight_a_solid_stands_in_is_no_way() {
    // A deck at 0, x -6…4, a landing a metre up forward of x 4, and a flight up to it over x 0…4 —
    // test data — with, and without, a block standing across the flight's run over x 1.5…2.5, from
    // the deck up to the landing's height (#537, #541).
    let rules = rules();
    for solid in [false, true] {
        let mut layout = layout_of(vec![
            platform("deck", rect(-6.0, -4.0, 10.0, 8.0), 0.0),
            platform("landing", rect(4.0, -4.0, 2.0, 8.0), 1.0),
        ]);
        layout.ramps = vec![flight(rect(0.0, -1.0, 4.0, 2.0), 0.0, 1.0)];
        if solid {
            let mut block = wall(rect(1.5, -1.2, 1.0, 2.4));
            block.top = 1.0;
            layout.blockers = vec![block];
        }

        let (layout, surfaces, graph) = made(layout);
        let held = WayThrough::solid_in(&surfaces.borrow(), &rules, &layout, 0);
        assert_eq!(held == Vec3::INF, !solid, "a solid in it: {solid}");
        if solid {
            assert!(
                held.x >= 1.5 - rules.body_radius && held.x <= 2.5,
                "where the block stands"
            );
        }

        assert_eq!(
            WayThrough::flight(&surfaces.borrow(), &rules, &layout, 0),
            !solid,
            "walked: {solid}"
        );
        assert_eq!(along(&graph, 0), !solid, "a way along it: {solid}");
    }
}

/// Her ladders down from D deck to E deck aft of C, to port and to starboard, have no solid
/// standing in their runs, so the graph has a way along each (#537, #541).
#[test]
fn her_ladders_down_to_e_deck_aft_of_c_are_ways() {
    let her = Titanic::new();
    for at in [port_ladder(), starboard_ladder()] {
        let ladder = her.ladder(at);
        assert_ne!(ladder, WalkGraph::NONE, "the ladder at {at:?}");
        let held = WayThrough::solid_in(&her.surfaces.borrow(), &her.rules, &her.layout, ladder);
        assert!(
            held == Vec3::INF,
            "no solid in the run of the ladder at {at:?}"
        );
        assert!(
            WayThrough::flight(&her.surfaces.borrow(), &her.rules, &her.layout, ladder),
            "walked at {at:?}"
        );
        assert!(
            along(&her.graph, ladder),
            "a way along the ladder at {at:?}"
        );
    }
}

/// Whether the body in a sim's seat 0, walking along x one way at rest from where it stands,
/// stands off any stair on a deck's height past an x within so many seconds.
fn walks_along(sim: &mut MatchSim, toward: f64, past: f64, deck: f64, seconds: f64) -> bool {
    for _ in 0..Ticks::from_seconds(seconds) {
        let (pos, surface) = {
            let walker = &sim.state.seats[0];
            (walker.pos, walker.surface)
        };
        let beyond = if toward > 0.0 {
            pos.x > past
        } else {
            pos.x < past
        };
        if beyond && (pos.y - deck).abs() < 0.05 && !sim.surfaces.borrow().is_ramp(surface) {
            return true;
        }

        sims::step_frame(sim, sims::frame(0, Vec2::new(toward, 0.0), 0, f64::NAN), 1);
    }

    false
}

/// A body at rest walks up her ladder from E deck to D deck aft of C to port along its middle, and
/// from rest on that open space down it into the cross passage (#541).
#[test]
fn a_body_walks_up_and_down_her_port_ladder_to_d_deck_aft_of_c() {
    let her = Titanic::new();
    let index = her.ladder(port_ladder());
    assert_ne!(index, WalkGraph::NONE, "the ladder to port");
    let ladder = &her.layout.ramps[index as usize];
    let middle = ladder.area.get_center().y;
    let deck_d = SimMath::max(ladder.start_height, ladder.end_height);
    let mut sim = her.sim();
    sims::place(
        &mut sim,
        0,
        Vec3::new(ladder.area.position.x - 0.75, E_DECK, middle),
        0.0,
    );
    let head = ladder.area.end().x + 0.5;
    assert!(
        walks_along(&mut sim, 1.0, head, deck_d, 15.0),
        "up onto D deck"
    );
    sims::place(
        &mut sim,
        0,
        Vec3::new(ladder.area.end().x + 0.75, deck_d, middle),
        0.0,
    );
    let foot = ladder.area.position.x - 0.5;
    assert!(
        walks_along(&mut sim, -1.0, foot, E_DECK, 15.0),
        "down into the cross passage"
    );
}

#[test]
fn a_doorway_onto_a_stairs_foot_gives_onto_the_stair() {
    // A cabin, x -4…0 and z -2…2, walled but for its forward side, on a deck that runs on forward
    // under a steep flight rising forward from the doorway, as wide as the doorway, 2 m up over
    // x 0…2.4 to a landing — test data. The doorway gives onto no zone, and the cabin's way out is
    // up the flight (#537).
    let rules = rules();
    let mut layout = layout_of(vec![
        platform("deck", rect(-6.0, -4.0, 8.4, 8.0), 0.0),
        platform("landing", rect(2.4, -4.0, 2.0, 8.0), 2.0),
    ]);
    layout.blockers = vec![
        wall(rect(-4.1, -2.1, 4.2, 0.2)),
        wall(rect(-4.1, 1.9, 4.2, 0.2)),
        wall(rect(-4.1, -2.1, 0.2, 4.2)),
    ];
    layout.ramps = vec![flight(rect(0.0, -2.0, 2.4, 4.0), 0.0, 2.0)];
    layout.rooms = vec![room_over("cabin", rect(-4.0, -2.0, 4.0, 4.0))];
    let (layout, surfaces, graph) = made(layout);
    for portal in graph.borrow().portals() {
        let out_of = portal.from_zone == 0 || portal.to_zone == 0;
        assert!(
            !(out_of && portal.ramp == WalkGraph::NONE),
            "no doorway out of the cabin onto the deck under the flight, at {:?}",
            portal.entry
        );
    }

    let start = Vec3::new(3.4, 2.0, 0.0).held();
    let on = surfaces
        .borrow()
        .under(start, rules.step_height, Surfaces::NONE);
    let legs = graph
        .borrow_mut()
        .route(start, on, 0, &level(&layout), false);
    assert_eq!(legs.len(), 1, "the cabin is reached down the flight");
    if !legs.is_empty() {
        assert_eq!(legs[0].ramp, 0, "along it");
    }
}

#[test]
fn a_wide_doorway_whose_middle_gives_onto_a_stair_gives_onto_the_deck_beside_it() {
    // A cabin, x -4…0 and z -4…0, walled but for its forward side, 4 m wide, on a deck — test data.
    // A flight rises forward from 0.4 m off the doorway's middle, a metre wide, to a landing. A way
    // out onto the deck stands, as wide as it is, either side of the flight, never across it.
    let rules = rules();
    let mut layout = layout_of(vec![
        platform("deck", rect(-6.0, -6.0, 10.4, 12.0), 0.0),
        platform("landing", rect(4.4, -3.0, 2.0, 2.0), 1.0),
    ]);
    layout.blockers = vec![
        wall(rect(-4.1, -4.1, 4.2, 0.2)),
        wall(rect(-4.1, -0.1, 4.2, 0.2)),
        wall(rect(-4.1, -4.1, 0.2, 4.2)),
    ];
    layout.ramps = vec![flight(rect(0.4, -2.5, 4.0, 1.0), 0.0, 1.0)];
    layout.rooms = vec![room_over("cabin", rect(-4.0, -4.0, 4.0, 4.0))];
    let (layout, surfaces, graph) = made(layout);
    let deck_zone = graph.borrow().deck_of(0);
    let mut ways: IndexSet<(i32, i32)> = IndexSet::new();
    let mut sides: IndexSet<i32> = IndexSet::new();
    for portal in graph.borrow().portals() {
        if portal.ramp == WalkGraph::NONE {
            ways.insert((portal.from_zone, portal.to_zone));
        }
    }

    assert!(
        ways.contains(&(0, deck_zone)),
        "out of the cabin onto the deck"
    );
    assert!(ways.contains(&(deck_zone, 0)), "and back in");
    for portal in graph.borrow().portals() {
        if portal.ramp == WalkGraph::NONE && portal.from_zone == 0 {
            let near = portal.entry.z + portal.half_width;
            let far = portal.entry.z - portal.half_width;
            assert!(
                near < -2.4 || far > -1.6,
                "the way out at z {}, {} wide, keeps off the flight",
                portal.entry.z,
                portal.half_width * 2.0
            );
            sides.insert(SimMath::sign(portal.entry.z + 2.0) as i32);
        }
    }

    assert_eq!(sides.len(), 2, "a way out either side of the flight");
    let start = Vec3::new(-3.0, 0.0, 4.0);
    let on = surfaces
        .borrow()
        .under(start, rules.step_height, Surfaces::NONE);
    let legs = graph
        .borrow_mut()
        .route(start, on, 0, &level(&layout), false);
    assert!(!legs.is_empty(), "so the cabin is not sealed");
}

#[test]
fn a_flights_foot_short_of_its_rooms_edge_ends_in_the_room() {
    // A hall, x -4…4, walled all round on a floor at 0 that runs on 0.4 m past its forward wall,
    // and a deck 2 m up aft of it — test data. A flight down from the deck into the hall ends 0.44 m
    // short of the hall's forward edge. The flight is the only way in.
    let rules = rules();
    let mut layout = layout_of(vec![
        platform("deck", rect(-10.0, -4.0, 6.0, 8.0), 2.0),
        platform("floor", rect(-4.0, -4.0, 8.4, 8.0), 0.0),
    ]);
    layout.blockers = vec![
        wall(rect(-4.1, -4.1, 8.2, 0.2)),
        wall(rect(-4.1, 3.9, 8.2, 0.2)),
        wall(rect(3.9, -4.1, 0.2, 8.2)),
        wall(rect(-4.1, -4.1, 0.2, 3.1)),
        wall(rect(-4.1, 1.0, 0.2, 3.1)),
    ];
    layout.ramps = vec![flight(rect(-4.0, -1.0, 7.56, 2.0), 2.0, 0.0)];
    layout.rooms = vec![room_over("hall", rect(-4.0, -4.0, 8.0, 8.0))];
    let (layout, surfaces, graph) = made(layout);
    let stair = surfaces.borrow().ramp_surface(0);
    assert!(
        graph.borrow().way_off(stair, 0).is_some(),
        "the flight's foot is in the hall"
    );
    let start = Vec3::new(-7.0, 2.0, 0.0);
    let on = surfaces
        .borrow()
        .under(start, rules.step_height, Surfaces::NONE);
    let legs = graph
        .borrow_mut()
        .route(start, on, 0, &level(&layout), false);
    assert!(!legs.is_empty(), "so the hall is reached down it");
}
