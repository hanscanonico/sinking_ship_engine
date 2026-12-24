//! Crawling, without a button, where headroom is under body_height and at least crawl_height.

use crate::common;

use std::sync::Arc;

use common::{bots, deck, sims};
use indexmap::IndexMap;
use sim::player_state::{PlayerBody, PlayerState};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_platform::ShipPlatform;
use sim::sim_math::SimMath;
use sim::surfaces::Surfaces;
use sim::{InputFrame, MatchSim, ShipLayout, Ticks, Vec2, Vec3};

fn roof(name: &str, area: Rect2, height: f64) -> ShipPlatform {
    ShipPlatform {
        name: name.into(),
        area,
        height,
        ..ShipPlatform::default()
    }
}

/// A roof over x 0…4: test data, no ship has a space this low yet.
fn roofed_layout(height: f64) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.platforms.push(roof(
        "roof",
        Rect2::new(Vec2::new(0.0, -4.0), Vec2::new(4.0, 8.0)),
        height,
    ));
    layout
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

#[test]
fn the_rules_hold_a_crawl_under_a_standing_body() {
    let rules = deck::rules();
    assert!(rules.problems().is_empty(), "the shipped numbers hold");
    assert!(rules.crawl_height < rules.body_height);
    assert!(rules.crawl_speed < rules.walk_speed);
    let mut tall = deck::rules();
    tall.crawl_height = tall.body_height;
    assert_eq!(
        tall.problems(),
        vec!["brawl rules: crawl_height must be below body_height".to_string()]
    );
    let mut flat = deck::rules();
    flat.crawl_height = 0.0;
    assert_eq!(
        flat.problems(),
        vec!["brawl rules: crawl_height must be positive".to_string()]
    );
    let mut still = deck::rules();
    still.crawl_speed = 0.0;
    assert_eq!(
        still.problems(),
        vec!["brawl rules: crawl_speed must be positive".to_string()]
    );
    let mut quick = deck::rules();
    quick.crawl_speed = quick.walk_speed + 1.0;
    assert_eq!(
        quick.problems(),
        vec!["brawl rules: crawl_speed must not exceed walk_speed".to_string()]
    );
}

#[test]
fn a_landing_found_already_gives_the_height_and_headroom_asked_afresh() {
    // MatchView finds each body's landing once a frame and hands it on (height_on).
    let rules = deck::rules();
    let layout = Arc::new(roofed_layout(1.0));
    let surfaces = deck::match_surfaces(&layout, &deck::match_pose(&layout, None));
    for feet in [
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::new(-3.0, 0.0, 0.0),
        Vec3::new(6.0, 0.0, 1.0),
        Vec3::new(2.0, 1.0, 0.0),
        Vec3::new(0.0, -30.0, 0.0),
        Vec3::new(400.0, 0.0, 0.0),
    ] {
        let ground = surfaces.landing(feet, -1);
        assert_eq!(
            rules.height_on(&surfaces, feet, ground),
            rules.height_at(&surfaces, feet),
            "{feet:?}"
        );
        assert_eq!(
            rules.headroom_on(&surfaces, feet, ground),
            rules.headroom(&surfaces, feet),
            "{feet:?}"
        );
    }

    let under_roof = Vec3::new(2.0, 0.0, 0.0);
    let landing = surfaces.landing(under_roof, -1);
    assert_eq!(
        rules.height_on(&surfaces, under_roof, landing),
        rules.crawl_height,
        "under the roof"
    );
    assert_eq!(
        rules.headroom_on(&surfaces, under_roof, Surfaces::NONE),
        f64::INFINITY,
        "over nothing"
    );
}

fn planar_speed(player: &PlayerState) -> f64 {
    SimMath::round_to_single(Vec2::new(player.vel.x, player.vel.z).held().length())
}

fn roofed_sim(seats: i32, height: f64) -> MatchSim {
    sims::sim(seats, None, Some(roofed_layout(height)))
}

#[test]
fn a_body_walking_under_a_low_ceiling_crawls_and_stands_again_past_it() {
    let rules = deck::rules();
    let mut sim = roofed_sim(1, 1.0);
    sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, 0.0), 0.0);
    let toward_bow = sims::frame(0, Vec2::RIGHT, 0, f64::NAN);
    let mut crawled = 0;
    for _ in 0..10 * Ticks::RATE {
        if sim.state.seats[0].pos.x >= 8.0 {
            break;
        }

        sims::step_frame(&mut sim, toward_bow, 1);
        let walker = &sim.state.seats[0];
        assert_eq!(
            walker.body,
            PlayerBody::Grounded,
            "on the deck at x {:.2}",
            walker.pos.x
        );
        assert_eq!(walker.pos.y, 0.0);
        let height = rules.height_at(&sim.surfaces.borrow(), walker.pos);
        if walker.pos.x > 1.0 && walker.pos.x < 4.0 {
            crawled += 1;
            assert_eq!(height, rules.crawl_height, "crawling under the roof");
            assert!(
                (planar_speed(walker) - rules.crawl_speed).abs() <= 0.0001,
                "at a crawl"
            );
        } else if walker.pos.x < -0.5 || walker.pos.x > 4.5 {
            assert_eq!(height, rules.body_height, "standing in the open");
        }

        if walker.pos.x > 5.0 {
            assert!(
                (planar_speed(walker) - rules.walk_speed).abs() <= 0.0001,
                "walking again"
            );
        }
    }

    assert!(crawled > 0, "it went under");
    assert!(sim.state.seats[0].pos.x >= 8.0, "and out the far side");
}

#[test]
fn no_body_goes_under_a_ceiling_lower_than_crawl_height() {
    let rules = deck::rules();
    let mut sim = roofed_sim(1, 0.6);
    sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, 0.0), 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
        3 * Ticks::RATE,
    );
    let walker = &sim.state.seats[0];
    assert!(
        (walker.pos.x + rules.body_radius).abs() <= 0.0001,
        "held at the roof's edge"
    );
    assert_eq!(walker.body, PlayerBody::Grounded);
    assert_eq!(
        rules.height_at(&sim.surfaces.borrow(), walker.pos),
        rules.body_height,
        "standing outside it"
    );
}

fn crawls_off_ledges(overhead: fn(&mut ShipLayout, Rect2)) {
    crawls_off_the_ledge(1.0, 0.5, overhead);
    crawls_off_the_ledge(0.2, 0.0, overhead);
}

/// A ledge 2 m over the deck, `wide` along x to 0; 1.3 m over it what starts `before` it hangs on.
fn crawls_off_the_ledge(wide: f64, before: f64, overhead: fn(&mut ShipLayout, Rect2)) {
    let mut layout = deck::layout("flat_deck");
    let ledge = Rect2::new(Vec2::new(-wide, -2.0), Vec2::new(wide, 4.0));
    layout.platforms.push(roof("ledge", ledge, 2.0));
    let from = -wide - before;
    let over = Rect2::new(Vec2::new(from, -3.0), Vec2::new(3.0 - from, 6.0));
    overhead(&mut layout, over);
    let mut sim = sims::sim(1, None, Some(layout));
    let mut furthest = -wide * 0.6;
    sims::place(&mut sim, 0, Vec3::new(furthest, 2.0, 0.0), 0.0);
    let toward_bow = sims::frame(0, Vec2::RIGHT, 0, f64::NAN);
    for _ in 0..2 * Ticks::RATE {
        sims::step_frame(&mut sim, toward_bow, 1);
        let at = sim.state.seats[0].pos;
        assert!(at.x >= furthest - 0.001, "put back at {at:?}");
        furthest = at.x;
    }

    let walker = &sim.state.seats[0];
    assert!(walker.pos.y < 0.01, "on the deck below: {:?}", walker.pos);
}

#[test]
fn a_body_crawling_off_a_ledge_is_not_put_back_by_the_wall_it_is_under() {
    crawls_off_ledges(|layout, area| {
        layout.blockers.push(ShipBlocker {
            shape: BlockerShape::Box,
            area,
            bottom: 3.3,
            top: 5.0,
            ..ShipBlocker::default()
        });
    });
}

#[test]
fn a_body_crawling_off_a_ledge_is_not_put_back_by_the_deck_it_is_under() {
    crawls_off_ledges(|layout, area| {
        let height = 3.3 + layout.deck_thickness;
        layout.platforms.push(roof("over", area, height));
    });
}

#[test]
fn a_crawler_cannot_jump() {
    let rules = deck::rules();
    let mut sim = roofed_sim(2, 1.0);
    sims::place(&mut sim, 0, Vec3::new(2.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-3.0, 0.0, 0.0), 0.0);
    let stamina = sim.state.seats[0].stamina;
    let events = sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::JUMP, f64::NAN),
        Ticks::RATE,
    );
    let crawler = &sim.state.seats[0];
    assert_eq!(crawler.body, PlayerBody::Grounded, "still on the deck");
    assert_eq!(crawler.pos.y, 0.0);
    assert_eq!(crawler.stamina, stamina, "and nothing spent");
    assert!(!crawler.jumped);
    assert!(events.is_empty(), "no take-off, no landing");

    // Out from under the roof, the same press jumps.
    sims::step_frame(&mut sim, idle(0), 1);
    sim.state.seats[1].pos = Vec3::new(-6.0, 0.0, 0.0);
    sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, 0.0), 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::JUMP, f64::NAN),
        1,
    );
    let crawler = &sim.state.seats[0];
    assert_eq!(crawler.body, PlayerBody::Airborne, "standing, it jumps");
    assert!(crawler.stamina < stamina, "for jump_cost");
    assert!((stamina - crawler.stamina - rules.jump_cost).abs() <= 0.0001);
}

#[test]
fn a_crawler_in_a_flooding_crawl_space_swims_and_breathes_in_its_pocket() {
    // Test data: her aft port cabin roofed 1 m up, flooded 0.8 m deep, its air trapped.
    let rules = deck::rules();
    let floor_y = -2.6;
    let roof_y = floor_y + 1.0;
    let water = floor_y + 0.8;
    let mut layout = deck::layout("steamer");
    layout.platforms.push(roof(
        "cabin roof",
        Rect2::new(Vec2::new(-12.9, -4.7), Vec2::new(2.5, 4.0)),
        roof_y,
    ));
    let mut sim = sims::sim(2, None, Some(layout.clone()));
    let waters: IndexMap<&str, Vec<f64>> = IndexMap::from([("aft_cabins", vec![water, 0.5])]);
    bots::hold(&mut sim, &bots::flooded(&layout, 0.5, &waters));
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);

    // Clear of the scuttle in the cabin's floor down to the shaft tunnel (#148).
    sims::place(&mut sim, 0, Vec3::new(-11.5, floor_y, -1.5), 0.0);
    assert_eq!(
        rules.height_at(&sim.surfaces.borrow(), sim.state.seats[0].pos),
        rules.crawl_height,
        "in a crawl space"
    );
    sims::step_ticks(&mut sim, Ticks::RATE);
    let crawler = &sim.state.seats[0];
    assert_eq!(
        crawler.body,
        PlayerBody::Swimming,
        "the water took it off its knees"
    );
    assert!(crawler.pos.y > floor_y + 0.01, "afloat");
    let head = (crawler.pos + (Vec3::UP * rules.head_height_height(rules.crawl_height))).held();
    assert!(head.y < roof_y, "its head under the roof");
    assert!(head.y > water, "over the water");
    assert!(sim.pose().in_pocket(head), "in the trapped air");
    let cold = sim.state.seats[0].cold;
    sims::step_ticks(&mut sim, Ticks::RATE);
    let crawler = &sim.state.seats[0];
    assert!(
        (cold - crawler.cold - rules.pocket_cold_rate).abs() <= 0.0001,
        "at the pocket's rate"
    );
    assert!(
        crawler.pos.y + rules.crawl_height < roof_y + 0.0001,
        "never through the roof"
    );
}

#[test]
fn the_roof_parts_a_crawler_from_those_on_it_and_a_shove_beside_it_lands() {
    // Seat 1 on the roof over crawling seat 0 misses; seat 2, clear of the roof, lands.
    let mut sim = roofed_sim(3, 1.0);
    sims::place(&mut sim, 0, Vec3::new(1.0, 0.0, 0.0), 180.0);
    sims::place(&mut sim, 1, Vec3::new(1.0, 1.0, 0.3), -90.0);
    sims::place(&mut sim, 2, Vec3::new(-0.5, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut sim, 1);
    assert_eq!(
        sim.state.seats[0].pos,
        Vec3::new(1.0, 0.0, 0.0),
        "not pushed by the body over the roof"
    );
    assert_eq!(
        sim.state.seats[1].pos,
        Vec3::new(1.0, 1.0, 0.3).held(),
        "nor it by the crawler"
    );
    sims::step_frame(
        &mut sim,
        sims::frame(1, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    sims::step_frame(&mut sim, idle(1), Ticks::RATE);
    assert!(
        !sim.state.seats[0].is_staggered(),
        "a shove through the roof misses"
    );
    sims::step_frame(
        &mut sim,
        sims::frame(2, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
        1,
    );
    sims::step_frame(&mut sim, idle(2), 5);
    assert!(
        sim.state.seats[0].is_staggered(),
        "a shove from beside the roof lands"
    );
}
