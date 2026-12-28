//! BotFootingTests.

use crate::common;

use std::sync::Arc;

use common::{bots, deck, matches, sims};
use indexmap::IndexMap;
use sim::ai::bot_footing::Margin;
use sim::ai::{BotFooting, BotProfile, WalkGraph};
use sim::sink_scenario::SinkScenario;
use sim::{
    Rect2, SeatRules, SeedStreams, Shared, ShipLayout, ShipPlatform, ShipPose, ShipRailing,
    SinkSchedule, Surfaces, Vec2, Vec3,
};

fn bot() -> BotProfile {
    BotProfile::for_tier(&deck::root(), "normal")
        .unwrap()
        .expect("normal")
}

fn decks(areas: &[(Rect2, f64)]) -> ShipLayout {
    let mut layout = ShipLayout {
        freeboard: 3.0,
        ..ShipLayout::default()
    };
    for &(area, height) in areas {
        layout.platforms.push(ShipPlatform {
            area,
            height,
            ..ShipPlatform::default()
        });
    }

    layout
}

/// A trench 0.5 m wide, with floor beyond it.
fn trenched() -> ShipLayout {
    decks(&[
        (Rect2::from_xywh(-20.0, -3.0, 20.0, 6.0), 0.0),
        (Rect2::from_xywh(0.5, -3.0, 20.0, 6.0), 0.0),
    ])
}

fn welled() -> ShipLayout {
    decks(&[
        (Rect2::from_xywh(-10.0, -5.0, 20.0, 10.0), 0.0),
        (Rect2::from_xywh(-1.0, -1.0, 2.0, 2.0), -4.0),
    ])
}

fn graph_of(layout: ShipLayout) -> (Shared<Surfaces>, Shared<WalkGraph>) {
    let layout = Arc::new(layout);
    let surfaces = Shared::new(deck::surfaces(&layout));
    let graph = Shared::new(WalkGraph::new(
        layout,
        surfaces.clone(),
        Arc::new(deck::rules()),
    ));
    (surfaces, graph)
}

fn footing(surfaces: &Shared<Surfaces>, graph: &Shared<WalkGraph>) -> BotFooting {
    BotFooting::new(
        surfaces.clone(),
        graph.clone(),
        Arc::new(deck::rules()),
        bot().edge_margin_m,
        0.0,
    )
}

fn schedule(scenario: SinkScenario, freeboard: f64) -> SinkSchedule {
    SinkSchedule::new(
        Arc::new(scenario),
        freeboard,
        Some(SeedStreams::derive(1, "sink")),
        None,
        None,
        None,
        Some(deck::root()),
    )
}

fn calm(freeboard: f64) -> Arc<ShipPose> {
    schedule(sims::calm(), freeboard).pose_at(0)
}

/// Uncached: what WalkGraph.FloodedShare must answer.
fn share(graph: &Shared<WalkGraph>, surfaces: &Shared<Surfaces>, pose: &ShipPose) -> f64 {
    let mut flooded = 0.0;
    let mut whole = 0.0;
    let surfaces = surfaces.borrow();
    for platform in 0..surfaces.platform_count() {
        let area = graph.borrow().platform_area(platform);
        whole += area;
        flooded += if surfaces.flooded(platform, pose) {
            area
        } else {
            0.0
        };
    }

    if whole > 0.0 {
        flooded / whole
    } else {
        0.0
    }
}

#[test]
fn the_look_further_out_finds_a_trench_with_floor_beyond_it() {
    let (surfaces, graph) = graph_of(trenched());
    let footing = footing(&surfaces, &graph);
    let pose = calm(3.0);
    let step = deck::rules().step_height;
    let reach = 1.8;
    let by_the_trench = Vec3::new(-0.4, 0.0, 0.0);
    for index in 0..BotFooting::PROBES {
        let direction = BotFooting::probe(index);
        let probe = by_the_trench + (Vec3::new(direction.x, 0.0, direction.y) * reach);
        assert_ne!(
            surfaces.borrow().under(probe, step, Surfaces::NONE),
            Surfaces::NONE,
            "every probe lands on a deck"
        );
    }

    assert!(
        surfaces.borrow().drops(
            by_the_trench,
            by_the_trench + Vec3::new(reach, 0.0, 0.0),
            step
        ),
        "though the walk across drops into the trench"
    );
    assert!(
        footing.danger_within(by_the_trench, &pose, reach),
        "the trench is an edge"
    );
    assert!(
        !footing.danger_within(Vec3::new(-6.0, 0.0, 0.0), &pose, reach),
        "a whole deck has none"
    );
}

/// The share is of her deck area, not of her platforms.
#[test]
fn the_share_flooded_is_of_her_deck_area() {
    let (surfaces, graph) = graph_of(welled());
    let pose = calm(3.0);
    assert!(!surfaces.borrow().flooded(0, &pose), "the deck is dry");
    assert!(surfaces.borrow().flooded(1, &pose), "the well is under");
    let flooded = footing(&surfaces, &graph).flooded_share(&pose);
    assert!((flooded - (4.0 / 204.0)).abs() <= 1e-6, "the well's area");
}

/// Worked out once per pose for every footing; a new pose afresh, never the last one's.
#[test]
fn the_share_flooded_is_worked_out_again_for_a_new_pose() {
    let (surfaces, graph) = graph_of(welled());
    let one = footing(&surfaces, &graph);
    let other = footing(&surfaces, &graph);
    let calm = calm(3.0);
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-9;
    assert!(
        near(one.flooded_share(&calm), share(&graph, &surfaces, &calm)),
        "the loop's"
    );
    assert!(
        near(other.flooded_share(&calm), 4.0 / 204.0),
        "shared, the well's area"
    );
    let sunk = schedule(sims::calm(), -1.0).pose_at(0);
    assert!(surfaces.borrow().flooded(0, &sunk), "the deck is under");
    assert!(
        near(share(&graph, &surfaces, &sunk), 1.0),
        "all of her, by the loop"
    );
    assert!(
        near(one.flooded_share(&sunk), 1.0),
        "worked out again, not the calm's"
    );
    assert!(
        near(other.flooded_share(&calm), 4.0 / 204.0),
        "and again on going back"
    );
}

/// #148.
#[test]
fn a_railing_on_the_next_piece_of_deck_stops_the_walk_to_the_edge() {
    let mut layout = decks(&[
        (Rect2::from_xywh(-10.0, -3.0, 20.0, 3.0), 0.0),
        (Rect2::from_xywh(-10.0, 0.0, 20.0, 2.0), 0.0),
    ]);
    layout.railings = vec![ShipRailing {
        platform: 1,
        from: Vec2::new(-10.0, 2.0),
        to: Vec2::new(10.0, 2.0),
    }];
    let (surfaces, graph) = graph_of(layout);
    let footing = footing(&surfaces, &graph);
    let pose = calm(3.0);
    let inner = Vec3::new(0.0, 0.0, -1.0);
    assert_eq!(
        footing.edge_toward(inner, 0, Vec2::DOWN, 4.0, &pose, false),
        f64::INFINITY,
        "railed"
    );
    assert!(
        footing.edge_toward(inner, 0, Vec2::DOWN, 4.0, &pose, true) < f64::INFINITY,
        "over it"
    );
}

/// Listing past the rules' grip angle but under Sure footing's (#341).
#[test]
fn a_sure_footed_bot_gets_uphill_of_its_target_past_the_brawl_rules_grip() {
    let layout = deck::layout("flat_deck");
    let freeboard = layout.freeboard;
    let (surfaces, graph) = graph_of(layout);
    let rules = Arc::new(deck::rules());
    let heel = (rules.grip_angle_deg + matches::sure_footing().grip_angle_deg) * 0.5;
    let pose = schedule(sims::tilted(0.0, heel), freeboard).pose_at(0);
    assert!(
        (pose.slope_deg() - heel).abs() <= 0.5,
        "listing between the two grip angles"
    );
    let below = Vec3::new(0.0, 0.0, 2.0);
    let target = Vec3::new(0.0, 0.0, 0.0);
    for sure in [false, true] {
        let mut footing = footing(&surfaces, &graph);
        let bonuses = if sure {
            vec![matches::sure_footing()]
        } else {
            Vec::new()
        };
        footing.seat_rules = Arc::new(SeatRules::of(&rules, None, Some(&bonuses)));
        assert_eq!(
            footing.slides(&pose),
            !sure,
            "Sure footing {sure}: the deck pulls it"
        );
        let at = footing.approach(below, target, &pose);
        assert!(
            at.z < target.z,
            "Sure footing {sure}: round to its uphill side first"
        );
    }
}

/// As a body does (#620).
#[test]
fn a_bot_standing_in_water_finds_the_deck_pulling_it() {
    let layout = sims::low_deck(0.4);
    let freeboard = layout.freeboard;
    let (surfaces, graph) = graph_of(layout);
    let rules = deck::rules();
    let heel = rules.grip_angle_deg - 2.0;
    let sinking = sims::scenario_of(&[[0.0, freeboard, 0.0, heel]], 0.0);
    let pose = schedule(sinking, freeboard).pose_at(0);
    let mut footing = footing(&surfaces, &graph);
    let mut wet = Vec3::INF;
    let mut dry = Vec3::INF;
    for step in -25..26 {
        let feet = Vec3::new(0.0, 0.0, step as f64 * 0.1).held();
        let depth = pose.water_height(feet);
        let is_wet = surfaces.borrow().wet(feet, &pose);
        if (depth - 0.1).abs() < 0.05 && is_wet {
            wet = feet;
        } else if !is_wet {
            dry = feet;
        }
    }

    assert_ne!(
        wet,
        Vec3::INF,
        "the sea stands about 0.1 m deep somewhere on her deck"
    );
    assert_ne!(dry, Vec3::INF, "and somewhere it is dry");
    assert!(
        !footing.slides(&pose),
        "before it stands anywhere, by the dry grip"
    );
    let on = surfaces
        .borrow()
        .under(wet, rules.step_height, Surfaces::NONE);
    footing.stand(wet, on, &pose);
    assert!(footing.slides(&pose), "0.1 m deep, the deck pulls it");
    let on = surfaces
        .borrow()
        .under(dry, rules.step_height, Surfaces::NONE);
    footing.stand(dry, on, &pose);
    assert!(!footing.slides(&pose), "dry, it holds");
}

#[test]
fn a_bot_standing_in_water_takes_water_no_deeper_for_no_danger() {
    let layout = sims::low_deck(0.4);
    let freeboard = layout.freeboard;
    let (surfaces, graph) = graph_of(layout);
    let rules = deck::rules();
    let heel = rules.grip_angle_deg - 2.0;
    let sinking = sims::scenario_of(&[[0.0, freeboard, 0.0, heel]], 0.0);
    let pose = Arc::new(schedule(sinking, freeboard).pose_at(0));
    let footing = footing(&surfaces, &graph);
    let (mut wet, mut dry) = (Vec3::INF, Vec3::INF);
    for step in -25..26 {
        let feet = Vec3::new(0.0, 0.0, step as f64 * 0.1).held();
        let is_wet = surfaces.borrow().wet(feet, &pose);
        if is_wet && (pose.water_height(feet) - 0.1).abs() < 0.05 {
            wet = feet;
        } else if !is_wet {
            dry = feet;
        }
    }

    assert_ne!(wet, Vec3::INF, "about 0.1 m deep somewhere on her deck");
    assert_ne!(dry, Vec3::INF, "and dry somewhere");
    let deeper = if pose.above_water(wet + Vec3::new(0.0, 0.0, 0.5)) < pose.above_water(wet) {
        1.0
    } else {
        -1.0
    };
    let danger = |from: Vec3, toward: Vec2| {
        let on = surfaces
            .borrow()
            .under(from, rules.step_height, Surfaces::NONE);
        footing.danger_toward(
            &Margin {
                my_pos: from,
                my_surface: on,
                pose: &pose,
                mark: None,
                stair_ahead: Vec2::ZERO,
                heed_drops: false,
                beyond: 0.0,
            },
            toward,
        )
    };

    assert!(
        !danger(wet, Vec2::new(1.0, 0.0)),
        "along the water's edge it is no deeper: the way stays open"
    );
    assert!(
        danger(wet, Vec2::new(0.0, deeper)),
        "down her slope it deepens by more than Deeper: a danger still"
    );
    let near = Vec3::new(0.0, 0.0, wet.z - deeper * (footing.margin - 0.05)).held();
    assert!(
        !surfaces.borrow().wet(near, &pose),
        "a margin up her slope from there it stands dry"
    );
    assert!(
        !danger(near, Vec2::new(0.0, deeper)),
        "dry, it wades the shallows ahead"
    );
    let shallows = |feet: Vec3| pose.water_height(feet) - feet.y <= WalkGraph::SHALLOW;
    let mut brink = near;
    while shallows(brink + Vec3::new(0.0, 0.0, deeper * footing.margin)) {
        brink.z += deeper * 0.1;
    }
    assert!(
        danger(brink, Vec2::new(0.0, deeper)),
        "deeper than that it is the danger it was"
    );
}

/// Off the barque's stair, 0.11 m under her deck: 0.22 m of water on it read 0.33, over SHALLOW.
#[test]
fn a_deck_awash_is_no_deeper_from_the_stair_under_it() {
    let layout = deck::layout("barque");
    let last_tread = Vec3::new(11.87, -0.11, -2.7);
    let danger = |sea: f64| {
        let below = IndexMap::from([("tween_deck", vec![-2.4])]);
        let pose = bots::flooded(&layout, sea, &below);
        let (surfaces, graph) = graph_of(layout.clone());
        let on = surfaces
            .borrow()
            .under(last_tread, deck::rules().step_height, Surfaces::NONE);
        assert!(surfaces.borrow().is_ramp(on), "it stands on the stair");
        let footing = footing(&surfaces, &graph);
        assert!(pose.above_water(last_tread) > 1.0, "dry in the stairwell");
        footing.danger_toward(
            &Margin {
                my_pos: last_tread,
                my_surface: on,
                pose: &pose,
                mark: None,
                stair_ahead: Vec2::ZERO,
                heed_drops: true,
                beyond: 0.0,
            },
            Vec2::RIGHT,
        )
    };
    assert!(!danger(0.22), "it wades that, from here as from the deck");
    assert!(danger(0.5), "deeper, it is a danger");
}

/// On a roof whose height rounds up, unrounded feet are in the room under it (ADR 0598).
#[test]
fn a_bots_feet_are_in_the_cell_the_sim_has_a_body_in() {
    let mut astray = 0;
    for name in ["barque", "ferry", "steamer", "trawler", "tug", "freighter"] {
        let layout = Arc::new(deck::layout(name));
        let pose = bots::dry(&layout);
        let surfaces = deck::match_surfaces(&layout, &pose);
        for surface in 0..layout.platforms.len() as i32 {
            let middle = layout.platforms[surface as usize].area.get_center();
            let at = Vec3::new(middle.x, 0.0, middle.y);
            let height = surfaces.height_at(surface, at);
            let body = pose.cell_at(at.with_y(height).held());
            let feet = at.with_y(BotFooting::feet_on(&surfaces, surface, at));
            assert_eq!(pose.cell_at(feet), body, "{name}'s platform {surface}");
            astray += i32::from(pose.cell_at(at.with_y(height)) != body);
        }
    }

    assert!(astray > 0, "unrounded, some would be in another");
}
