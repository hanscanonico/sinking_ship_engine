//! BotFloorsTests (Godot test_bot_floors.gd): bots on a ship that turns over (§5b.3, D10, SH32).

use crate::common;

use std::sync::Arc;

use common::bots::bot;
use common::{deck, sims, snapshots};
use indexmap::{IndexMap, IndexSet};
use sim::ai::{BotInputSource, BotProfile, BotView, WalkGraph};
use sim::faces::{Faces, Up};
use sim::match_setup::{MatchSetup, Warm};
use sim::player_state::PlayerBody;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec2i::Vec2i;
use sim::{
    MatchConfig, MatchJump, MatchSim, PropState, ShapeStock, Shared, ShipPose, Surfaces, Ticks,
    Vec3,
};

fn steamer(sinking: SinkScenario, seed: i64) -> Arc<MatchConfig> {
    Arc::new(sims::config(
        4,
        Some(sinking),
        seed,
        Some(deck::layout("steamer")),
    ))
}

#[test]
fn the_walk_graph_is_rebuilt_from_the_floors_of_the_moment() {
    let config = steamer(sims::tilted(0.0, 90.0), 1);
    let floors = BotInputSource::floors_of(&config);
    let deck_graph = floors.borrow_mut().graph(Up::Deck as i32, None);
    let walls = floors.borrow_mut().graph(Up::Port as i32, None);
    assert!(
        !Shared::ptr_eq(&walls, &deck_graph),
        "her side's floors are another graph"
    );
    let again = floors.borrow_mut().graph(Up::Port as i32, None);
    assert!(
        Shared::ptr_eq(&again, &walls),
        "built once a frame, not each asking"
    );
    assert!(
        walls.borrow().zone_count() > 0,
        "her port-facing faces make zones"
    );

    // On the starboard hull wall of her lower deck.
    let feet = (Faces::to_frame(Up::Port as i32) * Vec3::new(-8.0, -1.0, 4.7).held()).held();
    let surfaces = walls.borrow().surfaces();
    let surface = surfaces
        .borrow()
        .under(feet, config.rules.step_height, Surfaces::NONE);
    assert_ne!(surface, Surfaces::NONE, "the wall is a floor");
    assert_ne!(
        walls.borrow().zone_at(feet, surface),
        WalkGraph::NONE,
        "in a zone"
    );
}

#[test]
fn bots_play_on_her_side() {
    let config = steamer(sims::tilted(0.0, 90.0), 3);
    let mut runner = MatchSetup::bots()
        .profile(bot())
        .warm(Warm::Cold)
        .make(&config)
        .runner;
    let mut moved = false;
    for _ in 0..6 * Ticks::RATE {
        runner.step();
        for player in &runner.sim.state.seats {
            moved = moved || player.last_move != Vec2i::ZERO;
        }
    }

    assert_eq!(
        runner.sim.state.up[0],
        Up::Port as i32,
        "the match stands on her port-facing faces"
    );
    assert!(moved, "the bots press on");
    let standing = runner
        .sim
        .state
        .seats
        .iter()
        .filter(|player| player.body == PlayerBody::Grounded)
        .count();
    assert!(standing > 0, "on their feet on her faces");
}

#[test]
fn a_bot_reads_crates_still_aboard_off_her_decks() {
    // Jumped to, her crates stay stowed until the first tick breaks them loose (MatchJump).
    let config = steamer(sims::tilted(0.0, 90.0), 5);
    let tick = config.countdown_ticks + Ticks::RATE;
    let snapshot = MatchJump::snapshot(&config, tick);
    assert_ne!(
        snapshot["up"].as_ints()[0],
        Up::Deck as i32,
        "she lies on a face but her decks"
    );
    let aboard = PropState::from_snapshot(&snapshot, None, None)
        .iter()
        .filter(|crate_| !crate_.is_lost())
        .count();
    assert!(aboard > 0, "her crates still aboard");
    let mut source = BotInputSource::new(0, bot(), Arc::clone(&config), None);
    source.observe(&snapshot, &config.schedule().pose_at(tick));
    let frame = source.next_frame(tick).expect("it decides");
    assert_eq!(frame.seat, 0);
}

#[test]
fn a_bots_frame_has_the_watertight_doors_its_pose_shows() {
    // As the pose they read has it (D10), as in the match's own frame.
    let config = steamer(sims::tilted(0.0, 180.0), 1);
    let floors = BotInputSource::floors_of(&config);
    let sim = MatchSim::create(&config);
    let turn = Faces::to_frame(Up::Keel as i32);
    let step = config.rules.step_height;
    let mut doors = 0;
    for door in &config.ship.structure.as_ref().unwrap().openings {
        if !door.shuts_at_hit {
            continue;
        }

        doors += 1;
        let facing = door.facing();
        let across = Vec3::new(
            if facing == 0 { 0.5 } else { 0.0 },
            if facing == 1 { 0.5 } else { 0.0 },
            if facing == 2 { 0.5 } else { 0.0 },
        );
        let head = Vec3::new(0.0, door.size.y * 0.5, 0.0).held();
        let from = (turn * (door.centre + head - across).held()).held();
        let to = (turn * (door.centre + head + across).held()).held();
        let tall = door.size.y * 0.5;
        let mut counts: IndexSet<i32> = IndexSet::new();

        // [doors_shut, opened, blocked].
        for (shut, opened, blocked) in [(0.0, 0, false), (1.0, 0, true), (1.0, 2, false)] {
            let told = format!("{} shut {shut}, opened {opened}", door.name);
            let mut pose: ShipPose = (*sim.pose()).clone();
            pose.doors_shut.insert(door.name.clone(), shut);
            pose.opened.insert(door.name.clone(), opened);
            let pose = Arc::new(pose);
            let framed = floors.borrow_mut().framed(&pose, Up::Keel as i32);
            let graph = floors.borrow_mut().graph(Up::Keel as i32, Some(&framed));
            let bots = graph.borrow().surfaces();
            assert_eq!(
                bots.borrow().blocked(from, to, tall, step),
                blocked,
                "the bots' frame: {told}"
            );
            let match_frame = sim
                .faces
                .borrow_mut()
                .surfaces(Up::Keel as i32, Some(&framed));
            assert_eq!(
                match_frame.borrow().blocked(from, to, tall, step),
                blocked,
                "the match's: {told}"
            );
            counts.insert(bots.borrow().count());
        }

        assert_eq!(
            counts.len(),
            1,
            "{}: no surface's number moves with its leaf",
            door.name
        );
    }

    assert!(doors > 0, "she has watertight doors");
}

fn seen_with_a_railing_broken(config: &Arc<MatchConfig>) -> Snapshot {
    let mut seen = (*MatchSim::create(config).snapshot()).clone();
    let mut hp = seen["railing_hp"].as_amounts().to_vec();
    hp[0] = 0.0;
    seen.insert("railing_hp".into(), SnapValue::Amounts(Arc::new(hp)));
    seen
}

fn props_of(seen: &Snapshot) -> Arc<Vec<Arc<Snapshot>>> {
    seen["props"].as_records().clone()
}

#[test]
fn bots_work_out_a_snapshots_broken_railings_and_crates_once() {
    // A perceived copy shares the snapshot's arrays (BotView); #88.
    let config = steamer(sims::calm(), 1);
    let floors = BotInputSource::floors_of(&config);
    let seen = seen_with_a_railing_broken(&config);
    let pose = MatchSim::create(&config).pose();
    floors.borrow_mut().honour(Up::Deck as i32, &pose, &seen);
    let facts = floors.borrow_mut().facts_of(&seen);
    assert_eq!(floors.borrow().facts_worked_out(), 1, "worked out once");
    assert_eq!(facts.broken, vec![0], "its broken railing");
    let crates = facts.props.clone();
    assert_eq!(crates.len(), props_of(&seen).len(), "its crates");
    assert!(!crates.is_empty(), "the steamer carries crates");
    let dicts: Vec<Arc<Snapshot>> = crates
        .iter()
        .map(|crate_| crate_.clone().to_dict())
        .collect();

    floors.borrow_mut().honour(Up::Deck as i32, &pose, &seen);
    floors.borrow_mut().honour(Up::Deck as i32, &pose, &seen);
    assert_eq!(
        floors.borrow().facts_worked_out(),
        1,
        "not again for the same snapshot"
    );

    // Shared by every bot: standing the floors on them must not change them.
    let kept = floors.borrow_mut().facts_of(&seen);
    assert_eq!(kept.broken, vec![0], "its broken railings as they were");
    for (index, crate_) in kept.props.iter().enumerate() {
        assert_eq!(
            snapshots::differs(&crate_.clone().to_dict(), &dicts[index]),
            "",
            "crate {index} as it was"
        );
    }

    let again = floors.borrow_mut().facts_of(&seen);
    // C#'s ReferenceEquals of the lists: the facts one working out made.
    assert_eq!(again.made(), facts.made(), "the same broken railings");
    assert_eq!(again.broken, facts.broken, "the same broken railings");
    assert_eq!(again.made(), kept.made(), "the same crates");
}

#[test]
fn another_snapshot_is_worked_out_afresh() {
    let config = steamer(sims::calm(), 1);
    let floors = BotInputSource::floors_of(&config);
    let seen = seen_with_a_railing_broken(&config);
    let facts = floors.borrow_mut().facts_of(&seen);
    let mut later = seen.clone();
    later.insert("tick".into(), SnapValue::Int(seen["tick"].as_i32() + 1));
    let copied: Vec<Arc<Snapshot>> = props_of(&seen)
        .iter()
        .map(|entry| Arc::new((**entry).clone()))
        .collect();
    later.insert("props".into(), SnapValue::Records(Arc::new(copied)));
    later.insert(
        "railing_hp".into(),
        SnapValue::Amounts(Arc::new(seen["railing_hp"].as_amounts().to_vec())),
    );
    assert_ne!(
        floors.borrow_mut().facts_of(&later).made(),
        facts.made(),
        "another tick"
    );
    assert_eq!(floors.borrow().facts_worked_out(), 2);

    // The same tick, another snapshot's arrays: a match restored, or a test's.
    let other = MatchSim::create(&config).snapshot();
    assert_eq!(
        other["tick"].as_i32(),
        seen["tick"].as_i32(),
        "the same tick"
    );
    let fresh = floors.borrow_mut().facts_of(&other);
    assert_eq!(
        floors.borrow().facts_worked_out(),
        3,
        "its own arrays, worked out afresh"
    );
    assert!(fresh.broken.is_empty(), "none of its railings broken");
    let mut rails_only = seen;
    rails_only.insert("railing_hp".into(), other["railing_hp"].clone());
    assert!(
        floors.borrow_mut().facts_of(&rails_only).broken.is_empty(),
        "its own railings"
    );
    assert_eq!(floors.borrow().facts_worked_out(), 4);
}

#[test]
fn a_hard_easy_lobby_works_out_each_snapshot_once() {
    // tools/arena.gd's hard-easy lobby: snapshots 4 and 12 ticks old.
    let tiers: Vec<&str> = (0..8)
        .map(|seat| if seat % 2 == 0 { "hard" } else { "easy" })
        .collect();
    assert_each_snapshot_worked_out_once(&tiers);
}

#[test]
fn a_lobby_of_every_tier_works_out_each_snapshot_once() {
    // 4, 7 and 12 ticks old.
    assert_each_snapshot_worked_out_once(&["hard", "normal", "easy", "hard", "normal", "easy"]);
}

/// Each bot reads the snapshot its reaction delay back.
fn assert_each_snapshot_worked_out_once(tiers: &[&str]) {
    let config = steamer(sims::calm(), 1);
    let floors = BotInputSource::floors_of(&config);
    let mut delays = Vec::new();
    let mut longest = 0;
    for (seat, tier) in tiers.iter().enumerate() {
        let profile = Arc::new(
            BotProfile::for_tier(&deck::root(), tier)
                .unwrap()
                .expect(tier),
        );
        let _unused = BotView::new(seat as i32, Arc::clone(&profile), floors.clone());
        delays.push(profile.reaction_ticks);
        longest = longest.max(profile.reaction_ticks);
    }

    let mut sim = MatchSim::create(&config);
    let mut snapshots = Vec::new();
    for _ in 0..40 {
        snapshots.push(sim.snapshot());
        sims::step_ticks(&mut sim, 1);
    }

    let mut read: IndexSet<i32> = IndexSet::new();
    for now in longest..snapshots.len() as i32 {
        let mut handed: IndexMap<i32, i32> = IndexMap::new();
        for delay in &delays {
            let at = now - delay;
            let facts = floors.borrow_mut().facts_of(&snapshots[at as usize]);
            read.insert(at);
            if let Some(&made) = handed.get(&at) {
                assert_eq!(facts.made(), made, "shared");
            }

            handed.insert(at, facts.made());
        }
    }

    assert_eq!(
        floors.borrow().facts_worked_out(),
        read.len() as i32,
        "once for each snapshot read, not each reading"
    );
}

/// #312.
#[test]
fn bots_filling_no_seat_make_no_floors() {
    let config = steamer(sims::calm(), 1);
    assert!(BotInputSource::fill(&config, &bot(), config.seats).is_empty());
    assert!(
        !config.shapes().has(&ShapeStock::key("deck", 0)),
        "her decks' Surfaces never built"
    );
}

/// ADR 0285: stood as her cargo is, a ware lying on a stair shut the stair to every bot.
#[test]
fn what_a_body_pushes_aside_is_no_wall_to_a_bot_on_a_stair_and_one_on_her_deck() {
    let on_the_stair = Vec3::new(1.4, 2.3 * 1.4 / 2.8, 0.0);
    let on_her_deck = Vec3::new(-3.0, 0.0, 0.0);
    for (at, wall) in [(on_the_stair, false), (on_her_deck, true)] {
        let mut layout = deck::layout("flat_deck");
        layout.ramps.push(sim::ship_ramp::ShipRamp {
            area: sim::rect2::Rect2::from_xywh(0.0, -0.55, 2.8, 1.1),
            axis: sim::ship_ramp::RampAxis::X,
            start_height: 0.0,
            end_height: 2.3,
            ..sim::ship_ramp::ShipRamp::default()
        });
        layout.props.push(sim::ship_prop::ShipProp {
            kinds: Some(Arc::new(sim::prop_kinds::PropKinds::new(
                &common::matches::root(),
            ))),
            kind: sim::ship_layout::ShipLayout::FURNITURE.to_string(),
            pos: at,
            radius: 0.3,
            height: 0.6,
            mass: 30.0,
            grip_angle_deg: 60.0,
            friction: 8.0,
            ..sim::ship_prop::ShipProp::default()
        });
        let mut sim = sims::sim(1, None, Some(layout));
        sims::step_frame(
            &mut sim,
            sims::frame(0, sim::vec2::Vec2::ZERO, 0, f64::NAN),
            5,
        );
        let (config, tick) = (Arc::clone(&sim.config), sim.state.tick);
        let snapshot = sim.snapshot();
        let (_, graph) = common::bots::graph_over(&config.ship);
        let mut floors = sim::ai::BotFloors::new(graph, Arc::clone(&config));
        floors.honour(Up::Deck as i32, &config.schedule().pose_at(tick), &snapshot);
        let body = sim::surfaces::ObstacleBody {
            ship_point: at + Vec3::new(0.35, 0.0, 0.0),
            radius: 0.3,
            body_height: 1.7,
            step: 0.35,
            except_prop: -1,
            crawl_height: f64::INFINITY,
            crawl_reach: -1.0,
            there: true,
        };
        let surfaces = floors.surfaces(0);
        let met = surfaces.borrow().box_contacts(&body, sim::vec2::Vec2::ZERO);
        assert_eq!(
            met.iter().any(|contact| contact.prop == 0),
            wall,
            "at {at:?}"
        );
    }
}
