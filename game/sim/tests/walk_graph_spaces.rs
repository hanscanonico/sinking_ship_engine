//! WalkGraphSpacesTests and WalkGraphTrawlerSpacesTests: the steamer's and the trawler's old
//! voids made places (#148): from every space fitted into them the bots' walk graph finds a
//! way up to her deck, and a body crawls up out of her double bottom through a manhole and
//! walks on up on deck; once a space's floor is under, no route goes down into it; her deck
//! area is her decks'; and a body walks down every stair into them and back up.

mod common;

use std::sync::Arc;

use common::bots::{self, dry, flooded, graph_of, platform_named, room};
use common::{deck, sims, sinking};
use indexmap::IndexMap;
use sim::ai::WalkGraph;
use sim::sim_math::SimMath;
use sim::{Shared, ShipLayout, Surfaces, Ticks, Vec2, Vec3};

/// The steamer's spaces by name, and a point on each one's floor clear of its stairs and hatches.
fn steamer_spaces() -> Vec<(&'static str, Vec3)> {
    vec![
        ("port double bottom", Vec3::new(3.0, -5.3125, -1.5)),
        ("starboard double bottom", Vec3::new(3.0, -5.3125, 1.5)),
        ("lower hold", Vec3::new(9.0, -5.3125, 0.0)),
        ("shaft tunnel", Vec3::new(-8.0, -5.3125, -1.5)),
        ("stores", Vec3::new(-8.0, -5.3125, 1.5)),
        ("port side passage", Vec3::new(5.4, -1.0, -4.35).held()),
        ("starboard side passage", Vec3::new(5.4, -1.0, 4.35).held()),
        ("steering gear", Vec3::new(-19.0, -1.0, 0.0)),
        ("aft stores", Vec3::new(-13.5, -3.1, -2.0).held()),
        ("lower aft stores", Vec3::new(-13.5, -5.2, 0.0).held()),
        ("bosun's store", Vec3::new(19.3, -1.5, 0.0).held()),
        ("chain locker", Vec3::new(15.5, -4.5, 0.0)),
    ]
}

/// The trawler's spaces by name, and a point on each one's floor.
fn trawler_spaces() -> Vec<(&'static str, Vec3)> {
    vec![
        ("engine room double bottom", Vec3::new(-9.0, -3.5, 0.0)),
        ("fish hold double bottom", Vec3::new(2.0, -3.5, 0.0)),
        ("steering gear", Vec3::new(-12.0, -2.2, -1.0).held()),
        ("fore stores", Vec3::new(8.5, -2.2, 1.0).held()),
        ("port side passage", Vec3::new(1.0, -1.875, -2.8).held()),
        ("starboard side passage", Vec3::new(1.0, -1.875, 2.8).held()),
    ]
}

fn trawler_space(name: &str) -> Vec3 {
    trawler_spaces()
        .into_iter()
        .find(|(space, _)| *space == name)
        .map(|(_, at)| at)
        .expect(name)
}

fn trawler() -> ShipLayout {
    sinking::fleet()
        .layout("trawler")
        .unwrap()
        .expect("the trawler")
}

fn under(graph: &Shared<WalkGraph>, at: Vec3) -> i32 {
    let surfaces = graph.borrow().surfaces();
    let on = surfaces
        .borrow()
        .under(at, deck::rules().step_height, Surfaces::NONE);
    on
}

/// From every space a way up to a deck, level and dry inside her.
fn every_space_has_a_way_up(layout: ShipLayout, spaces: &[(&str, Vec3)], deck_name: &str) {
    let layout = Arc::new(layout);
    let graph = graph_of(&layout);
    let up = graph.borrow().deck_of(platform_named(&layout, deck_name));
    let dry = dry(&layout);
    for &(space, start) in spaces {
        let on = under(&graph, start);
        assert_ne!(
            room(&layout, space),
            WalkGraph::NONE,
            "{space} is one of her rooms"
        );
        assert_eq!(
            graph.borrow().zone_at(start, on),
            room(&layout, space),
            "it starts in the {space}"
        );
        let route = graph.borrow_mut().route(start, on, up, &dry, false);
        assert!(!route.is_empty(), "a way up out of the {space}");
        assert_eq!(
            route.last().unwrap().to_zone,
            up,
            "from the {space} to the {deck_name}"
        );
    }
}

/// Seat 0 of a layout's calm two-seat match, held dry, set at a point (seat 1 at another), walked
/// by the graph toward a deck for so many seconds.
fn walked(
    layout: &Arc<ShipLayout>,
    graph: &Shared<WalkGraph>,
    start: Vec3,
    other: Vec3,
    goal: i32,
    seconds: f64,
) -> (Vec<i32>, bool) {
    let mut sim = sims::sim(2, None, Some((**layout).clone()));
    sims::place(&mut sim, 0, start, 0.0);
    sims::place(&mut sim, 1, other, 0.0);
    bots::hold(&mut sim, &dry(layout));
    bots::walk(&mut sim, graph, goal, seconds)
}

#[test]
fn every_old_void_has_a_way_up_to_the_main_deck() {
    every_space_has_a_way_up(deck::layout("steamer"), &steamer_spaces(), "main deck");
}

#[test]
#[ignore = "needs Faces (P3b): MatchSim::create builds one"]
fn a_body_crawls_out_of_the_double_bottom_and_none_goes_into_it_flooded() {
    // Out from under her tank top on hands and knees, up through a manhole, and on up through
    // her stokehold to her main deck.
    let layout = Arc::new(deck::layout("steamer"));
    let graph = graph_of(&layout);
    let double_bottom = room(&layout, "port double bottom");
    let main_deck = graph.borrow().deck_of(platform_named(&layout, "main deck"));
    let dry = dry(&layout);
    let start = steamer_spaces()[0].1;
    let (passed, crawled) = walked(
        &layout,
        &graph,
        start,
        Vec3::new(-18.0, 1.2, 3.0),
        main_deck,
        40.0,
    );
    assert_eq!(passed[0], double_bottom);
    assert!(crawled, "it crawled under her tank top");
    assert_eq!(
        *passed.last().unwrap(),
        main_deck,
        "crawled out of it and walked up on deck"
    );

    let stokehold = Vec3::new(-1.5, -4.4, 0.0).held();
    let on = under(&graph, stokehold);
    assert!(
        !graph
            .borrow_mut()
            .route(stokehold, on, double_bottom, &dry, false)
            .is_empty(),
        "down into it, dry"
    );
    let mut waters = IndexMap::new();
    waters.insert("engine_bilge_p", vec![-4.9]);
    let flooded = flooded(&layout, -layout.freeboard, &waters);
    assert!(
        graph.borrow_mut().flooded(double_bottom, &flooded),
        "its floor under"
    );
    assert!(
        graph
            .borrow_mut()
            .route(stokehold, on, double_bottom, &flooded, false)
            .is_empty(),
        "never flooded"
    );
}

/// How much of her is under (BotFooting.FloodedShare) reads as it did before: a floor fitted in
/// her old voids, under her waterline, is no part of her deck area.
#[test]
fn her_deck_area_is_her_decks_not_the_floors_fitted_in_her_voids() {
    let layout = Arc::new(deck::layout("steamer"));
    let graph = graph_of(&layout);
    let mut fitted = 0;
    for (platform, deck) in layout.platforms.iter().enumerate() {
        let area = graph.borrow().platform_area(platform as i32);
        if deck.fitted {
            fitted += 1;
            assert_eq!(area, 0.0, "{}: no deck area", deck.name);
        } else {
            assert_eq!(area, deck.area.get_area(), "{}", deck.name);
        }
    }

    assert!(fitted > 0, "she has floors fitted in her old voids");
}

/// Seat 0 of the calm, dry steamer, set down on the deck 0.6 m short of a point and walked
/// straight on through to another and so far past it, for up to four seconds: whether it came
/// to stand there off the stair at that point's height, and whether it crawled.
fn walk_stair(layout: &Arc<ShipLayout>, from: Vec3, to: Vec3, beyond: f64) -> (bool, bool) {
    let rules = deck::rules();
    let heading = Vec2::new(to.x - from.x, to.z - from.z)
        .held()
        .normalized()
        .held();
    let mut sim = sims::sim(2, None, Some((**layout).clone()));
    let start = (from - (Vec3::new(heading.x, 0.0, heading.y) * 0.6).held()).held();
    sims::place(&mut sim, 0, start, 0.0);
    sims::place(&mut sim, 1, Vec3::new(-18.0, 1.2, 3.0), 0.0);
    bots::hold(&mut sim, &dry(layout));
    let mut crawled = false;
    for _ in 0..Ticks::from_seconds(4.0) {
        sims::step_frame(&mut sim, sims::frame(0, heading, 0, f64::NAN), 1);
        let walker = &sim.state.seats[0];
        crawled =
            crawled || rules.height_at(&sim.surfaces.borrow(), walker.pos) < rules.body_height;
        let off =
            walker.surface != Surfaces::NONE && !sim.surfaces.borrow().is_ramp(walker.surface);
        let past = Vec2::new(walker.pos.x - to.x, walker.pos.z - to.z)
            .held()
            .dot(heading);
        if off && SimMath::is_equal_approx(walker.pos.y, to.y) && past >= beyond {
            return (true, crawled);
        }
    }

    (false, crawled)
}

/// Past a hatch's far edge the deck it is cut in is too low to stand under: going down, a body
/// ducks under that edge as its stair goes on down under it, crawling on into a crawl space;
/// coming up, it steps off a ladder's 45° pitch onto the deck at its head, or onto a bulkhead's
/// top flush with that deck.
#[test]
#[ignore = "needs Faces (P3b): MatchSim::create builds one"]
fn a_body_walks_down_every_stair_into_her_old_voids_and_back_up() {
    let layout = Arc::new(deck::layout("steamer"));
    let step = deck::rules().step_height;
    let mut stairs = 0;
    for (index, ramp) in layout.ramps.iter().enumerate() {
        if !ramp.fitted {
            continue;
        }

        stairs += 1;
        let falls = ramp.start_height > ramp.end_height;
        let head = ramp.end_point(if falls { 0 } else { 1 });
        let foot = ramp.end_point(if falls { 1 } else { 0 });
        let crawl_space = layout
            .rooms
            .iter()
            .any(|room| room.crawl_space && room.holds(foot, step));

        // Into a crawl space, on in under the deck past its hatch.
        let (down, crawled) = walk_stair(&layout, head, foot, if crawl_space { 0.3 } else { 0.0 });
        assert!(down, "down stair {index} from {} to {}", head.y, foot.y);
        assert_eq!(
            crawled, crawl_space,
            "stair {index}: crawled only into a crawl space"
        );
        assert!(
            walk_stair(&layout, foot, head, 0.0).0,
            "up stair {index} onto {}",
            head.y
        );
    }

    assert_eq!(stairs, 24, "every stair into her old voids");
}

#[test]
fn every_old_void_of_the_trawler_has_a_way_up_to_the_working_deck() {
    every_space_has_a_way_up(trawler(), &trawler_spaces(), "working deck");
}

#[test]
#[ignore = "needs Faces (P3b): MatchSim::create builds one"]
fn a_body_crawls_out_of_the_trawlers_double_bottom_and_none_goes_into_it_flooded() {
    // Out from under the fish hold's floor on hands and knees, up through a manhole, and on up
    // through her engine room and galley to her working deck.
    let layout = Arc::new(trawler());
    let graph = graph_of(&layout);
    let double_bottom = room(&layout, "fish hold double bottom");
    let up = graph
        .borrow()
        .deck_of(platform_named(&layout, "working deck"));
    let dry = dry(&layout);
    let start = trawler_space("fish hold double bottom");
    let (passed, crawled) = walked(&layout, &graph, start, Vec3::new(-12.0, 0.0, 2.0), up, 60.0);
    assert_eq!(passed[0], double_bottom);
    assert!(crawled, "it crawled under the fish hold's floor");
    assert_eq!(
        *passed.last().unwrap(),
        up,
        "crawled out of it and walked up on deck"
    );

    let hold = Vec3::new(2.0, -2.2, -1.5).held();
    let on = under(&graph, hold);
    assert!(
        !graph
            .borrow_mut()
            .route(hold, on, double_bottom, &dry, false)
            .is_empty(),
        "down into it, dry"
    );
    let mut waters = IndexMap::new();
    waters.insert("hold_bilge", vec![-3.0]);
    let flooded = flooded(&layout, -layout.freeboard, &waters);
    assert!(
        graph.borrow_mut().flooded(double_bottom, &flooded),
        "its floor under"
    );
    assert!(
        graph
            .borrow_mut()
            .route(hold, on, double_bottom, &flooded, false)
            .is_empty(),
        "never flooded"
    );
}

/// From its forward end, where the engine room's manhole comes down, past that stair's side
/// clear of the double bottom's wall and up it or the steering gear's, on up to her working deck.
#[test]
#[ignore = "needs Faces (P3b): MatchSim::create builds one"]
fn a_body_crawls_out_of_the_engine_room_double_bottom_from_its_forward_end() {
    let layout = Arc::new(trawler());
    let graph = graph_of(&layout);
    let double_bottom = room(&layout, "engine room double bottom");
    let up = graph
        .borrow()
        .deck_of(platform_named(&layout, "working deck"));
    let (passed, _) = walked(
        &layout,
        &graph,
        Vec3::new(-3.6, -3.5, 0.6),
        Vec3::new(-12.0, 0.0, 2.0),
        up,
        90.0,
    );
    assert_eq!(passed[0], double_bottom);
    assert_eq!(
        *passed.last().unwrap(),
        up,
        "crawled out of it and walked up on deck"
    );
}

/// From between the feet of its two stairs.
#[test]
#[ignore = "needs Faces (P3b): MatchSim::create builds one"]
fn a_body_walks_up_out_of_either_side_passage() {
    let layout = Arc::new(trawler());
    let graph = graph_of(&layout);
    let up = graph
        .borrow()
        .deck_of(platform_named(&layout, "working deck"));
    for space in ["port side passage", "starboard side passage"] {
        let (passed, _) = walked(
            &layout,
            &graph,
            trawler_space(space),
            Vec3::new(-12.0, 0.0, 2.0),
            up,
            30.0,
        );
        assert_eq!(passed[0], room(&layout, space));
        assert_eq!(*passed.last().unwrap(), up, "up out of the {space}");
    }
}
