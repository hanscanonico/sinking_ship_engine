//! BotFloorsTests, from the Godot tests/unit/ai/test_bot_floors.gd: bots on a ship that turns
//! over (§5b.3, D10, SH32): their walk graph is rebuilt from the floors of the frame the match
//! stands in, and they read the snapshot and the pose in it.

use crate::common;

use std::sync::Arc;

use common::bots::bot;
use common::{deck, sims, snapshots};
use indexmap::{IndexMap, IndexSet};
use sim::ai::{BotInputSource, BotProfile, BotView, WalkGraph};
use sim::faces::{Faces, Up};
use sim::player_state::PlayerBody;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec2i::Vec2i;
use sim::{
    MatchConfig, MatchJump, MatchRunner, MatchSim, PropState, ShapeStock, Shared, ShipPose,
    Surfaces, Ticks, Vec3,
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

    // A body on the starboard hull wall of her lower deck is in one of them.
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
    // She lies on her starboard side from the first tick: the bots fall onto her faces turned up
    // and go on reading and pressing in that frame.
    let config = steamer(sims::tilted(0.0, 90.0), 3);
    let mut runner = MatchRunner::new(
        MatchSim::create(&config),
        BotInputSource::fill(&config, &bot(), 0),
    );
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
    // A match jumped to a moment she lies on her side has its crates where they were stowed until
    // its first tick breaks them loose (MatchJump, Hazards): the faces she turns up have no crates,
    // and the bot reading that snapshot thinks on.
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
    // Upside down, each of the steamer's watertight doors stands in the bots' frame as the pose
    // they read has it (D10), as in the match's own: shut, a walk through its doorway is blocked;
    // given way, or not yet shut, it is open — every surface keeping its number.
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

/// A snapshot of a match on the steamer at rest, its railing 0 broken.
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
    // Every bot reading the same delayed snapshot — or a perceived copy of it, sharing its arrays
    // (BotView) — stands the floors on the same railings and crates, worked out once (#88).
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
    floors
        .borrow_mut()
        .honour(Up::Deck as i32, &pose, &seen.clone());
    assert_eq!(
        floors.borrow().facts_worked_out(),
        1,
        "not again for the same snapshot"
    );

    // Shared by every bot, so nothing the floors are stood on changes them.
    let kept = floors.borrow_mut().facts_of(&seen);
    assert_eq!(kept.broken, vec![0], "its broken railings as they were");
    for (index, crate_) in kept.props.iter().enumerate() {
        assert_eq!(
            snapshots::differs(&crate_.clone().to_dict(), &dicts[index]),
            "",
            "crate {index} as it was"
        );
    }

    let again = floors.borrow_mut().facts_of(&seen.clone());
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

    // The same tick, but another snapshot's arrays: a match restored, or a test's.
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
    let mut rails_only = seen.clone();
    rails_only.insert("railing_hp".into(), other["railing_hp"].clone());
    assert!(
        floors.borrow_mut().facts_of(&rails_only).broken.is_empty(),
        "its own railings"
    );
    assert_eq!(floors.borrow().facts_worked_out(), 4);
}

#[test]
fn a_hard_easy_lobby_works_out_each_snapshot_once() {
    // Four hard and four easy bots, alternating, share one BotFloors (tools/arena.gd's hard-easy
    // lobby): each tick, in seat order, they read snapshots 4 and 12 ticks old, and every snapshot
    // any of them reads is worked out once, however long apart its readings fall.
    let tiers: Vec<&str> = (0..8)
        .map(|seat| if seat % 2 == 0 { "hard" } else { "easy" })
        .collect();
    assert_each_snapshot_worked_out_once(&tiers);
}

#[test]
fn a_lobby_of_every_tier_works_out_each_snapshot_once() {
    // Two hard, two normal and two easy bots, read in turn: 4, 7 and 12 ticks old.
    assert_each_snapshot_worked_out_once(&["hard", "normal", "easy", "hard", "normal", "easy"]);
}

/// Bots of some tiers (Data/bots) on one BotFloors read, every tick, the snapshot their reaction
/// delay back: each distinct snapshot is worked out once, and every bot reading it is handed the
/// same facts.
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

/// The sim's own (#312): asked to fill no seat, every seat from the first asked taken already,
/// bots make no floors, nor her decks' Surfaces they would stand on.
#[test]
fn bots_filling_no_seat_make_no_floors() {
    let config = steamer(sims::calm(), 1);
    assert!(BotInputSource::fill(&config, &bot(), config.seats).is_empty());
    assert!(
        !config.shapes().has(&ShapeStock::key("deck", 0)),
        "her decks' Surfaces never built"
    );
}
