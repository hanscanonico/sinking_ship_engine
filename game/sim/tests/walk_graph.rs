//! WalkGraphTests, from the Godot tests/unit/ai/test_walk_graph.gd: the bots' walk graph: rooms
//! and open decks are zones, doorways and ramps the portals between them; flooded zones are never
//! on a route, and a route crosses a wall only through a doorway.

mod common;

use std::sync::Arc;

use common::bots::{
    self, bot, flooded, graph_over, platform_named, pose_of, room, same_legs, schedule_of, zones_on,
};
use common::{deck, sims, sinking};
use indexmap::IndexMap;
use sim::ai::walk_graph::Portal;
use sim::ai::{BotInputSource, BotRefuge, BotStair, WalkGraph};
use sim::ship_blocker::ShipBlocker;
use sim::ship_ramp::RampAxis;
use sim::ship_room::ShipRoom;
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use sim::{
    InputFrame, MatchRunner, MatchSim, Rect2, Shared, ShipLayout, ShipPlatform, ShipPose, ShipRamp,
    Surfaces, Ticks, Vec2, Vec3,
};

const INF: f64 = f64::INFINITY;

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect2 {
    Rect2::new(Vec2::new(x, y), Vec2::new(w, h))
}

fn rows(rows: &[[f64; 4]]) -> sim::sink_scenario::SinkScenario {
    sinking::scenario_of(rows, 0.0)
}

fn dry(layout: &ShipLayout) -> Arc<ShipPose> {
    bots::dry(layout)
}

fn approx(one: Vec3, other: Vec3) -> bool {
    SimMath::is_equal_approx(one.x, other.x)
        && SimMath::is_equal_approx(one.y, other.y)
        && SimMath::is_equal_approx(one.z, other.z)
}

fn steamer() -> Arc<ShipLayout> {
    Arc::new(deck::layout("steamer"))
}

fn step() -> f64 {
    deck::rules().step_height
}

fn under(surfaces: &Shared<Surfaces>, at: Vec3, step: f64) -> i32 {
    surfaces.borrow().under(at, step, Surfaces::NONE)
}

fn platform(name: &str, area: Rect2, height: f64) -> ShipPlatform {
    ShipPlatform {
        name: name.into(),
        area,
        height,
        ..ShipPlatform::default()
    }
}

fn ramp(area: Rect2, axis: RampAxis, start: f64, end: f64) -> ShipRamp {
    ShipRamp {
        area,
        axis,
        start_height: start,
        end_height: end,
        ..ShipRamp::default()
    }
}

/// A ground deck with a high platform in the middle, reached two ways: up by the bow through one
/// mid-height platform, or up by the stern through another.
fn two_way_layout() -> ShipLayout {
    ShipLayout {
        freeboard: 1.0,
        min_seats: 1,
        max_seats: 1,
        platforms: vec![
            platform("ground", rect(-16.0, -6.0, 32.0, 12.0), 0.0),
            platform("bow perch", rect(10.0, -2.0, 4.0, 4.0), 1.0),
            platform("stern perch", rect(-14.0, -2.0, 4.0, 4.0), 1.0),
            platform("top", rect(-2.0, -2.0, 4.0, 4.0), 2.0),
        ],
        ramps: vec![
            ramp(rect(11.0, 2.0, 2.0, 3.0), RampAxis::Z, 1.0, 0.0),
            ramp(rect(2.0, -1.0, 8.0, 2.0), RampAxis::X, 2.0, 1.0),
            ramp(rect(-13.0, 2.0, 2.0, 3.0), RampAxis::Z, 1.0, 0.0),
            ramp(rect(-10.0, -1.0, 8.0, 2.0), RampAxis::X, 1.0, 2.0),
        ],
        ..ShipLayout::default()
    }
}

/// Seat 0 of a two-seat match on a layout set at a point, seat 1 at another.
fn two_seats(layout: &Arc<ShipLayout>, start: Vec3, other: Vec3) -> MatchSim {
    let mut sim = sims::sim(2, None, Some((**layout).clone()));
    sims::place(&mut sim, 0, start, 0.0);
    sims::place(&mut sim, 1, other, 0.0);
    sim
}

#[test]
fn path_from_main_deck_to_the_bridge() {
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let boat_deck = graph.borrow().deck_of(platform_named(&layout, "boat deck"));
    let bridge = graph.borrow().deck_of(platform_named(&layout, "bridge"));
    let calm = pose_of(&layout, sinking::calm());
    let start = Vec3::new(-10.5, 0.0, 2.5);
    let on = under(&surfaces, start, step());
    let route = graph.borrow_mut().route(start, on, bridge, &calm, false);
    assert_eq!(
        zones_on(&route),
        vec![boat_deck, bridge],
        "up to the boat deck, then on up"
    );
    let top = Vec3::new(-2.5, 4.7, 0.0).held();
    let on_top = under(&surfaces, top, 0.1);
    assert!(
        graph
            .borrow_mut()
            .route(top, on_top, bridge, &calm, false)
            .is_empty(),
        "already there"
    );

    // Walked in the sim, one steer point at a time from the foredeck, where nothing stands
    // between it and the first ramp, the route gets a body there.
    let mut sim = two_seats(
        &layout,
        Vec3::new(10.5, 0.0, 3.0),
        Vec3::new(-18.0, 1.2, 0.0),
    );
    bots::walk(&mut sim, &graph, bridge, 20.0);
    let walker = &sim.state.seats[0];
    assert_eq!(
        graph.borrow().zone_at(walker.pos, walker.surface),
        bridge,
        "the walk reached the bridge"
    );
    assert!((walker.pos.y - 4.7).abs() <= 0.0001);
}

#[test]
fn path_from_the_hold_to_the_poop_deck() {
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let hold = room(&layout, "forward hold");
    let poop_deck = graph.borrow().deck_of(platform_named(&layout, "poop deck"));
    let calm = pose_of(&layout, sinking::calm());
    let start = Vec3::new(8.0, -2.6, -2.0).held();
    let on = under(&surfaces, start, step());
    assert_eq!(
        graph.borrow().zone_at(start, on),
        hold,
        "it starts in the hold"
    );
    let route = graph.borrow_mut().route(start, on, poop_deck, &calm, false);
    assert!(!route.is_empty(), "there is a way up");
    assert_eq!(route[0].from_zone, hold);
    assert_eq!(
        route.last().unwrap().to_zone,
        poop_deck,
        "it ends on the poop deck"
    );
    let climbs = route
        .iter()
        .filter(|leg| leg.ramp != WalkGraph::NONE && leg.exit.y > leg.entry.y && leg.entry.y < 0.0)
        .count();
    assert_eq!(climbs, 1, "one stair up out of the lower deck");

    // Walked in the sim, the steer points take a body out of the hold, up a stair and onto the
    // main deck. (On deck, going round the deckhouse is local steering — a bot's, not the
    // graph's.)
    let main_deck = graph.borrow().deck_of(platform_named(&layout, "main deck"));
    let mut sim = two_seats(&layout, start, Vec3::new(-18.0, 1.2, 3.0));
    let (passed, _) = bots::walk(&mut sim, &graph, main_deck, 20.0);
    assert_eq!(
        passed,
        vec![hold, main_deck],
        "out of the hold and up on deck"
    );
    assert_eq!(sim.state.seats[0].pos.y, 0.0);
}

#[test]
fn a_way_out_of_the_stokehold_and_none_back_into_it_flooded() {
    // The steamer's stokehold, down on her tank top (#74): a body under its galleries finds its
    // way out up a stair to them, round them, through a bulkhead's doorway and up on deck; once
    // its floor is under, no route goes down into it, though its galleries stay dry. Dry inside
    // her, though under her waterline, as the physics has her before the hit.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let step = step();
    let stokehold = room(&layout, "stokehold");
    let galleries: Vec<i32> = (0..layout.rooms.len() as i32)
        .filter(|&index| layout.rooms[index as usize].name == "engine room")
        .collect();
    assert_eq!(
        galleries.len(),
        4,
        "aft, forward and either side of the opening"
    );
    let main_deck = graph.borrow().deck_of(platform_named(&layout, "main deck"));
    let dry = dry(&layout);
    let start = Vec3::new(-1.5, -4.6, -2.0).held();
    let on = under(&surfaces, start, step);
    assert_eq!(
        graph.borrow().zone_at(start, on),
        stokehold,
        "it starts in the stokehold"
    );
    let route = graph.borrow_mut().route(start, on, main_deck, &dry, false);
    assert!(!route.is_empty(), "there is a way up out of it");
    assert!(
        galleries.contains(&route[0].to_zone),
        "up a stair to its galleries"
    );
    assert_eq!(
        route.last().unwrap().to_zone,
        main_deck,
        "and on up to the main deck"
    );

    let mut sim = two_seats(&layout, start, Vec3::new(-18.0, 1.2, 3.0));
    bots::hold(&mut sim, &dry);
    let (passed, _) = bots::walk(&mut sim, &graph, main_deck, 20.0);
    assert_eq!(passed[0], stokehold);
    assert_eq!(
        *passed.last().unwrap(),
        main_deck,
        "walked out of it and up on deck"
    );

    // A metre of water over its floor, a metre under its galleries.
    let mut waters = IndexMap::new();
    waters.insert("engine_room", vec![-3.6]);
    let flooded = flooded(&layout, -layout.freeboard, &waters);
    assert!(
        graph.borrow_mut().flooded(stokehold, &flooded),
        "its floor under"
    );
    for &gallery_room in &galleries {
        assert!(
            !graph.borrow_mut().flooded(gallery_room, &flooded),
            "its galleries dry"
        );
    }

    let gallery = Vec3::new(-2.0, -2.6, 2.5).held();
    let on_gallery = under(&surfaces, gallery, step);
    assert_eq!(
        graph.borrow().zone_at(gallery, on_gallery),
        room(&layout, "engine room")
    );
    assert!(
        !graph
            .borrow_mut()
            .route(gallery, on_gallery, stokehold, &dry, false)
            .is_empty(),
        "down it, dry"
    );
    assert!(
        graph
            .borrow_mut()
            .route(gallery, on_gallery, stokehold, &flooded, false)
            .is_empty(),
        "never flooded"
    );
}

#[test]
fn paths_cross_walls_only_through_doors() {
    let rules = deck::rules();
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let portals: Vec<Portal> = graph.borrow().portals().to_vec();
    let mut doorways = 0;
    for portal in &portals {
        let along = Vec3::new(portal.along.x, 0.0, portal.along.y);
        let before = (portal.entry - (along * rules.body_radius * 2.0)).held();
        let past = (portal.exit + (along * rules.body_radius * 2.0)).held();
        if portal.ramp == WalkGraph::NONE {
            doorways += 1;

            // A doorway is a gap at least a body wide, and nothing stands across the walk
            // straight through its middle.
            assert!(portal.half_width * 2.0 >= rules.body_radius * 2.0);
            assert!(
                !surfaces
                    .borrow()
                    .blocked(before, past, rules.body_height, rules.step_height),
                "doorway at {:?} is clear",
                portal.entry
            );
        }

        assert_ne!(portal.from_zone, portal.to_zone);
    }

    assert!(doorways > 0);

    // Rooms that share a wall and no doorway have no way between them: the cabins on the lower
    // deck are entered from the corridor, or up a stair through a scuttle in their floor from the
    // shaft tunnel under them (#148), never through a wall.
    let cabins = [
        room(&layout, "aft port cabin"),
        room(&layout, "middle port cabin"),
        room(&layout, "forward port cabin"),
    ];
    let corridor = room(&layout, "cabin corridor");
    let tunnel = room(&layout, "shaft tunnel");
    for portal in &portals {
        let up_from_under = portal.ramp != WalkGraph::NONE;
        if cabins.contains(&portal.from_zone) {
            assert!(
                portal.to_zone == corridor || (portal.to_zone == tunnel && up_from_under),
                "out of a cabin only into the corridor, or down to the shaft tunnel"
            );
        }

        if cabins.contains(&portal.to_zone) {
            assert!(
                portal.from_zone == corridor || (portal.from_zone == tunnel && up_from_under),
                "into a cabin only from the corridor, or up from the shaft tunnel"
            );
        }
    }

    // And a walk from the engine room to the saloon goes up the inner stair and through
    // doorways — the straight line between them crosses walls and decks.
    let engine_room = room(&layout, "engine room");
    let saloon = room(&layout, "saloon");
    let start = Vec3::new(-2.0, -2.6, -3.5).held();
    let calm = pose_of(&layout, sinking::calm());
    let on = under(&surfaces, start, rules.step_height);
    let route = graph.borrow_mut().route(start, on, saloon, &calm, false);
    assert!(!route.is_empty());
    assert_eq!(route[0].from_zone, engine_room);
    assert_eq!(route.last().unwrap().to_zone, saloon);
    assert_eq!(
        route.last().unwrap().ramp,
        WalkGraph::NONE,
        "into the saloon through a doorway"
    );
}

/// Just short of the head of the steamer's port stair from the boat deck down to the main deck,
/// within its width but a hand outside the line a body walks down it lined up, a body walks on
/// onto the stair, closing on that line as it goes: it is at the head (#543). A body as far short
/// of the head but too far out to the side to line up by it still goes to the head's middle first.
#[test]
fn a_body_at_a_stairs_head_within_its_width_walks_on_onto_it() {
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let head = Vec3::new(3.0, 2.5, -2.7).held();
    let leg = graph
        .borrow()
        .portals()
        .iter()
        .rfind(|portal| portal.ramp != WalkGraph::NONE && approx(portal.entry, head))
        .cloned()
        .expect("the stair down from the boat deck's head there");
    let step = step();
    let at = (head + Vec3::new(-0.05, 0.0, 0.31).held()).held();
    let lined_up = leg.half_width - deck::rules().body_radius;
    assert!(
        (at.z - head.z).abs() > lined_up,
        "outside the line a body walks it lined up"
    );
    assert!((at.z - head.z).abs() < leg.half_width, "within its width");
    let aim = graph.borrow().toward(&leg, at, under(&surfaces, at, step));
    let walk = Vec2::new(aim.x - at.x, aim.z - at.z).normalized();
    assert!(walk.dot(leg.along) > 0.8, "on along the stair: {walk:?}");
    assert!(
        walk.y * SimMath::sign(at.z - head.z) < 0.0,
        "closing on its line"
    );
    let further = (head + Vec3::new(-0.05, 0.0, leg.half_width - 0.05).held()).held();
    let aim = graph
        .borrow()
        .toward(&leg, further, under(&surfaces, further, step));
    let walk = Vec2::new(aim.x - further.x, aim.z - further.z).normalized();
    assert!(
        walk.dot(leg.along) < 0.5,
        "from further out, to the head's middle: {walk:?}"
    );
}

#[test]
fn path_avoids_a_ramp_whose_foot_is_under() {
    let layout = steamer();
    let main_deck = platform_named(&layout, "main deck");
    let boat_deck = platform_named(&layout, "boat deck");
    let poop_deck = platform_named(&layout, "poop deck");
    let (surfaces, graph) = graph_over(&layout);

    // Down by the head far enough that the sea stands over the feet of the ramps up to the boat
    // deck, while the middles of the main deck and the boat deck are dry.
    let by_the_head = pose_of(&layout, rows(&[[0.0, 2.4, 8.0, 0.0]]));
    let main_zone = graph.borrow().deck_of(main_deck);
    let boat_zone = graph.borrow().deck_of(boat_deck);
    assert!(!graph.borrow_mut().flooded(main_zone, &by_the_head));
    assert!(!graph.borrow_mut().flooded(boat_zone, &by_the_head));
    let mut feet = 0;
    for ramp in 0..layout.ramps.len() as i32 {
        let joined = {
            let deck = surfaces.borrow();
            deck.joins(deck.ramp_surface(ramp))
        };
        if let Some(found) = joined.iter().position(|&surface| surface == boat_deck) {
            if layout.platforms[joined[1 - found] as usize].height == 0.0 {
                feet += 1;
                let foot = layout.ramps[ramp as usize].end_point(1 - found as i32);
                assert!(
                    surfaces.borrow().wet(foot, &by_the_head),
                    "ramp {ramp}'s foot is under"
                );
            }
        }
    }

    assert!(feet > 0);

    let abaft = Vec3::new(-10.5, 0.0, 2.5);
    let on = under(&surfaces, abaft, step());
    assert!(
        graph
            .borrow_mut()
            .route(abaft, on, boat_zone, &by_the_head, false)
            .is_empty(),
        "no way up"
    );
    let poop_zone = graph.borrow().deck_of(poop_deck);
    assert_eq!(
        graph
            .borrow_mut()
            .highest_reachable(abaft, on, &by_the_head),
        poop_zone,
        "the high ground it can still reach"
    );
}

/// Down by the head, the bridge stands highest now. Seen settling further by the head over its
/// window, the water under the bridge and the decks forward of it has come up faster than under
/// the poop deck, and the bot marks them down by what it saw: the poop deck is its refuge. A level
/// ship seen settling evenly keeps the highest ground.
#[test]
fn the_refuge_is_marked_down_by_the_water_seen_rising() {
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let bridge = graph.borrow().deck_of(platform_named(&layout, "bridge"));
    let poop_deck = graph.borrow().deck_of(platform_named(&layout, "poop deck"));
    let abaft = Vec3::new(-10.5, 0.0, 2.5);
    let on = under(&surfaces, abaft, step());
    let normal = bot();
    let settling = schedule_of(
        &layout,
        rows(&[[0.0, 0.0, 2.0, 0.0], [10.0, 1.5, 7.0, 0.0]]),
    );
    let mut refuge = BotRefuge::new(graph.clone(), Arc::clone(&normal));
    let then = settling.pose_at(0);
    let mut first_search = graph
        .borrow_mut()
        .search(abaft, on, &then, false, false, None);
    refuge.choose(&mut first_search, &then, 0, WalkGraph::NONE);
    let now = settling.pose_at(Ticks::from_seconds(10.0));
    let mut found = graph
        .borrow_mut()
        .search(abaft, on, &now, false, false, None);
    assert_eq!(
        graph.borrow_mut().highest_in(&mut found, &now),
        bridge,
        "the bridge stands highest now"
    );
    assert_eq!(
        refuge.choose(&mut found, &now, Ticks::from_seconds(10.0), WalkGraph::NONE),
        poop_deck,
        "the water seen rising, the poop deck"
    );
    let even = schedule_of(
        &layout,
        rows(&[[0.0, 0.0, 0.0, 0.0], [10.0, 0.6, 0.0, 0.0]]),
    );
    let mut level = BotRefuge::new(graph.clone(), normal);
    let first = even.pose_at(0);
    let mut first_search = graph
        .borrow_mut()
        .search(abaft, on, &first, false, false, None);
    level.choose(&mut first_search, &first, 0, WalkGraph::NONE);
    let last = even.pose_at(Ticks::from_seconds(10.0));
    let mut all_of_it = graph
        .borrow_mut()
        .search(abaft, on, &last, false, false, None);
    let chosen = level.choose(
        &mut all_of_it,
        &last,
        Ticks::from_seconds(10.0),
        WalkGraph::NONE,
    );
    assert_eq!(
        chosen,
        graph.borrow_mut().highest_in(&mut all_of_it, &last),
        "settling evenly, the highest ground"
    );
}

/// A deck with a perch either side, one height, each up its own stair: the deck leans to neither
/// by more than its heel, so which perch it rises by is a coin a heel swinging across would flip.
fn two_perch_layout() -> ShipLayout {
    ShipLayout {
        freeboard: 3.0,
        platforms: vec![
            platform("deck", rect(-8.0, -12.0, 16.0, 24.0), 0.0),
            platform("port perch", rect(-2.0, -10.0, 4.0, 4.0), 1.0),
            platform("starboard perch", rect(-2.0, 6.0, 4.0, 4.0), 1.0),
        ],
        ramps: vec![
            ramp(rect(2.0, -10.0, 3.0, 4.0), RampAxis::X, 1.0, 0.0),
            ramp(rect(2.0, 6.0, 3.0, 4.0), RampAxis::X, 1.0, 0.0),
        ],
        ..ShipLayout::default()
    }
}

/// A refuge once made for holds while the heel swings across by a little, and through a lurch
/// however far: neither is the way she founders.
#[test]
fn a_refuge_holds_through_a_heel_swinging_across() {
    let layout = Arc::new(two_perch_layout());
    let (surfaces, graph) = graph_over(&layout);
    let normal = bot();
    let start = Vec3::new(-5.0, 0.0, 0.0);
    let on = under(&surfaces, start, step());
    let mut refuges = Vec::new();
    for heel_deg in [3.0, -3.0] {
        let pose = pose_of(&layout, sims::tilted(0.0, heel_deg));
        let mut afresh = BotRefuge::new(graph.clone(), Arc::clone(&normal));
        let mut found = graph
            .borrow_mut()
            .search(start, on, &pose, false, false, None);
        refuges.push(afresh.choose(&mut found, &pose, 0, WalkGraph::NONE));
    }

    assert_ne!(
        refuges[0], refuges[1],
        "afresh, each heel has the other perch higher"
    );
    let mut refuge = BotRefuge::new(graph.clone(), Arc::clone(&normal));
    let swung = pose_of(&layout, sims::tilted(0.0, -0.3));
    let mut found = graph
        .borrow_mut()
        .search(start, on, &swung, false, false, None);
    assert_eq!(
        refuge.choose(&mut found, &swung, 0, refuges[0]),
        refuges[0],
        "kept"
    );
    let lurch = sinking::with_events(
        sims::tilted(0.0, 3.0),
        vec![sinking::lurch(0.0, -15.0, 3.0, 0.0)],
    );
    let lurching = schedule_of(&layout, lurch).pose_at(45);
    assert_ne!(lurching.lurch, 0.0, "a lurch is under way");
    let mut found = graph
        .borrow_mut()
        .search(start, on, &lurching, false, false, None);
    assert_eq!(
        BotRefuge::new(graph.clone(), Arc::clone(&normal)).choose(
            &mut found,
            &lurching,
            45,
            WalkGraph::NONE
        ),
        refuges[1],
        "the lurch heels it the second way"
    );
    assert_eq!(
        refuge.choose(&mut found, &lurching, 45, refuges[0]),
        refuges[0],
        "kept through it"
    );
}

#[test]
fn path_avoids_flooded_platforms() {
    let layout = Arc::new(two_way_layout());
    let (_surfaces, graph) = graph_over(&layout);
    let ground = platform_named(&layout, "ground");
    let bow_perch = graph.borrow().deck_of(platform_named(&layout, "bow perch"));
    let stern_perch = graph
        .borrow()
        .deck_of(platform_named(&layout, "stern perch"));
    let top = graph.borrow().deck_of(platform_named(&layout, "top"));
    assert_eq!(
        layout.problems(1).len(),
        1,
        "only the missing spawn is wrong with it"
    );
    let calm = pose_of(&layout, sinking::calm());

    // Down by the head and level otherwise: the bow perch is under at its middle, the stern perch
    // and the top are not.
    let by_the_head = pose_of(&layout, rows(&[[0.0, 0.0, 10.0, 0.0]]));
    assert!(graph.borrow_mut().flooded(bow_perch, &by_the_head));
    assert!(!graph.borrow_mut().flooded(stern_perch, &by_the_head));
    assert!(!graph.borrow_mut().flooded(top, &by_the_head));

    let forward = Vec3::new(12.0, 0.0, 5.5);
    let dry = zones_on(&graph.borrow_mut().route(forward, ground, top, &calm, false));
    assert_eq!(dry, vec![bow_perch, top], "dry: the short way, by the bow");
    let flooded = zones_on(
        &graph
            .borrow_mut()
            .route(forward, ground, top, &by_the_head, false),
    );
    assert_eq!(
        flooded,
        vec![stern_perch, top],
        "flooded: round by the stern"
    );
    assert!(
        graph
            .borrow_mut()
            .route(forward, ground, bow_perch, &by_the_head, false)
            .is_empty(),
        "never onto it"
    );
}

#[test]
fn routes_never_end_on_a_deck_giving_way() {
    let layout = steamer();
    let (_surfaces, graph) = graph_over(&layout);
    let bridge = graph.borrow().deck_of(platform_named(&layout, "bridge"));
    let boat_deck = platform_named(&layout, "boat deck");
    let from = Vec3::new(-5.0, 2.5, -2.0);
    let scenario =
        sinking::with_events(sinking::calm(), vec![sinking::collapse(4.0, "bridge", 2.0)]);
    let schedule = schedule_of(&layout, scenario);
    let standing = schedule.pose_at(0);
    assert_eq!(
        graph
            .borrow_mut()
            .highest_reachable(from, boat_deck, &standing),
        bridge,
        "while it stands"
    );
    assert!(!graph
        .borrow_mut()
        .route(from, boat_deck, bridge, &standing, false)
        .is_empty());
    for tick in [Ticks::from_seconds(3.0), Ticks::from_seconds(5.0)] {
        let pose = schedule.pose_at(tick);
        assert!(graph.borrow_mut().doomed(bridge, &pose));
        assert_ne!(
            graph.borrow_mut().highest_reachable(from, boat_deck, &pose),
            bridge,
            "tick {tick}"
        );
        assert!(
            graph
                .borrow_mut()
                .route(from, boat_deck, bridge, &pose, false)
                .is_empty(),
            "tick {tick}"
        );
    }
}

#[test]
fn route_leads_out_from_under_a_stair() {
    // Under the inner stair's head in the engine room, where bots used to stand pressing into
    // it: the steer points take a body out to the stair's side, round to its foot, and up it
    // into the deckhouse hall.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let start = Vec3::new(-0.7, -2.6, -2.0).held();
    assert_eq!(
        graph.borrow().zone_at(start, under(&surfaces, start, 0.1)),
        room(&layout, "engine room")
    );
    let hall = room(&layout, "deckhouse hall");
    let mut sim = two_seats(&layout, start, Vec3::new(-18.0, 1.2, 0.0));
    let (passed, _) = bots::walk(&mut sim, &graph, hall, 10.0);
    assert_eq!(*passed.last().unwrap(), hall, "up in the deckhouse hall");
}

/// The cheapest way to every zone from a point, by the plainest Dijkstra there is — every zone
/// looked at for the cheapest each round — over the same portals, rules and pose as the graph's
/// own search.
fn reference_costs(
    graph: &Shared<WalkGraph>,
    surfaces: &Shared<Surfaces>,
    from_pos: Vec3,
    pose: &Arc<ShipPose>,
) -> Vec<f64> {
    let count = graph.borrow().zone_count() as usize;
    let mut cost = vec![INF; count];
    let mut arrived = vec![Vec3::ZERO; count];
    let mut done = vec![false; count];
    let start = graph
        .borrow()
        .zone_at(from_pos, under(surfaces, from_pos, 0.1)) as usize;
    cost[start] = 0.0;
    arrived[start] = from_pos;
    let portals: Vec<Portal> = graph.borrow().portals().to_vec();
    loop {
        let mut zone: Option<usize> = None;
        for index in 0..count {
            if !done[index] && cost[index] < INF && zone.is_none_or(|zone| cost[index] < cost[zone])
            {
                zone = Some(index);
            }
        }

        let Some(zone) = zone else {
            return cost;
        };

        done[zone] = true;
        for portal in &portals {
            let other = portal.to_zone as usize;
            if portal.from_zone as usize != zone || done[other] {
                continue;
            }

            let closed = {
                let mut graph = graph.borrow_mut();
                graph.flooded(other as i32, pose) || graph.doomed(other as i32, pose)
            };
            if closed {
                continue;
            }

            if surfaces.borrow().wet(portal.entry, pose) || surfaces.borrow().wet(portal.exit, pose)
            {
                continue;
            }

            let through = cost[zone]
                + arrived[zone].distance_to(portal.entry)
                + portal.entry.distance_to(portal.exit);
            if through < cost[other] {
                cost[other] = through;
                arrived[other] = portal.exit;
            }
        }
    }
}

#[test]
fn detour_goes_round_through_the_deckhouse() {
    // From the pocket forward of the deckhouse, the starboard strip lies behind the side of the
    // stair up to the boat deck: the way round is in at the deckhouse's forward doorway and out at
    // one on its starboard side — never back out the way it came.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let calm = pose_of(&layout, sinking::calm());
    let pocket = Vec3::new(3.4, 0.0, 1.5).held();
    let strip = Vec3::new(1.5, 0.0, 4.2).held();
    let deck_zone = graph
        .borrow()
        .zone_at(pocket, under(&surfaces, pocket, step()));
    assert_eq!(
        graph.borrow().zone_at(strip, under(&surfaces, strip, 0.35)),
        deck_zone,
        "one open deck"
    );
    let on = under(&surfaces, pocket, 0.35);
    let legs = graph.borrow_mut().detour(pocket, on, strip, &calm);
    assert!(legs.len() > 1, "a way round");
    assert_eq!(legs[0].from_zone, deck_zone, "out of the deck");
    assert_eq!(legs[0].to_zone, room(&layout, "saloon"), "into the saloon");
    assert_eq!(
        legs.last().unwrap().to_zone,
        deck_zone,
        "back onto the deck"
    );
    assert!(legs.last().unwrap().exit.z > 3.0, "by a starboard doorway");
    for leg in &legs {
        assert_eq!(leg.ramp, WalkGraph::NONE, "through doorways only");
    }
}

fn starts() -> [Vec3; 3] {
    [
        Vec3::new(-10.5, 0.0, 2.5),
        Vec3::new(-2.0, -2.6, -3.5).held(),
        Vec3::new(-17.0, 1.2, 0.0).held(),
    ]
}

#[test]
fn one_search_finds_the_cheapest_routes_and_the_high_ground() {
    // One search a think: from it, every route and the highest zone are what a search per
    // question used to give, and its costs are a plain Dijkstra's — dry, and with the lower deck
    // flooding.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let flooding = pose_of(&layout, rows(&[[0.0, layout.freeboard - 2.0, 4.0, 0.0]]));
    for pose in [pose_of(&layout, sinking::calm()), flooding] {
        for start in starts() {
            let on = under(&surfaces, start, 0.1);
            let mut found = graph
                .borrow_mut()
                .search(start, on, &pose, false, false, None);
            let reference = reference_costs(&graph, &surfaces, start, &pose);
            let costs = found.costs().to_vec();
            let count = graph.borrow().zone_count();
            for zone in 0..count {
                let at = zone as usize;
                if reference[at] == INF {
                    assert_eq!(costs[at], INF, "{start:?} to {zone}");
                } else {
                    assert!(
                        (costs[at] - reference[at]).abs() <= 0.0001,
                        "{start:?} to {zone}"
                    );
                }

                let kept = graph.borrow().route_in(&mut found, zone);
                let asked = graph.borrow_mut().route(start, on, zone, &pose, false);
                assert!(same_legs(&kept, &asked), "route {zone}");
            }

            let highest = graph.borrow_mut().highest_in(&mut found, &pose);
            assert_eq!(
                highest,
                graph.borrow_mut().highest_reachable(start, on, &pose)
            );
        }
    }
}

#[test]
fn a_search_asked_lazily_answers_as_one_run_to_its_end() {
    // The think asks a search a few zones' costs and ways, and which zones it reaches: asked in
    // any order, settling only so far, it answers as one run to its end — and what it reaches is
    // every zone that run gives a cost.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let flooding = pose_of(&layout, rows(&[[0.0, layout.freeboard - 2.0, 4.0, 0.0]]));
    let mut rng = SimRng::new(410);
    for pose in [pose_of(&layout, sinking::calm()), flooding] {
        for start in starts() {
            let on = under(&surfaces, start, 0.1);
            let mut whole = graph
                .borrow_mut()
                .search(start, on, &pose, false, false, None);
            let costs = whole.costs().to_vec();
            let mut lazy = graph
                .borrow_mut()
                .search(start, on, &pose, false, false, None);
            let reached = lazy.reached().to_vec();
            let count = graph.borrow().zone_count();
            let mut order: Vec<i32> = (0..count).collect();
            for at in 0..count {
                let other = rng.randi_range(at, count - 1);
                order.swap(at as usize, other as usize);
            }

            for zone in order {
                let at = zone as usize;
                assert_eq!(reached[at] == 1, costs[at] < INF, "reaches {zone}");
                let within = rng.randf_range(0.0, 40.0);
                let near = lazy.cost_to(zone, within);
                assert_eq!(
                    near,
                    if costs[at] <= within { costs[at] } else { INF },
                    "within {zone}"
                );
                assert_eq!(lazy.cost_to(zone, INF), costs[at], "cost to {zone}");
                assert_eq!(lazy.way_to(zone), whole.way_to(zone), "way to {zone}");
            }

            assert_eq!(lazy.costs(), costs.as_slice());
        }
    }
}

#[test]
fn flood_answers_are_worked_out_afresh_for_each_pose() {
    // The graph keeps what a pose says of its zones for as long as it is asked about that pose:
    // the next pose is never answered from the last one.
    let layout = Arc::new(two_way_layout());
    let (_surfaces, graph) = graph_over(&layout);
    let bow_perch = graph.borrow().deck_of(platform_named(&layout, "bow perch"));
    let calm = pose_of(&layout, sinking::calm());
    let by_the_head = pose_of(&layout, rows(&[[0.0, 0.0, 10.0, 0.0]]));
    for round in 0..2 {
        let mut graph = graph.borrow_mut();
        assert!(!graph.flooded(bow_perch, &calm), "calm, round {round}");
        assert!(
            graph.flooded(bow_perch, &by_the_head),
            "by the head, round {round}"
        );
        assert!(graph.world_height(bow_perch, &calm) > graph.world_height(bow_perch, &by_the_head));
        assert!(
            graph.lowest_above_water(bow_perch, &calm)
                > graph.lowest_above_water(bow_perch, &by_the_head)
        );
    }
}

#[test]
fn no_zones_meet_within_jump_height_so_bots_never_jump() {
    // A hop would be a portal between two zones whose platforms meet at an edge too high to step
    // and low enough to jump: the steamer has none — its hatch is a perch inside one zone — so
    // the graph has no hop to offer, and bots never press jump.
    let rules = deck::rules();
    let layout = steamer();
    let (_surfaces, graph) = graph_over(&layout);
    for first in 0..layout.platforms.len() {
        for second in 0..layout.platforms.len() {
            let a = &layout.platforms[first];
            let b = &layout.platforms[second];
            let rise = b.height - a.height;
            if rise <= rules.step_height || rise > rules.jump_height {
                continue;
            }

            if graph.borrow().deck_of(first as i32) == graph.borrow().deck_of(second as i32) {
                continue;
            }

            assert!(
                !a.area.grow(0.001).intersects(b.area, false),
                "{} meets {} a hop up",
                a.name,
                b.name
            );
        }
    }

    let config = Arc::new(sims::config(
        8,
        Some(sinking::scenario("steamer_open_sea")),
        1701,
        Some((*layout).clone()),
    ));
    let mut runner = MatchRunner::new(
        MatchSim::create(&config),
        BotInputSource::fill(&config, &bot(), 0),
    );
    runner.run(20 * Ticks::RATE);
    for tick in runner.input_log.first_tick..runner.input_log.last_tick() + 1 {
        for seat in 0..config.seats {
            let frame = runner.input_log.frame(tick, seat).expect("a frame");
            assert!(
                !frame.is_held(InputFrame::JUMP),
                "seat {seat} jumped at tick {tick}"
            );
        }
    }
}

/// The steamer with a roof a metre over the floor of her aft port cabin, aft of x −10.4, the
/// cabin marked a crawl space — test data, no ship has one yet.
fn crawl_cabin_layout() -> ShipLayout {
    let mut layout = deck::layout("steamer");
    layout
        .platforms
        .push(platform("cabin roof", rect(-12.9, -4.7, 2.5, 4.0), -1.6));
    let cabin = room(&layout, "aft port cabin") as usize;
    layout.rooms[cabin].crawl_space = true;
    layout
}

#[test]
fn a_way_out_of_a_crawl_space_to_the_main_deck_and_none_into_it_flooded() {
    // A body crawling under the cabin's roof finds its way out of the cabin, crawling then
    // walking, and on up to the main deck — and walks it; once the cabin's floor is under, no
    // route goes back into it.
    let layout = Arc::new(crawl_cabin_layout());
    let (surfaces, graph) = graph_over(&layout);
    let step = step();
    let cabin = room(&layout, "aft port cabin");
    let main_deck = graph.borrow().deck_of(platform_named(&layout, "main deck"));
    let dry = dry(&layout);
    let start = Vec3::new(-11.5, -2.6, -1.5).held();
    let on = under(&surfaces, start, step);
    assert_eq!(
        graph.borrow().zone_at(start, on),
        cabin,
        "it starts in the crawl space"
    );
    let route = graph.borrow_mut().route(start, on, main_deck, &dry, false);
    assert!(!route.is_empty(), "there is a way out of it");
    assert_eq!(
        route.last().unwrap().to_zone,
        main_deck,
        "up to the main deck"
    );

    let mut sim = two_seats(&layout, start, Vec3::new(-18.0, 1.2, 3.0));
    bots::hold(&mut sim, &dry);
    let (passed, _) = bots::walk(&mut sim, &graph, main_deck, 30.0);
    assert_eq!(passed[0], cabin);
    assert_eq!(
        *passed.last().unwrap(),
        main_deck,
        "crawled out of it and walked up on deck"
    );

    let on_deck_at = Vec3::new(-10.5, 0.0, 2.5);
    let on_deck = under(&surfaces, on_deck_at, step);
    assert!(
        !graph
            .borrow_mut()
            .route(on_deck_at, on_deck, cabin, &dry, false)
            .is_empty(),
        "down into it, dry"
    );
    let mut waters = IndexMap::new();
    waters.insert("aft_cabins", vec![-2.0]);
    let flooded = flooded(&layout, -layout.freeboard, &waters);
    assert!(
        graph.borrow_mut().flooded(cabin, &flooded),
        "its floor under"
    );
    assert!(
        graph
            .borrow_mut()
            .route(on_deck_at, on_deck, cabin, &flooded, false)
            .is_empty(),
        "never flooded"
    );
}

#[test]
fn a_crawl_space_is_costed_at_crawl_speed() {
    // The flat deck with a room under a roof over x 0…4, open at both ends — test data. A body a
    // metre in from its aft end is a metre's walk from the deck, or that metre at crawl_speed when
    // the room is a crawl space: walk_speed / crawl_speed metres walked.
    let rules = deck::rules();
    for crawl_space in [false, true] {
        let mut layout = deck::layout("flat_deck");
        let roof = platform("", rect(0.0, -4.0, 4.0, 8.0), 1.0);
        let area = roof.area;
        layout.platforms.push(roof);
        layout.rooms = vec![ShipRoom {
            name: "crawlway".into(),
            area,
            crawl_space,
            ..ShipRoom::default()
        }];
        let layout = Arc::new(layout);
        let (surfaces, graph) = graph_over(&layout);
        let start = Vec3::new(1.0, 0.0, 0.0);
        let on = under(&surfaces, start, rules.step_height);
        assert_eq!(graph.borrow().zone_at(start, on), 0, "in the room");
        let calm = pose_of(&layout, sinking::calm());
        let mut found = graph
            .borrow_mut()
            .search(start, on, &calm, false, false, None);
        let pace = if crawl_space {
            rules.walk_speed / rules.crawl_speed
        } else {
            1.0
        };
        let deck_zone = graph.borrow().deck_of(0);
        assert!(
            (found.costs()[deck_zone as usize] - pace).abs() <= 0.0001,
            "crawl space {crawl_space}"
        );
    }
}

/// A pose with every watertight door of a layout shut, and given way when asked.
fn shut_every(layout: &ShipLayout, pose: &mut Arc<ShipPose>, given_way: bool) {
    let pose = Arc::make_mut(pose);
    for door in &layout.structure.as_ref().unwrap().openings {
        if door.shuts_at_hit {
            pose.doors_shut.insert(door.name.clone(), 1.0);
            if given_way {
                pose.opened.insert(door.name.clone(), 2);
            }
        }
    }
}

fn costs_of(
    graph: &Shared<WalkGraph>,
    start: Vec3,
    on: i32,
    pose: &Arc<ShipPose>,
    swim: bool,
    wade: bool,
) -> Vec<f64> {
    graph
        .borrow_mut()
        .search(start, on, pose, swim, wade, None)
        .costs()
        .to_vec()
}

fn honour(surfaces: &Shared<Surfaces>, pose: &Arc<ShipPose>) {
    surfaces.borrow_mut().honour(pose, None, None, false);
}

#[test]
fn a_wade_goes_through_water_but_never_a_shut_door_or_a_flooded_zone() {
    // The wade out (BotRefuge) goes through doorways and stair feet under water, never a
    // watertight door shut across its doorway nor into a zone flooded. Dry, it finds just what the
    // walk finds, its doors open or shut — shut, they cut both short. The engine room a hand
    // under, it reaches past the water that stops the walk, and still into no zone flooded, though
    // a swim goes on into one.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let start = Vec3::new(3.5, -2.6, 2.4).held();
    let on = under(&surfaces, start, step());
    let dry_pose = dry(&layout);
    honour(&surfaces, &dry_pose);
    let walked = costs_of(&graph, start, on, &dry_pose, false, false);
    assert_eq!(
        costs_of(&graph, start, on, &dry_pose, false, true),
        walked,
        "dry, a wade walks"
    );
    let mut shut = dry(&layout);
    shut_every(&layout, &mut shut, false);
    honour(&surfaces, &shut);
    let walled = costs_of(&graph, start, on, &shut, false, false);
    assert_ne!(walled, walked, "her shut doors cut the walk short");
    assert_eq!(
        costs_of(&graph, start, on, &shut, false, true),
        walled,
        "and the wade"
    );

    let settled = pose_of(&layout, rows(&[[0.0, 1.04, -2.0, 0.0]]));
    honour(&surfaces, &settled);
    let here = graph.borrow().zone_at(start, on);
    let dry_way = costs_of(&graph, start, on, &settled, false, false);
    let wade = costs_of(&graph, start, on, &settled, false, true);
    let swim = costs_of(&graph, start, on, &settled, true, false);
    let mut past_the_water = 0;
    let mut flooded_swum = 0;
    for zone in 0..wade.len() {
        if wade[zone] < INF && dry_way[zone] == INF {
            past_the_water += 1;
        }

        if zone as i32 != here && graph.borrow_mut().flooded(zone as i32, &settled) {
            assert_eq!(wade[zone], INF, "never into flooded zone {zone}");
            flooded_swum += i32::from(swim[zone] < INF);
        }
    }

    assert!(past_the_water > 0, "it wades on where the walk stops");
    assert!(flooded_swum > 0, "where a swim goes on into a flooded zone");
}

#[test]
fn a_shut_door_given_way_lets_the_walk_through_again() {
    // The shut doors a graph keeps from pose to pose are worked out again once one gives way
    // (ShipPose.Opened): the walk goes through it as through an open one, though every door is
    // still shut as far in the pose.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let start = Vec3::new(3.5, -2.6, 2.4).held();
    let on = under(&surfaces, start, step());
    let dry_pose = dry(&layout);
    honour(&surfaces, &dry_pose);
    let walked = costs_of(&graph, start, on, &dry_pose, false, false);
    let mut shut = dry(&layout);
    let mut given = dry(&layout);
    shut_every(&layout, &mut shut, false);
    shut_every(&layout, &mut given, true);
    honour(&surfaces, &shut);
    assert_ne!(
        costs_of(&graph, start, on, &shut, false, false),
        walked,
        "her shut doors cut it short"
    );
    honour(&surfaces, &given);
    assert_eq!(
        costs_of(&graph, start, on, &given, false, false),
        walked,
        "given way, they let it by"
    );
    honour(&surfaces, &shut);
    assert_ne!(
        costs_of(&graph, start, on, &shut, false, false),
        walked,
        "and shut again, not"
    );
}

#[test]
fn each_way_of_searching_keeps_its_own_closed_portals() {
    // What a search may not go through is worked out once a pose for each way it may go —
    // walking, wading, swimming: one way searched first changes no answer of another's, nor does a
    // pose searched before.
    let layout = steamer();
    let mut scenario = sinking::scenario("steamer_open_sea");
    scenario.explicit_hit = Some(Arc::new(sinking::explicit_hit(
        1, -2.0, 19.0, 1.0, 0.05, 1.5,
    )));
    let sim = sims::sim(1, Some(scenario), Some((*layout).clone()));
    let (surfaces, shared) = graph_over(&layout);
    let start = Vec3::new(-0.7, -2.6, -2.0).held();
    let surface = under(&surfaces, start, 0.1);
    let ways = [(false, false), (false, true), (true, false), (true, true)];
    let other = [ways[3], ways[1], ways[0], ways[2]];
    let mut differ = false;
    let mut tick = 0;
    while tick < sim.schedule.end_tick() {
        let pose = sim.schedule.pose_at(tick);
        let mut walked: Vec<f64> = Vec::new();
        for order in [ways, other] {
            for (swim, wade) in order {
                let fresh_graph = Shared::new(WalkGraph::new(
                    Arc::clone(&layout),
                    surfaces.clone(),
                    Arc::new(deck::rules()),
                ));
                let mut fresh = fresh_graph
                    .borrow_mut()
                    .search(start, surface, &pose, swim, wade, None);
                let mut found = shared
                    .borrow_mut()
                    .search(start, surface, &pose, swim, wade, None);
                let costs = found.costs().to_vec();
                assert_eq!(costs, fresh.costs(), "at {tick}, swim {swim} wade {wade}");
                for zone in 0..shared.borrow().zone_count() {
                    assert_eq!(found.way_to(zone), fresh.way_to(zone), "way to {zone}");
                }

                if !swim && !wade {
                    walked = costs;
                } else if costs != walked {
                    differ = true;
                }
            }
        }

        tick += Ticks::RATE * 20;
    }

    assert!(differ, "the ways part somewhere as she floods");
}

/// Test data, no ship's: a cabin on the upper deck (0 m) whose fore side, open, gives onto the top
/// of a box stood flush with that deck in a hole cut in it; under the hole a stair runs from the
/// lower deck (−2.5 m) up to the upper deck forward of the hole, under the box's middle — the box's
/// footing.
fn box_over_a_stair_layout() -> ShipLayout {
    ShipLayout {
        freeboard: 3.0,
        min_seats: 1,
        max_seats: 1,
        platforms: vec![
            platform("upper aft", rect(-10.0, -4.0, 10.0, 8.0), 0.0),
            platform("upper fore", rect(6.0, -4.0, 4.0, 8.0), 0.0),
            platform("lower", rect(-10.0, -4.0, 20.0, 8.0), -2.5),
        ],
        ramps: vec![ramp(rect(0.0, -1.0, 6.0, 2.0), RampAxis::X, -2.5, 0.0)],
        blockers: vec![ShipBlocker {
            area: rect(0.0, -2.0, 2.0, 4.0),
            bottom: -1.0,
            top: 0.0,
            ..ShipBlocker::default()
        }],
        rooms: vec![ShipRoom {
            name: "cabin".into(),
            area: rect(-4.0, -2.0, 4.0, 4.0),
            ..ShipRoom::default()
        }],
        ..ShipLayout::default()
    }
}

#[test]
fn a_doorway_onto_a_box_top_standing_on_a_stair_reads_the_stairs_end() {
    // A door's depth is found before any stair's ends are (WalkDoors.FindDepths): the box top
    // through the cabin's fore doorway, whose footing is the stair, is no zone then, never a stair
    // end not yet found (#579). Once they are, a body on it is at the stair's end nearer its
    // height, the upper deck forward, and the doorway leads there.
    let layout = Arc::new(box_over_a_stair_layout());
    let surfaces = Shared::new(deck::surfaces(&layout));
    let top = Vec3::new(0.8, 0.0, 0.0).held();
    let step = step();
    let on = under(&surfaces, top, step);
    assert_eq!(
        on,
        (layout.platforms.len() + layout.ramps.len()) as i32,
        "past the doorway, the box's top"
    );
    {
        let deck = surfaces.borrow();
        assert_eq!(
            deck.footing(on),
            deck.ramp_surface(0),
            "which stands on the stair"
        );
    }
    let graph = Shared::new(WalkGraph::new(
        Arc::clone(&layout),
        surfaces.clone(),
        Arc::new(deck::rules()),
    ));
    let fore = graph
        .borrow()
        .deck_of(platform_named(&layout, "upper fore"));
    assert_eq!(
        graph.borrow().zone_at(top, on),
        fore,
        "on the box, at the stair's head"
    );
    let cabin = room(&layout, "cabin");
    let dry = pose_of(&layout, sinking::calm());
    let inside = Vec3::new(-2.0, 0.0, 0.0);
    let from = under(&surfaces, inside, step);
    let route = graph.borrow_mut().route(inside, from, fore, &dry, false);
    assert_eq!(
        zones_on(&route),
        vec![fore],
        "out through its doorway, over the box"
    );
    if !route.is_empty() {
        assert_eq!(route[0].from_zone, cabin, "from the cabin");
    }
}

fn on_stair(surfaces: &Shared<Surfaces>, stair: i32, x: f64, z: f64) -> Vec3 {
    let at = Vec3::new(x, 0.0, z).held();
    at.with_y(surfaces.borrow().height_at(stair, at)).held()
}

/// A body on a stair within a step of the floor at its foot is on that floor (#562): the stair's
/// sides are a step up off it there, so its route to that floor's zone sets out from where it
/// stands, never on along the stair past its foot, and its route back up takes the stair. Further
/// up, down the stair first; within a step of its head, still through the head, where its sides
/// drop away.
#[test]
fn a_body_on_a_stairs_foot_routes_from_the_floor_there() {
    let layout = Arc::new(two_way_layout());
    let (surfaces, graph) = graph_over(&layout);
    let calm = pose_of(&layout, sinking::calm());
    let ground = graph.borrow().deck_of(platform_named(&layout, "ground"));
    let bow_perch = graph.borrow().deck_of(platform_named(&layout, "bow perch"));
    let stair = surfaces.borrow().ramp_surface(0);
    let step = step();
    let on_its_foot = on_stair(&surfaces, stair, 12.0, 4.8);
    assert!(
        (0.0..=step).contains(&on_its_foot.y),
        "within a step of the ground"
    );
    assert_eq!(
        graph.borrow().zone_at(on_its_foot, stair),
        ground,
        "in the ground's zone"
    );
    let route = graph
        .borrow_mut()
        .route(on_its_foot, stair, ground, &calm, false);
    assert!(zones_on(&route).is_empty(), "already there");
    let route = graph
        .borrow_mut()
        .route(on_its_foot, stair, bow_perch, &calm, false);
    assert_eq!(zones_on(&route), vec![bow_perch], "up the stair");
    if !route.is_empty() {
        assert_eq!(route[0].ramp, 0, "up the stair, by it");
    }

    let up_it = on_stair(&surfaces, stair, 12.0, 3.0);
    assert!(up_it.y > step, "more than a step up it");
    let route = graph.borrow_mut().route(up_it, stair, ground, &calm, false);
    assert_eq!(zones_on(&route), vec![ground], "down it first");
    if !route.is_empty() {
        assert_eq!(route[0].ramp, 0, "down it first, by it");
    }

    let at_its_head = on_stair(&surfaces, stair, 12.0, 2.2);
    assert!(at_its_head.y > 1.0 - step, "within a step of the bow perch");
    let route = graph
        .borrow_mut()
        .route(at_its_head, stair, bow_perch, &calm, false);
    assert_eq!(zones_on(&route), vec![bow_perch], "through the head");
    if !route.is_empty() {
        assert_eq!(route[0].ramp, 0, "through the head, by the stair");
    }
}

/// A bot's last leg down a stair is behind it within a step of the stair's foot, where it is on
/// that floor (BotStair.Through, #562): it goes straight for what it is taking. Its last leg up
/// one is not, within a step of its head: the stair's sides drop away there, and it goes on
/// through the head.
#[test]
fn a_bots_last_leg_down_a_stair_is_through_within_a_step_of_its_foot() {
    let layout = Arc::new(two_way_layout());
    let (surfaces, graph) = graph_over(&layout);
    let stair = BotStair::new(graph.clone(), Arc::new(deck::rules()), bot());
    let ground = graph.borrow().deck_of(platform_named(&layout, "ground"));
    let bow_perch = graph.borrow().deck_of(platform_named(&layout, "bow perch"));
    let mut down: Vec<Portal> = Vec::new();
    let mut up: Vec<Portal> = Vec::new();
    for portal in graph.borrow().portals() {
        if portal.ramp == 0 && portal.to_zone == ground {
            down.push(portal.clone());
        } else if portal.ramp == 0 && portal.to_zone == bow_perch {
            up.push(portal.clone());
        }
    }

    assert_eq!(
        [down.len(), up.len()],
        [1, 1],
        "one leg down the stair and one up it"
    );
    let on = surfaces.borrow().ramp_surface(0);
    let on_its_foot = on_stair(&surfaces, on, 12.0, 4.8);
    let up_it = on_stair(&surfaces, on, 12.0, 3.0);
    let at_its_head = on_stair(&surfaces, on, 12.0, 2.2);
    assert!(
        stair.through(&down, on_its_foot),
        "down, within a step of its foot"
    );
    assert!(!stair.through(&down, up_it), "down, more than a step up it");
    assert!(
        !stair.through(&up, at_its_head),
        "up, within a step of its head"
    );
    let on_beyond = vec![down[0].clone(), up[0].clone()];
    assert!(
        !stair.through(&on_beyond, on_its_foot),
        "with a leg on beyond its foot"
    );
}

#[test]
fn a_sliding_door_forgets_only_what_it_can_change() {
    // A door sliding forgets only the shut answers of the portals its leaf may stand across
    // (WalkDoorLeaves, #636): over doors shutting at their own paces, one giving way and then not,
    // every portal answers as Surfaces.Blocked does asked afresh.
    let layout = steamer();
    let (surfaces, graph) = graph_over(&layout);
    let doors: Vec<String> = layout
        .structure
        .as_ref()
        .unwrap()
        .openings
        .iter()
        .filter(|door| door.shuts_at_hit)
        .map(|door| door.name.clone())
        .collect();
    assert!(doors.len() > 1, "her watertight doors");
    let step = step();
    let lines: Vec<Vec3> = graph.borrow().door_lines().to_vec();
    let portals: Vec<Portal> = graph.borrow().portals().to_vec();
    let mut flips = 0;
    let mut wrong: Vec<String> = Vec::new();
    let mut was = vec![false; portals.len()];
    for tick in 0..14 {
        let mut pose = dry(&layout);
        {
            let pose = Arc::make_mut(&mut pose);
            for (index, door) in doors.iter().enumerate() {
                let shut = SimMath::clamp((tick - (index as i32 * 2)) as f64 / 5.0, 0.0, 1.0);
                pose.doors_shut
                    .insert(door.clone(), if tick < 12 { shut } else { shut * 0.4 });
            }

            if (7..10).contains(&tick) {
                pose.opened.insert(doors[0].clone(), 2);
            }
        }

        honour(&surfaces, &pose);
        for index in 0..portals.len() {
            let fresh = portals[index].ramp == WalkGraph::NONE
                && surfaces.borrow().blocked(
                    lines[index * 2],
                    lines[(index * 2) + 1],
                    step * 2.0,
                    step,
                );
            let kept = graph.borrow_mut().shut_kept(index as i32, &pose);
            if kept != fresh {
                wrong.push(format!("tick {tick} portal {index}"));
            }

            if tick > 0 && kept != was[index] {
                flips += 1;
            }

            was[index] = kept;
        }
    }

    assert!(
        wrong.is_empty(),
        "every portal as Surfaces.Blocked has it: {wrong:?}"
    );
    assert!(flips > 0, "doors shut across portals and open again");
}
