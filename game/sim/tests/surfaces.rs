//! The C# `SurfacesTests`, ported from the Godot tests/unit/core/test_surfaces.gd, test for
//! test. Surfaces as the steamer's spatial authority: heights, steps, falls, landings and the
//! wet test, all asked of Surfaces. Where the Godot suite takes a match only for its pose, its
//! schedule or its surfaces and never steps it, the schedule is built here as a match builds it
//! (deck::match_schedule) and the surfaces honour its first pose (deck::match_surfaces).

mod common;

use std::sync::Arc;

use indexmap::IndexMap;

use common::{deck, sims, sinking};
use sim::input_frame::InputFrame;
use sim::player_state::{Cause, PlayerBody};
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_ladder::ShipLadder;
use sim::ship_platform::ShipPlatform;
use sim::ship_railing::ShipRailing;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sim_event::{EventKind, SimEvent};
use sim::sinking::cell_map::CellMap;
use sim::surfaces::Climb;
use sim::{
    Basis, BrawlRules, MatchSim, PropState, Rect2, SeedStreams, ShipLayout, ShipPose, SimMath,
    SimRng, SimText, SinkScenario, SinkSchedule, Surfaces, Ticks, Transform3D, Vec2, Vec3,
};

fn steamer() -> ShipLayout {
    deck::layout("steamer")
}

fn steamer_arc() -> Arc<ShipLayout> {
    Arc::new(steamer())
}

fn platform(platform_name: &str) -> i32 {
    deck::platform_named(&steamer(), platform_name)
}

fn level_at(layout: &ShipLayout, sea: f64) -> SinkScenario {
    sinking::scenario_of(&[[0.0, layout.freeboard + sea, 0.0, 0.0]], 0.0)
}

fn near(value: f64, expected: f64, within: f64) -> bool {
    (value - expected).abs() <= within
}

/// The steamer's ramp whose start end joins one surface and end end joins another, as a
/// surface number.
fn ramp_between(surfaces: &Surfaces, start: i32, end: i32) -> i32 {
    for ramp in 0..steamer().ramps.len() as i32 {
        let surface = surfaces.ramp_surface(ramp);
        let joined = surfaces.joins(surface);
        if joined[0] == start && joined[1] == end {
            return surface;
        }
    }

    Surfaces::NONE
}

#[test]
fn ramp_height_interpolates() {
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);
    assert!(!layout.ramps.is_empty());
    for (ramp_index, ramp) in layout.ramps.iter().enumerate() {
        let surface = surfaces.ramp_surface(ramp_index as i32);
        let start = ramp.end_point(0).held();
        let end = ramp.end_point(1).held();
        for weight in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let point = start.lerp(end, weight).held();
            let expected = SimMath::lerp(ramp.start_height, ramp.end_height, weight);
            assert!(
                near(surfaces.height_at(surface, point), expected, 0.0001),
                "ramp {ramp_index} at {weight}"
            );
        }

        // Halfway up, standing on it, the ramp is what is underfoot.
        let middle = start.lerp(end, 0.5).held();
        let middle = middle.with_y(surfaces.height_at(surface, middle)).held();
        assert_eq!(
            surfaces.under(middle, deck::rules().step_height, Surfaces::NONE),
            surface
        );
    }
}

#[test]
fn step_height_picks_upper_or_lower() {
    let surfaces = deck::surfaces(&steamer_arc());
    let step = deck::rules().step_height;
    let main_deck = platform("main deck");
    let boat_deck = platform("boat deck");

    // A ramp from the main deck up to the boat deck stands on the main deck.
    let ramp = ramp_between(&surfaces, boat_deck, main_deck);
    assert_ne!(ramp, Surfaces::NONE);
    let layout_ramp = steamer().ramps[(ramp - surfaces.platform_count()) as usize].clone();
    let foot = layout_ramp.end_point(1).held();
    let head = layout_ramp.end_point(0).held();
    let rise = head.y - foot.y;
    let low = foot.lerp(head, step * 0.5 / rise).held().with_y(0.0);
    let high = foot.lerp(head, step * 2.0 / rise).held().with_y(0.0);
    let under = |point: Vec3| surfaces.under(point, step, Surfaces::NONE);
    assert_eq!(under(low), ramp, "the ramp within a step above: up onto it");
    assert_eq!(
        under(high),
        main_deck,
        "the ramp out of a step's reach: stay low"
    );
    let high = high.with_y(surfaces.height_at(ramp, high)).held();
    assert_eq!(under(high), ramp, "standing on the ramp: the ramp");

    // Where the boat deck stands over the main deck, the feet decide which.
    let over = Vec3::new(-5.0, 0.0, -2.5);
    assert_eq!(under(over), main_deck);
    let over = over.with_y(surfaces.height_at(boat_deck, over)).held();
    assert_eq!(under(over), boat_deck);
    let over = over.with_y(over.y - (step * 2.0)).held();
    assert_eq!(under(over), Surfaces::NONE, "between the two: falling");
    let over = over.with_y(over.y - (step * 0.5)).held();
    assert_eq!(
        surfaces.landing(over, Surfaces::NONE),
        main_deck,
        "and it lands on the main deck"
    );
}

#[test]
fn stern_down_scenario_floods_the_poop_deck_first() {
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);
    let poop_deck = platform("poop deck");
    let forecastle = platform("forecastle");
    let bow_down = sinking::fixture_scenario("steamer");

    // The shipped scenario with its trim and heel signs flipped: by the stern, the other way
    // over.
    let rows: Vec<[f64; 4]> = bow_down
        .keyframes
        .iter()
        .map(|keyframe| {
            [
                keyframe.at,
                keyframe.sink,
                -keyframe.trim_deg,
                -keyframe.heel_deg,
            ]
        })
        .collect();
    let stern_down = sinking::scenario_of(&rows, bow_down.starts_at);

    // Per scenario: the first platform under, and when each end deck goes under. The lower deck
    // floods first either way (rev 3); which end deck follows is the sign.
    let mut firsts = Vec::new();
    let mut ends: Vec<IndexMap<i32, i32>> = Vec::new();
    let end_decks = [poop_deck, forecastle];
    for scenario in [stern_down, bow_down] {
        let schedule = SinkSchedule::new(
            Arc::new(scenario),
            layout.freeboard,
            Some(SeedStreams::derive(1, "sink")),
            None,
            None,
            None,
            None,
        );
        let mut first = Surfaces::NONE;
        let mut under: IndexMap<i32, i32> = IndexMap::new();
        under.insert(poop_deck, -1);
        under.insert(forecastle, -1);

        // An authored scenario keeps no per-cell water, so a floor under her waterline — the
        // stokehold's (#74) — is under the sea from the start: no deck going under.
        let start = schedule.pose_at(0);
        let already: Vec<bool> = (0..layout.platforms.len() as i32)
            .map(|platform| surfaces.flooded(platform, &start))
            .collect();
        for tick in 0..240 * Ticks::RATE {
            let pose = schedule.pose_at(tick);
            for platform in 0..layout.platforms.len() as i32 {
                if first == Surfaces::NONE
                    && !already[platform as usize]
                    && surfaces.flooded(platform, &pose)
                {
                    first = platform;
                }
            }

            for platform in end_decks {
                if under[&platform] == -1 && surfaces.flooded(platform, &pose) {
                    under.insert(platform, tick);
                }
            }
        }

        firsts.push(first);
        ends.push(under);
    }

    for &first in &firsts {
        assert_ne!(first, Surfaces::NONE);
        assert!(
            layout.platforms[first as usize].height < 0.0,
            "the lower deck goes first"
        );
    }

    assert!(
        ends[0][&poop_deck] < ends[0][&forecastle],
        "stern down: the poop deck before the bow"
    );
    assert!(
        ends[1][&forecastle] < ends[1][&poop_deck],
        "bow down: the forecastle before the stern"
    );
    let stern_first = layout.platforms[firsts[0] as usize].area.get_center().x;
    let bow_first = layout.platforms[firsts[1] as usize].area.get_center().x;
    assert!(
        stern_first < bow_first,
        "and the lower deck floods from the end that goes down"
    );
}

/// A deck 20 × 12 m with walls 0.2 m thick standing on it: one along x = 0 with a doorway 1.1 m
/// wide across z = 0, one along z = 3 from it to x = -6 making a corner, and one along z = -3
/// with a slot 0.6 m wide — narrower than a body.
fn walled_layout() -> ShipLayout {
    let mut layout = ShipLayout {
        freeboard: 3.0,
        ..ShipLayout::default()
    };
    layout.platforms = vec![ShipPlatform {
        area: Rect2::from_xywh(-10.0, -6.0, 20.0, 12.0),
        ..ShipPlatform::default()
    }];
    layout.blockers = [
        Rect2::from_xywh(-0.1, -6.0, 0.2, 5.45),
        Rect2::from_xywh(-0.1, 0.55, 0.2, 5.45),
        Rect2::from_xywh(-6.0, 2.9, 6.1, 0.2),
        Rect2::from_xywh(-6.0, -3.1, 2.7, 0.2),
        Rect2::from_xywh(-2.7, -3.1, 2.6, 0.2),
    ]
    .into_iter()
    .map(|area| ShipBlocker {
        area,
        top: 2.5,
        ..ShipBlocker::default()
    })
    .collect();
    layout.spawns = vec![Vec3::ZERO, Vec3::ZERO, Vec3::ZERO];
    layout
}

#[test]
fn stacked_floors_pick_the_one_underfoot() {
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);
    let step = deck::rules().step_height;

    // Abaft the funnel, to port: a lower-deck cabin, the main deck over it (a deckhouse
    // cabin's floor) and the boat deck over that, one above another.
    let (x, z) = (-6.3, -2.5);
    let heights = [-2.6, 0.0, 2.5];
    let floors = ["lower deck", "main deck", "boat deck"];
    for (index, height) in heights.into_iter().enumerate() {
        let surface = surfaces.under(Vec3::new(x, height, z).held(), step, Surfaces::NONE);
        assert_eq!(
            deck::name_of(&layout, surface),
            floors[index],
            "feet at {height}"
        );
    }

    let between = Vec3::new(x, -1.3, z).held();
    assert_eq!(
        surfaces.under(between, step, Surfaces::NONE),
        Surfaces::NONE,
        "between: falling"
    );
    assert_eq!(
        deck::name_of(&layout, surfaces.landing(between, Surfaces::NONE)),
        "lower deck"
    );
    assert_eq!(
        deck::name_of(
            &layout,
            surfaces.landing(Vec3::new(x, 1.0, z).held(), Surfaces::NONE)
        ),
        "main deck"
    );

    // Three bodies standing one over another stay each on its own floor.
    let mut sim = sims::sim(3, None, Some(steamer()));
    for seat in 0..3 {
        sims::place(&mut sim, seat, Vec3::new(x, heights[seat as usize], z), 0.0);
    }

    let events = sims::step_ticks(&mut sim, Ticks::RATE);
    assert!(events.is_empty(), "nothing happened");
    for seat in 0..3 {
        let body = &sim.state.seats[seat];
        assert_eq!(body.body, PlayerBody::Grounded);
        assert_eq!(
            body.pos,
            Vec3::new(x, heights[seat], z).held(),
            "seat {seat} where it stood"
        );
        assert_eq!(deck::name_of(&layout, body.surface), floors[seat]);
    }
}

#[test]
fn a_floor_under_the_sea_in_a_dry_cell_is_dry() {
    // A dry cell's water stands at its floor: the stokehold's tank top, under the sea outside,
    // is dry before the hit — never wet by its height's last bit (#74).
    let layout = steamer_arc();
    let schedule = deck::match_schedule(
        &layout,
        Some(sinking::scenario("steamer_open_sea")),
        1,
        Some(deck::match_hit(1)),
    );
    let pose = schedule.pose_at(0);
    let surfaces = deck::match_surfaces(&layout, &pose);
    let stokehold = platform("stokehold");
    assert!(
        surfaces.world_height(stokehold, &pose) < 0.0,
        "her tank top under the sea"
    );
    for (platform, deck) in layout.platforms.iter().enumerate() {
        assert!(
            !surfaces.flooded(platform as i32, &pose),
            "{} dry before the hit",
            deck.name
        );
    }
}

/// A room's floor lies in one cell of hers (FloodCell), its area out to its walls' middles,
/// where the cells past them begin: whether water stands anywhere on it (#311) is read in its
/// own cell alone. The steamer's cabin corridor trimmed by the head, its lowest corners forward
/// on the cell past its fore wall: water there leaves the corridor's floor dry; its own cell's
/// water over that corner wets it.
#[test]
fn a_room_s_floor_is_wet_by_its_own_cell_s_water_alone() {
    let layout = steamer_arc();
    let corridor = layout
        .rooms
        .iter()
        .find(|room| room.name == "cabin corridor")
        .expect("the cabin corridor");
    let area = corridor.area;
    let height = corridor.floor_height;
    let middle = Vec3::new(area.get_center().x, height, area.get_center().y).held();
    let fore = Vec3::new(area.end().x, height, area.position.y).held();
    let start = deck::match_pose(&layout, Some(SinkScenario::default()));
    let surfaces = deck::match_surfaces(&layout, &start);
    let trimmed = by_the_head(&start, 2.0);
    let own = trimmed.cell_at(middle);
    let past = trimmed.cell_at(fore);
    assert_ne!(
        past, own,
        "its fore corners lie in the cell past its fore wall"
    );
    assert_ne!(past, CellMap::NONE);
    assert!(
        !surfaces.floor_wet(area, height, &trimmed),
        "dry, every cell dry"
    );
    let next_door = with_level(&trimmed, past, trimmed.world_height(fore) + 1.0);
    assert!(
        surfaces.wet(fore, &next_door),
        "water past its wall over its fore corner"
    );
    assert!(
        !surfaces.floor_wet(area, height, &next_door),
        "its floor dry all the same"
    );
    let own_water = with_level(&trimmed, own, trimmed.world_height(fore) + 0.05);
    assert!(
        surfaces.floor_wet(area, height, &own_water),
        "its own cell's water over it"
    );
}

/// A pose — her cells' — trimmed so many degrees by the head, each cell's water at its floor's
/// lowest corner: dry, as SinkSchedule has an authored pose's cells. Worked out here, as it
/// works them out, because it keeps cells only for a sinking with no keyframes: a trimmed one
/// has the sea in her.
fn by_the_head(pose: &ShipPose, trim_deg: f64) -> ShipPose {
    let mut made = pose.clone();
    made.transform = Transform3D::new(
        Basis::from_axis_angle(Vec3::BACK, -SimMath::deg_to_rad(trim_deg)),
        pose.transform.origin,
    );
    let cells = pose.cells.as_ref().expect("her cells");
    let mut levels = Vec::new();
    for cell in 0..cells.count() {
        let box_ = cells.box_of(cell);
        let mut lowest = f64::INFINITY;
        for corner in [
            box_.position,
            box_.position + Vec3::new(box_.size.x, 0.0, 0.0),
            box_.position + Vec3::new(0.0, 0.0, box_.size.z),
            box_.position + Vec3::new(box_.size.x, 0.0, box_.size.z),
        ] {
            lowest = SimMath::min(lowest, made.world_height(corner.held()));
        }

        levels.push(lowest);
    }

    made.levels = levels;
    made
}

/// A copy of a pose with a cell's water at a world height.
fn with_level(pose: &ShipPose, cell: i32, level: f64) -> ShipPose {
    let mut made = pose.clone();
    made.levels[cell as usize] = level;
    made
}

/// The feet of a swimmer below the steamer's starboard boarding ladder, at its middle.
fn below_the_ladder(ladder: &ShipLadder, pose: &ShipPose, rules: &BrawlRules) -> Vec3 {
    let middle = ((ladder.from + ladder.to).held() * 0.5).held();
    let outboard = ladder.from.y + rules.body_radius + 0.2;
    Vec3::new(
        middle.x,
        pose.water_height(Vec3::new(middle.x, 0.0, outboard).held()) - rules.swim_depth,
        outboard,
    )
    .held()
}

fn climb_out(
    surfaces: &Surfaces,
    feet: Vec3,
    toward: Vec2,
    pose: &ShipPose,
    rules: &BrawlRules,
) -> Option<Climb> {
    surfaces.climb_out(feet, toward, pose, rules, rules.climb_reach)
}

fn nearest_climb(
    surfaces: &Surfaces,
    feet: Vec3,
    pose: &ShipPose,
    rules: &BrawlRules,
    tried: f64,
) -> Option<Climb> {
    surfaces.nearest_climb(feet, pose, rules, 10.0, rules.climb_reach, tried)
}

#[test]
fn a_ladder_climbs_out_of_reach_and_only_where_it_hangs() {
    // At the start the main deck stands 3.4 m out of the sea, past any edge's reach: up the
    // starboard boarding ladder, and nowhere else along that side.
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);
    let rules = deck::rules();
    let pose = deck::match_pose(&layout, Some(sinking::fixture_scenario("steamer")));
    let ladder = &layout.ladders[1];
    let feet = below_the_ladder(ladder, &pose, &rules);
    let climb =
        climb_out(&surfaces, feet, Vec2::new(0.0, -1.0), &pose, &rules).expect("up the ladder");
    assert_eq!(deck::name_of(&layout, climb.surface), "main deck");
    assert_eq!(climb.stand.y, 0.0);
    assert!(
        climb_out(&surfaces, feet, Vec2::new(0.0, 1.0), &pose, &rules).is_none(),
        "facing away"
    );
    let aft = (feet + Vec3::new(-4.0, 0.0, 0.0)).held();
    assert!(
        climb_out(&surfaces, aft, Vec2::new(0.0, -1.0), &pose, &rules).is_none(),
        "away from it"
    );
    let found = nearest_climb(&surfaces, aft, &pose, &rules, 0.0)
        .expect("the ladder is the nearest way out");
    assert!(
        near(found.stand.x, ladder.from.x, 0.0001),
        "its nearer, after end"
    );
}

/// Asked again further out (BotSwim's second Round), only past where it was asked before:
/// short of the ladder the way out is still the ladder; past it, not; and with nothing further
/// to look at, none — nothing nearer is looked at again.
#[test]
fn a_way_out_asked_again_is_looked_for_only_past_where_it_was_asked_before() {
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);
    let rules = deck::rules();
    let pose = deck::match_pose(&layout, Some(sinking::fixture_scenario("steamer")));
    let ladder = &layout.ladders[1];
    let aft = (below_the_ladder(ladder, &pose, &rules) + Vec3::new(-4.0, 0.0, 0.0)).held();
    let found = nearest_climb(&surfaces, aft, &pose, &rules, 0.0).expect("the ladder");
    let again = nearest_climb(&surfaces, aft, &pose, &rules, 1.0)
        .expect("the ladder, four metres off, past a metre");
    assert_eq!(again.stand, found.stand, "the same way out");
    let past = nearest_climb(&surfaces, aft, &pose, &rules, 6.0);
    assert!(
        past.is_none_or(|past| past.stand != found.stand),
        "not the ladder, past six metres"
    );
    assert!(
        nearest_climb(&surfaces, aft, &pose, &rules, 10.0).is_none(),
        "nothing past the reach"
    );
}

#[test]
fn the_ship_is_sunk_only_when_every_surface_is() {
    let surfaces = deck::surfaces(&steamer_arc());
    let schedule = SinkSchedule::new(
        Arc::new(sinking::fixture_scenario("steamer")),
        steamer().freeboard,
        Some(SimRng::default()),
        None,
        None,
        None,
        None,
    );
    let depth = deck::rules().wade_depth;
    assert!(!surfaces.sunk(&schedule.pose_at(0), depth));
    assert!(!surfaces.sunk(&schedule.pose_at(150 * Ticks::RATE), depth));
    assert!(
        surfaces.sunk(&schedule.pose_at(240 * Ticks::RATE), depth),
        "after the plunge"
    );
}

#[test]
fn sunk_passes_over_a_collapsed_platform() {
    // The flat deck 1 m under the sea, and a roof standing 3 m over its middle: the ship is not
    // sunk while the roof stands, and is once it has collapsed.
    let mut layout = deck::layout("flat_deck");
    layout.platforms.push(ShipPlatform {
        name: "roof".to_string(),
        area: Rect2::from_xywh(-1.0, -1.0, 2.0, 2.0),
        height: 3.0,
        ..ShipPlatform::default()
    });
    let layout = Arc::new(layout);
    let mut surfaces = deck::surfaces(&layout);
    let sinking = level_at(&layout, 1.0);
    let mut pose = (*deck::match_pose(&layout, Some(sinking))).clone();
    let depth = deck::rules().wade_depth;
    assert!(
        !surfaces.sunk(&pose, depth),
        "the roof stands out of the sea"
    );
    pose.collapsed = vec!["roof".to_string()];
    let pose = Arc::new(pose);
    surfaces.honour(&pose, None, None, false);
    assert!(surfaces.sunk(&pose, depth), "gone, it is nothing standing");
}

#[test]
fn a_collapsed_deck_takes_its_ladder() {
    // Below the starboard boarding ladder, with the main deck collapsed under the pose: no way
    // up it, and it is nobody's nearest way out.
    let layout = steamer_arc();
    let mut surfaces = deck::surfaces(&layout);
    let rules = deck::rules();
    let mut pose = (*deck::match_pose(&layout, Some(sinking::fixture_scenario("steamer")))).clone();
    let feet = below_the_ladder(&layout.ladders[1], &pose, &rules);
    assert!(
        climb_out(&surfaces, feet, Vec2::new(0.0, -1.0), &pose, &rules).is_some(),
        "up it, standing"
    );
    pose.collapsed = vec!["main deck".to_string()];
    let pose = Arc::new(pose);
    surfaces.honour(&pose, None, None, false);
    assert!(
        climb_out(&surfaces, feet, Vec2::new(0.0, -1.0), &pose, &rules).is_none(),
        "not up it, gone"
    );
    assert!(
        nearest_climb(&surfaces, feet, &pose, &rules, 0.0).is_none(),
        "nor anywhere near"
    );
}

/// Honour keeps the broken spans it is handed, not the caller's list: the same list edited in
/// place between two calls, under the same pose, masks afresh.
#[test]
fn honour_sees_a_broken_list_edited_in_place() {
    let rules = deck::rules();
    let layout = Arc::new(deck::layout("flat_deck"));
    let mut surfaces = deck::surfaces(&layout);
    let pose = deck::match_pose(&layout, None);

    // A little into the flat deck's starboard span aft of the gap, span 2.
    let into = layout.platforms[0].area.end().y - rules.body_radius + 0.1;
    let starboard = Vec3::new(-8.0, 0.0, into).held();
    let contacts = |surfaces: &Surfaces| {
        surfaces
            .rail_contacts(
                starboard,
                rules.body_radius,
                0,
                rules.step_height,
                rules.railing_height,
                None,
                None,
            )
            .len()
    };
    let mut broken: Vec<i32> = Vec::new();
    surfaces.honour(&pose, Some(&broken), None, false);
    assert_eq!(contacts(&surfaces), 1, "it stands");
    broken.push(2);
    surfaces.honour(&pose, Some(&broken), None, false);
    assert_eq!(contacts(&surfaces), 0, "broken");
    broken.clear();
    surfaces.honour(&pose, Some(&broken), None, false);
    assert_eq!(contacts(&surfaces), 1, "whole again");
}

#[test]
fn nobody_climbs_onto_a_round_blocker_top() {
    // The sea 0.4 m under the steamer's funnel top, everything else long under: a swimmer
    // pressing into the funnel finds no way up it.
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);
    let rules = deck::rules();
    let funnel = &layout.blockers[0];
    assert_eq!(funnel.shape, BlockerShape::Cylinder);
    let sea = funnel.top - 0.4;
    let pose = deck::match_pose(&layout, Some(level_at(&layout, sea)));
    let beside =
        (funnel.centre + Vec2::new(0.0, funnel.radius + rules.body_radius + 0.05).held()).held();
    let feet = Vec3::new(beside.x, sea - rules.swim_depth, beside.y).held();
    assert!(
        climb_out(&surfaces, feet, Vec2::new(0.0, -1.0), &pose, &rules).is_none(),
        "not up a funnel"
    );
    assert!(
        nearest_climb(&surfaces, feet, &pose, &rules, 0.0).is_none(),
        "nor is it a way out"
    );
}

#[test]
fn line_of_sight_is_blocked_by_walls_not_by_doorways() {
    let eye = 1.6;
    let walled = deck::surfaces(&Arc::new(walled_layout()));
    let level = deck::match_pose(&deck::layout("flat_deck"), None);

    // Across the wall along x = 0: through its doorway, square or slanting, and not through the
    // wall beside it — from either end.
    let through = [
        Vec3::new(-3.0, eye, 0.0).held(),
        Vec3::new(3.0, eye, 0.0).held(),
    ];
    let slanting = [
        Vec3::new(-3.0, eye, -0.3).held(),
        Vec3::new(3.0, eye, 0.3).held(),
    ];
    let walled_off = [
        Vec3::new(-3.0, eye, -2.0).held(),
        Vec3::new(3.0, eye, -2.0).held(),
    ];
    for pair in [through, slanting] {
        assert!(
            walled.line_of_sight(pair[0], pair[1], &level),
            "{pair:?}: the doorway"
        );
        assert!(
            walled.line_of_sight(pair[1], pair[0], &level),
            "{pair:?}: back"
        );
    }

    assert!(
        !walled.line_of_sight(walled_off[0], walled_off[1], &level),
        "the wall"
    );
    assert!(
        !walled.line_of_sight(walled_off[1], walled_off[0], &level),
        "the wall, back"
    );
    let low_wall = Vec3::new(-1.0, 3.0, -2.0);
    assert!(
        walled.line_of_sight(low_wall, (walled_off[1] + (Vec3::UP * 1.5)).held(), &level),
        "over"
    );

    // A crate between two bodies hides neither, even with their eyes under its lid.
    let rules = deck::rules();
    let crate_ = deck::crate_at(Vec3::ZERO);
    let crated = Arc::new(deck::crated(vec![crate_.clone()], None));
    let mut cargo = deck::surfaces(&crated);
    cargo.honour(
        &level,
        Some(&[]),
        Some(&PropState::from_layout(&crated)),
        false,
    );
    let beside = Vec3::new(crate_.radius, 0.0, 0.0).held();
    assert!(
        !cargo
            .obstacle_contacts(
                beside,
                rules.body_radius,
                rules.body_height,
                rules.step_height,
                Surfaces::NONE,
                f64::INFINITY,
                -1.0,
                false,
                None,
            )
            .is_empty(),
        "the crate stands there"
    );
    let under_lid = crate_.height * 0.5;
    assert!(
        cargo.line_of_sight(
            Vec3::new(-3.0, under_lid, 0.0).held(),
            Vec3::new(3.0, under_lid, 0.0).held(),
            &level
        ),
        "the crate"
    );

    // On the steamer: the main deck hides the lower deck under it, the opening over the forward
    // companionway does not, nor does a deck once it has collapsed.
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);
    let calm = deck::match_pose(&layout, None);
    let on_deck = Vec3::new(8.0, eye, 1.45).held();
    assert!(
        !surfaces.line_of_sight(on_deck, Vec3::new(6.0, -2.6 + eye, 1.45).held(), &calm),
        "a deck"
    );
    assert!(
        surfaces.line_of_sight(on_deck, Vec3::new(12.6, -2.6 + eye, 1.45).held(), &calm),
        "down the stair"
    );
    let in_wheelhouse = Vec3::new(-2.5, 2.5 + eye, 0.0).held();
    let on_bridge = Vec3::new(-2.5, 4.7 + eye, 0.0).held();
    assert!(
        !surfaces.line_of_sight(in_wheelhouse, on_bridge, &calm),
        "the bridge over it"
    );
    let mut gone = (*deck::match_pose(&layout, None)).clone();
    gone.collapsed = vec!["bridge".to_string()];
    assert!(
        surfaces.line_of_sight(in_wheelhouse, on_bridge, &gone),
        "the bridge collapsed"
    );

    // From the poop deck's rail, a swimmer under the side is behind the hull; one well off it
    // is in plain view.
    let at_the_rail = Vec3::new(-17.0, 1.2 + eye, 4.0).held();
    let under_the_side = Vec3::new(-17.0, -layout.freeboard + 0.15, 5.0).held();
    assert!(
        !surfaces.line_of_sight(at_the_rail, under_the_side, &calm),
        "the hull"
    );
    let off_the_side = Vec3::new(-17.0, -layout.freeboard + 0.15, 12.0).held();
    assert!(
        surfaces.line_of_sight(at_the_rail, off_the_side, &calm),
        "the open sea"
    );
}

/// The tug's towing deck at its port forward corner, 0.5 m under the sea's reach: the deck
/// x -11.6..-5.0, z -4..4, railed along z = -4; with a stair, the stair up its side,
/// x -7.8..-5.0, z -3.5..-2.4, and the casing wall at x -5.0 beside its head — the slot between
/// the stair's side and the railing 0.5 m wide, narrower than a body (#790).
fn railed_corner(stair: bool) -> ShipLayout {
    let mut layout = ShipLayout {
        freeboard: 3.0,
        ..ShipLayout::default()
    };
    layout.platforms = vec![ShipPlatform {
        area: Rect2::from_xywh(-11.6, -4.0, 6.6, 8.0),
        ..ShipPlatform::default()
    }];
    layout.railings = vec![ShipRailing {
        from: Vec2::new(-8.1, -4.0).held(),
        to: Vec2::new(-5.0, -4.0),
        ..ShipRailing::default()
    }];
    if stair {
        layout.ramps = vec![ShipRamp {
            area: Rect2::from_xywh(-7.8, -3.5, 2.8, 1.1),
            axis: RampAxis::X,
            end_height: 2.4,
            ..ShipRamp::default()
        }];
        layout.blockers = vec![ShipBlocker {
            area: Rect2::from_xywh(-5.1, -3.6, 0.2, 3.05),
            top: 2.4,
            ..ShipBlocker::default()
        }];
    }

    layout.spawns = vec![Vec3::new(-9.0, 0.0, 0.0)];
    layout
}

#[test]
fn a_climb_along_a_railing_stands_clear_of_it_and_of_a_stair_beside_it() {
    // A swimmer along the deck's railed side, just off its end, pressing along it: the climb
    // would stand it on the railing's line, which holds it 0.4 m in. On open deck it stands
    // where that leaves it; with the stair's side there, in a slot narrower than itself, it
    // finds no way up there rather than being stood inside the stair (#790).
    let rules = deck::rules();
    let sea = -0.5;
    let feet = Vec3::new(-4.25, sea - rules.swim_depth, -4.0).held();
    for stair in [false, true] {
        let corner = Arc::new(railed_corner(stair));
        let surfaces = deck::surfaces(&corner);
        let pose = deck::match_pose(&corner, Some(level_at(&corner, sea)));
        let climb = climb_out(&surfaces, feet, Vec2::new(-1.0, 0.0), &pose, &rules);
        if stair {
            assert!(climb.is_none(), "no way up into the slot");
            continue;
        }

        let climb = climb.expect("up onto the open deck");
        let held = surfaces.rail_contacts(
            climb.stand,
            rules.body_radius,
            climb.surface,
            rules.step_height,
            rules.railing_height,
            None,
            None,
        );
        assert!(held.is_empty(), "stood clear of the railing");
        assert!(
            near(climb.stand.z, -4.0 + rules.body_radius, 0.001),
            "where it holds it"
        );
        let walled = surfaces.obstacle_contacts(
            climb.stand,
            rules.body_radius,
            rules.body_height,
            rules.step_height,
            Surfaces::NONE,
            f64::INFINITY,
            -1.0,
            false,
            None,
        );
        assert!(walled.is_empty(), "clear of anything else");
    }

    // Wherever along the railing's reach it stands, the open deck takes it, the railing's hold
    // met exactly — never turned away by what rounding leaves of it.
    let layout = Arc::new(railed_corner(false));
    let open = deck::surfaces(&layout);
    let calm = deck::match_pose(&layout, Some(level_at(&layout, sea)));
    for side in [-3.97, -3.9, -3.83, -3.7, -3.63] {
        let along = Vec3::new(feet.x, feet.y, side).held();
        let climb = climb_out(&open, along, Vec2::new(-1.0, 0.0), &calm, &rules)
            .unwrap_or_else(|| panic!("climbs at z {side}"));
        assert!(
            near(climb.stand.z, -4.0 + rules.body_radius, 0.001),
            "z {side}"
        );
    }
}

/// How far forward the steamer's deck of a name reaches, over all its pieces: a deck laid round
/// hatches is in pieces (#148).
fn forward_end(platform_name: &str) -> f64 {
    steamer()
        .platforms
        .iter()
        .filter(|platform| platform.name == platform_name)
        .fold(f64::NEG_INFINITY, |end, platform| {
            SimMath::max(end, platform.area.end().x)
        })
}

/// A steamer match held level and unsunk, seat 1 parked out of the way on the poop.
fn steamer_sim() -> MatchSim {
    let mut sim = sims::sim(2, None, Some(steamer()));
    sims::place(&mut sim, 1, Vec3::new(-18.0, 1.2, 0.0), 0.0);
    sim
}

/// Seat 0 starts standing at a point and walks a way until it lands somewhere; returns the
/// events of the walk.
fn walk_off(sim: &mut MatchSim, from: Vec3, direction: Vec2) -> Vec<SimEvent> {
    sims::place(sim, 0, from, 0.0);
    let mut events = Vec::new();
    for _ in 0..3 * Ticks::RATE {
        let stepped = sims::step_frame(sim, sims::frame(0, direction, 0, f64::NAN), 1);
        let landed = !sims::of(&stepped, EventKind::Landed).is_empty();
        events.extend(stepped);
        if landed || sim.state.seats[0].is_out() {
            break;
        }
    }

    events
}

#[test]
fn walking_off_the_boat_deck_lands_on_the_main_deck() {
    let mut sim = steamer_sim();
    let main_deck = platform("main deck");
    let boat_deck = platform("boat deck");

    // Off its open after edge, abaft the funnel.
    let edge = steamer().platforms[boat_deck as usize].area.position.x;
    let events = walk_off(&mut sim, Vec3::new(edge + 0.6, 2.5, -2.0), Vec2::LEFT);
    let fell = sims::of(&events, EventKind::Fell);
    let landed = sims::of(&events, EventKind::Landed);
    assert_eq!(fell.len(), 1, "it fell once");
    assert_eq!(landed.len(), 1, "and landed once");
    assert_eq!(fell[0].seat, 0);
    assert!(landed[0].tick > fell[0].tick);
    assert_eq!(landed[0].surface, main_deck);
    let walker = &sim.state.seats[0];
    assert_eq!(walker.body, PlayerBody::Grounded);
    assert_eq!(walker.surface, main_deck);
    assert_eq!(walker.pos.y, 0.0, "on the main deck's planks");
    assert!(walker.pos.x < edge, "abaft the deckhouse, not inside it");
    assert!(walker.stagger_ticks > 0, "staggered by the drop");
    assert!(!walker.is_out());
}

#[test]
fn landing_stagger_scales_with_the_drop() {
    let per_m = deck::rules().fall_stagger_per_m;
    let layout = steamer();
    let bridge = &layout.platforms[platform("bridge") as usize];
    let boat_deck = &layout.platforms[platform("boat deck") as usize];
    let poop_deck = &layout.platforms[platform("poop deck") as usize];

    // Off the poop deck's open forward edge onto the main deck, clear of its hatches, off the
    // bridge's after edge onto the boat deck, off the boat deck's after edge onto the main deck.
    let starts = [
        Vec3::new(forward_end("poop deck") - 0.6, poop_deck.height, 2.5),
        Vec3::new(
            bridge.area.position.x + 0.6,
            bridge.height,
            bridge.area.end().y - 0.35,
        ),
        Vec3::new(boat_deck.area.position.x + 0.6, boat_deck.height, 2.0),
    ];
    let ways = [Vec2::RIGHT, Vec2::LEFT, Vec2::LEFT];
    let drops = [
        poop_deck.height,
        bridge.height - boat_deck.height,
        boat_deck.height,
    ];
    let mut staggers = Vec::new();
    for index in 0..starts.len() {
        let mut sim = steamer_sim();
        let landed = sims::of(
            &walk_off(&mut sim, starts[index], ways[index]),
            EventKind::Landed,
        );
        assert_eq!(landed.len(), 1, "a fall of {} m lands", drops[index]);
        let expected = Ticks::from_seconds(drops[index] * per_m);
        assert_eq!(
            landed[0].stagger_ticks, expected,
            "a drop of {} m",
            drops[index]
        );
        assert_eq!(sim.state.seats[0].stagger_ticks, expected);
        staggers.push(expected);
    }

    assert!(staggers[0] < staggers[1], "a deeper drop staggers longer");
    assert!(staggers[1] < staggers[2]);
    assert_eq!(
        staggers[2],
        Ticks::from_seconds(0.2),
        "off the boat deck costs 0.2 s (§6)"
    );
}

#[test]
fn a_fall_past_every_surface_reaches_the_sea() {
    let layout = steamer();
    let mut sim = steamer_sim();
    let highest = layout
        .platforms
        .iter()
        .fold(f64::NEG_INFINITY, |most, platform| {
            SimMath::max(most, platform.height)
        });
    let lowest = layout
        .platforms
        .iter()
        .fold(f64::INFINITY, |least, platform| {
            SimMath::min(least, platform.height)
        });

    // Abeam of the bridge, just outboard of the main deck's railing, above every deck.
    let outboard = layout
        .platforms
        .iter()
        .fold(f64::NEG_INFINITY, |most, platform| {
            SimMath::max(most, platform.area.end().y)
        });
    let start = Vec3::new(-2.5, highest + 1.0, outboard + 0.5).held();
    assert_eq!(
        sim.surfaces.borrow().landing(start, Surfaces::NONE),
        Surfaces::NONE,
        "nothing under it at any height"
    );
    sims::place(&mut sim, 0, start, 0.0);
    {
        let faller = &mut sim.state.seats[0];
        faller.body = PlayerBody::Airborne;
        faller.surface = Surfaces::NONE;
        faller.fall_from = start.y;
    }

    let mut events = Vec::new();
    let mut passed_every_deck = false;
    for _ in 0..sims::to_the_cold() {
        events.extend(sims::step_ticks(&mut sim, 1));
        let faller = &sim.state.seats[0];
        passed_every_deck = passed_every_deck || faller.pos.y < lowest;
        if faller.is_out() {
            break;
        }
    }

    let faller = &sim.state.seats[0];
    assert!(passed_every_deck, "it fell past the lowest deck");
    assert_eq!(
        sims::of(&events, EventKind::EnteredWater).len(),
        1,
        "into the sea"
    );
    assert!(faller.is_out(), "where the cold took it");
    assert_eq!(faller.out_cause, Cause::Cold);
    assert!(
        sims::of(&events, EventKind::Landed).is_empty(),
        "it never landed"
    );
}

fn walled_sim(seats: i32) -> MatchSim {
    sims::sim(seats, None, Some(walled_layout()))
}

/// How far a player's circle reaches into the deepest wall of a layout.
fn into_walls(layout: &ShipLayout, pos: Vec3) -> f64 {
    let radius = deck::rules().body_radius;
    let point = Vec2::new(pos.x, pos.z).held();
    let mut deepest: f64 = 0.0;
    for wall in &layout.blockers {
        let nearest = Vec2::new(
            SimMath::clamp(point.x, wall.area.position.x, wall.area.end().x),
            SimMath::clamp(point.y, wall.area.position.y, wall.area.end().y),
        );
        let gap = SimMath::round_to_single(point.distance_to(nearest));
        deepest = SimMath::max(deepest, radius - gap);
    }

    deepest
}

#[test]
fn walls_stop_bodies_and_shoves() {
    let rules = deck::rules();
    let layout = walled_layout();
    let face = -0.1 - rules.body_radius;

    // Slammed square into the wall by a quick shove: it stops at the wall's face — a wall is
    // never vaulted.
    let mut slam = walled_sim(2);
    sims::place(&mut slam, 1, Vec3::new(-2.0, 0.0, 1.8), 0.0);
    sims::place(
        &mut slam,
        0,
        Vec3::new(-2.0 - (rules.body_radius * 2.0) - 0.3, 0.0, 1.8),
        0.0,
    );
    let mut events = Vec::new();
    for tick in 0..2 * Ticks::RATE {
        let buttons = if tick == 0 { InputFrame::SHOVE } else { 0 };
        events.extend(sims::step_frame(
            &mut slam,
            sims::frame(0, Vec2::ZERO, buttons, f64::NAN),
            1,
        ));
    }

    let target = &slam.state.seats[1];
    assert!(sims::of(&events, EventKind::Vaulted).is_empty(), "no vault");
    assert_eq!(target.body, PlayerBody::Grounded);
    assert!(
        near(target.pos.x, face, 0.0001),
        "stopped at the wall's face"
    );
    assert!(near(target.pos.z, 1.8, 0.0001), "on the line it came in on");

    // A shove through the wall never lands; the same shove through the doorway does.
    let mut hit = [false; 2];
    for (lane, z) in [1.8, 0.0].into_iter().enumerate() {
        let mut sim = walled_sim(2);
        sims::place(&mut sim, 0, Vec3::new(-0.6, 0.0, z), 0.0);
        sims::place(&mut sim, 1, Vec3::new(0.6, 0.0, z), 180.0);
        sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, f64::NAN),
            1,
        );
        sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, 0, f64::NAN), 9);
        hit[lane] = sim.state.seats[1].is_staggered();
    }

    assert!(!hit[0], "the wall takes the shove");
    assert!(hit[1], "the doorway does not");

    // Walked into a corner with a second body pressing behind: it comes to rest in the corner,
    // against both walls and in neither, and so does its follower.
    let mut corner = walled_sim(2);
    sims::place(&mut corner, 0, Vec3::new(-2.0, 0.0, 1.5), 0.0);
    sims::place(&mut corner, 1, Vec3::new(-2.8, 0.0, 0.9), 0.0);
    let into_corner = Vec2::new(1.0, 1.0);
    let frames = sims::frames(&[
        sims::frame(0, into_corner, 0, f64::NAN),
        sims::frame(1, into_corner, 0, f64::NAN),
    ]);
    let mut deepest: f64 = 0.0;
    for _ in 0..3 * Ticks::RATE {
        sims::step(&mut corner, Some(&frames), 1);
        for player in &corner.state.seats {
            deepest = SimMath::max(deepest, into_walls(&layout, player.pos));
        }
    }

    let cornered = &corner.state.seats[0];
    assert!(
        near(cornered.pos.x, face, 0.001),
        "against the wall along x"
    );
    assert!(
        near(cornered.pos.z, 2.9 - rules.body_radius, 0.001),
        "against the wall along z"
    );
    assert!(deepest < 0.001, "no body was ever left inside a wall");

    // Shoved at a slot narrower than itself, it never goes through.
    let mut slot = walled_sim(2);
    sims::place(&mut slot, 1, Vec3::new(-3.0, 0.0, -1.6), 0.0);
    sims::place(
        &mut slot,
        0,
        Vec3::new(-3.0, 0.0, -1.6 + (rules.body_radius * 2.0) + 0.3),
        -90.0,
    );
    let mut nearest = f64::INFINITY;
    for tick in 0..2 * Ticks::RATE {
        let buttons = if tick == 0 { InputFrame::SHOVE } else { 0 };
        sims::step_frame(
            &mut slot,
            sims::frame(0, (Vec2::UP * 0.6).held(), buttons, f64::NAN),
            1,
        );
        nearest = SimMath::min(nearest, slot.state.seats[1].pos.z);
    }

    assert!(nearest < -2.5, "the shove sent it into the slot");
    assert!(nearest > -2.9, "it never got past the slot's near side");
}

/// Two shovers landing on one staggered body send it at up to twice the restagger knockback,
/// two-thirds of a metre a tick at 30 Hz: more than a wall's half-thickness and a body's radius
/// together. Whatever its speed and however close it stood, it stops at the wall's face on its
/// own side.
#[test]
fn a_stacked_shove_never_carries_a_body_through_a_wall() {
    let rules = deck::rules();
    let face = -0.1 - rules.body_radius;
    let fastest = rules.knockback * rules.restagger_mult * 2.0;
    for gap in [0.0, 0.05, 0.1, 0.2, 0.3, 0.45] {
        for speed in [rules.knockback, fastest * 0.75, fastest] {
            let mut sim = walled_sim(1);
            sims::place(&mut sim, 0, Vec3::new(face - gap, 0.0, 1.8), 0.0);
            {
                let body = &mut sim.state.seats[0];
                body.vel = Vec3::new(speed, 0.0, 0.0).held();
                body.stagger_ticks = Ticks::from_seconds(rules.stagger);
            }

            sims::step_ticks(&mut sim, Ticks::RATE);
            let body = &sim.state.seats[0];
            let label = format!(
                "{} m off the wall at {} m/s",
                SimText::fixed(gap, 2),
                SimText::fixed(speed, 1)
            );
            assert!(
                near(body.pos.x, face, 0.0001),
                "{label}: stopped at the face"
            );
            assert_eq!(body.body, PlayerBody::Grounded, "{label}");
        }
    }
}

/// A body slammed up a steep stair faster than it can climb — more than a step's rise in one
/// tick — is held on the stair where the rise runs out, never pushed out of the stair's side or
/// head: at the aft companionway's head, that is through the hull's after wall under the main
/// deck. Come up to the head, it goes on over the wall's top onto the deck, flush with it.
#[test]
fn a_body_slammed_up_a_stair_is_held_on_it() {
    let rules = deck::rules();
    let fastest = rules.knockback * rules.restagger_mult * 2.0;
    for speed in [fastest * 0.6, fastest * 0.8, fastest] {
        let mut sim = steamer_sim();
        sims::place(&mut sim, 0, Vec3::new(-11.9, -0.77, 0.15), 0.0);
        assert!(
            sim.surfaces.borrow().is_ramp(sim.state.seats[0].surface),
            "starts on the aft companionway"
        );
        {
            let body = &mut sim.state.seats[0];
            body.vel = Vec3::new(-speed, 0.0, 0.0).held();
            body.stagger_ticks = Ticks::from_seconds(rules.stagger);
        }

        let mut lowest = sim.state.seats[0].pos.y;
        let mut lowest_past_wall = f64::INFINITY;
        for _ in 0..Ticks::RATE {
            sims::step_ticks(&mut sim, 1);
            let pos = sim.state.seats[0].pos;
            lowest = SimMath::min(lowest, pos.y);
            if pos.x < -12.9 {
                lowest_past_wall = SimMath::min(lowest_past_wall, pos.y);
            }
        }

        let label = format!("at {} m/s", SimText::fixed(speed, 1));
        let body = &sim.state.seats[0];
        assert_eq!(body.body, PlayerBody::Grounded, "{label}: still standing");
        assert!(lowest >= -0.77, "{label}: never fell off the stair");
        assert!(
            lowest_past_wall >= 0.0,
            "{label}: never into the hull's after wall"
        );
        assert!(
            sim.surfaces.borrow().is_ramp(body.surface) || body.pos.y == 0.0,
            "{label}: on the stair or the deck at its head"
        );
    }
}

#[test]
fn doorway_passes_one_body_at_a_time() {
    let rules = deck::rules();
    let layout = walled_layout();

    // Two bodies walk abreast at the doorway, one a little ahead: they go through one after the
    // other, and neither is ever pushed into a jamb.
    let mut sim = walled_sim(2);
    sims::place(&mut sim, 0, Vec3::new(-2.6, 0.0, 0.25), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-3.2, 0.0, -0.25), 0.0);
    let mut deepest: f64 = 0.0;
    let mut both_in_it = 0;
    for _ in 0..4 * Ticks::RATE {
        let mut frames = IndexMap::new();
        let mut in_doorway = 0;
        for player in &sim.state.seats {
            let through = player.pos.x > 1.5;
            let way = if through { Vec2::ZERO } else { Vec2::RIGHT };
            frames.insert(player.seat, sims::frame(player.seat, way, 0, f64::NAN));
            if player.pos.x.abs() < rules.body_radius {
                in_doorway += 1;
            }
        }

        if in_doorway > 1 {
            both_in_it += 1;
        }

        sims::step(&mut sim, Some(&frames), 1);
        for player in &sim.state.seats {
            deepest = SimMath::max(deepest, into_walls(&layout, player.pos));
        }
    }

    assert_eq!(both_in_it, 0, "one body in the doorway at a time");
    assert!(deepest < 0.001, "neither was pushed into a jamb");
    for player in &sim.state.seats {
        assert!(player.pos.x > 1.0, "seat {} went through", player.seat);
        assert!(player.pos.z.abs() <= 6.0);
    }
}

#[test]
fn falling_into_a_companionway_lands_on_the_stair() {
    let rules = deck::rules();
    let layout = steamer_arc();
    let surfaces = deck::surfaces(&layout);

    // The aft companionway: a stair rising aft out of the cabin corridor, under an opening in
    // the main deck railed on three sides. A body pinned against the rail across the opening's
    // forward end takes a quick shove aft, goes over the rail, and comes down on the stair
    // below — not on the lower deck, not past it.
    let mut stair = Surfaces::NONE;
    for (ramp, laid) in layout.ramps.iter().enumerate() {
        if laid.area.has_point(Vec2::new(-11.5, 0.0)) {
            stair = surfaces.ramp_surface(ramp as i32);
        }
    }

    assert_ne!(stair, Surfaces::NONE);
    let rail_x = -10.25;
    let mut sim = sims::sim(3, None, Some(steamer()));
    sims::place(&mut sim, 2, Vec3::new(-18.0, 1.2, 0.0), 0.0);
    sims::place(
        &mut sim,
        1,
        Vec3::new(rail_x + rules.body_radius, 0.0, 0.0),
        0.0,
    );
    sims::place(
        &mut sim,
        0,
        Vec3::new(rail_x + (rules.body_radius * 3.0) + 0.3, 0.0, 0.0),
        180.0,
    );
    let mut events = Vec::new();
    for tick in 0..2 * Ticks::RATE {
        let buttons = if tick == 0 { InputFrame::SHOVE } else { 0 };
        events.extend(sims::step_frame(
            &mut sim,
            sims::frame(0, Vec2::ZERO, buttons, f64::NAN),
            1,
        ));
        if !sims::of(&events, EventKind::Landed).is_empty() {
            break;
        }
    }

    assert_eq!(
        sims::of(&events, EventKind::Vaulted).len(),
        1,
        "over the rail"
    );
    let landed = sims::of(&events, EventKind::Landed);
    assert_eq!(landed.len(), 1, "and down");
    assert_eq!(landed[0].seat, 1);
    assert_eq!(landed[0].surface, stair, "on the stair");
    let faller = &sim.state.seats[1];
    assert_eq!(faller.body, PlayerBody::Grounded);
    assert!(near(
        faller.pos.y,
        surfaces.height_at(stair, faller.pos),
        0.0001
    ));
    assert!(faller.pos.y < 0.0, "below the main deck");
    assert!(!faller.is_out());
}

#[test]
fn room_is_wet_when_its_cell_water_is_above_its_floor() {
    // Compartments (D7, SH26): a body standing in a room starts swimming on the tick its cell's
    // water stands wade_depth over its feet; a room whose cell stays dry stays dry, its floor
    // under the sea outside or not. The forward compartments holed: the hold floods, the after
    // cabins behind their shut door do not.
    let layout = steamer();
    let mut sinking = (*sinking::scenario("steamer_open_sea").copy()).clone();
    sinking.explicit_hit = Some(Arc::new(sinking::explicit_hit(
        1, -2.0, 19.0, 1.0, 0.05, 1.5,
    )));
    let mut sim = sims::sim(3, Some(sinking), Some(layout.clone()));
    let rooms = [
        Vec3::new(8.0, -2.6, -2.0).held(),
        Vec3::new(-11.0, -2.6, 4.0).held(),
    ];
    for (seat, room) in rooms.iter().enumerate() {
        sims::place(&mut sim, seat as i32, *room, 0.0);
        assert_ne!(
            layout.room_at(*room, 0.01),
            -1,
            "seat {seat} stands in a room"
        );
    }

    sims::place(&mut sim, 2, Vec3::new(-18.0, 1.2, 0.0), 0.0);
    let wade = sim.config.rules.wade_depth;
    let until = sim.schedule.end_tick();
    let mut hold_wet = -1;
    let mut cabin_under_the_sea = -1;
    for tick in (0..until).step_by(3) {
        let pose = sim.schedule.pose_at(tick);
        if hold_wet == -1 && pose.water_height(rooms[0]) - rooms[0].y >= wade {
            hold_wet = tick;
        }

        if cabin_under_the_sea == -1 && pose.world_height(rooms[1]) < -wade {
            cabin_under_the_sea = tick;
        }
    }

    assert!(hold_wet > 0, "the hold's water rises over its floor");
    assert!(
        cabin_under_the_sea > 0,
        "the after cabins' floor goes under the sea outside"
    );

    // She trims as she floods (SH27): bodies slide, and the cabins' floor dips under the sea
    // outside and may rise again — each judged where it stands on its tick.
    let mut swam: IndexMap<i32, i32> = IndexMap::new();
    let mut dry_under_the_sea = false;
    while sim.state.tick < hold_wet.max(cabin_under_the_sea) + Ticks::RATE && !sim.is_over() {
        for event in sims::of(&sims::step_ticks(&mut sim, 1), EventKind::EnteredWater) {
            swam.insert(event.seat, event.tick);
            if event.seat == 0 {
                let feet = sim.state.seats[0].pos;
                assert!(
                    sim.pose().water_height(feet) - feet.y >= wade - 0.05,
                    "seat 0 swam as its cell's water rose over its feet"
                );
            }
        }

        let cabin = sim.state.seats[1].pos;
        let pose = sim.pose();
        if pose.world_height(cabin) < -wade && !sim.surfaces.borrow().wet(cabin, &pose) {
            dry_under_the_sea = true;
        }
    }

    assert!(swam.contains_key(&0), "seat 0 swam in the flooding hold");
    assert!(!swam.contains_key(&1), "seat 1 stands dry in its cell");
    assert!(
        dry_under_the_sea,
        "while its floor stood under the sea outside"
    );
}
