//! SharedPosesTests: a pose holds what its tick alone makes, whatever was asked before, on the
//! weak hull's breaking match (SimFixtures.breaking).
//!
//! C#'s poses hand on the same flows, doors and failures from one tick to the next by
//! reference; the Rust pose holds its own values (`Vec`, `IndexMap`), so of
//! APoseSharesWhatHoldsTheSameAndMakesAfreshWhatChanged only what the values say is held here.

mod common;

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::Arc;

use common::sinking as data;
use sim::{ShipLayout, ShipPose, SinkSchedule, Ticks};

/// Every tick from just before her hit through her first minute, then every seventh to past
/// her end.
fn walk(schedule: &SinkSchedule) -> Vec<i32> {
    let mut ticks = Vec::new();
    let hit = schedule.hit_tick();
    let mut tick = hit - 2;
    while tick < schedule.end_tick() + Ticks::RATE {
        ticks.push(tick);
        tick += if tick < hit + 60 * Ticks::RATE { 1 } else { 7 };
    }

    ticks
}

/// What a pose holds of what it may share, to the bit and in its order: its flows, what has
/// failed, its doors' shares shut, and its pieces' own.
fn held(pose: &ShipPose) -> String {
    let mut text = String::new();
    for flow in &pose.flows {
        write!(text, "{} ", flow.to_bits() as i64).unwrap();
    }

    text.push('|');
    for (name, failed) in &pose.opened {
        write!(text, "{name}={failed} ").unwrap();
    }

    text.push('|');
    for (name, door) in &pose.doors_shut {
        write!(text, "{name}={} ", door.to_bits() as i64).unwrap();
    }

    // The Rust pose's pieces are those after the first, which is the pose itself.
    for piece in &pose.pieces {
        write!(text, "|piece {}", held(piece)).unwrap();
    }

    text
}

fn weak() -> Arc<ShipLayout> {
    Arc::new(data::weak())
}

#[test]
fn a_pose_holds_what_its_tick_alone_makes_whatever_was_asked_before() {
    // Asked tick by tick and then from her end back, every pose holds the same to the bit as
    // one asked alone of a schedule of its own; and a pose kept from early on — her doors still
    // swinging, nothing failed — still holds what it was handed.
    let layout = weak();
    let forward = data::breaking_schedule(&layout);
    let ticks = walk(&forward);
    let mut told: HashMap<i32, String> = HashMap::new();
    let hit = forward.hit_tick();
    let early = forward.pose_at(hit + Ticks::RATE);
    let early_held = held(&early);
    assert!(!early.doors_shut.is_empty(), "her doors swinging");
    let mut failed_at = -1;
    for &tick in &ticks {
        let pose = forward.pose_at(tick);
        told.insert(tick, held(&pose));
        if failed_at == -1 && !pose.opened.is_empty() {
            failed_at = tick;
        }
    }

    assert!(failed_at > hit, "something of hers gives way");
    assert_eq!(
        held(&early),
        early_held,
        "the early pose kept holds what it was handed"
    );
    let backward = data::breaking_schedule(&layout);
    for &tick in ticks.iter().rev() {
        assert_eq!(
            held(&backward.pose_at(tick)),
            told[&tick],
            "tick {tick} asked from her end back"
        );
    }

    let failed = ticks
        .iter()
        .position(|&tick| tick == failed_at)
        .expect("its tick");
    for tick in [
        ticks[1],
        ticks[2],
        ticks[3],
        ticks[Ticks::RATE as usize],
        ticks[failed - 1],
        failed_at,
        ticks[ticks.len() / 2],
        ticks[ticks.len() - 1],
    ] {
        assert_eq!(
            held(&data::breaking_schedule(&layout).pose_at(tick)),
            told[&tick],
            "tick {tick} asked alone"
        );
    }
}

#[test]
fn a_pose_holds_her_doors_and_failures_as_they_change() {
    // APoseSharesWhatHoldsTheSameAndMakesAfreshWhatChanged, its values: her doors swinging,
    // each tick's differ; once all are shut they stay so to her end; what has failed is kept
    // until more gives way.
    let layout = weak();
    let schedule = data::breaking_schedule(&layout);
    let hit = schedule.hit_tick();
    let swinging = schedule.pose_at(hit + Ticks::RATE);
    let swung = schedule.pose_at(hit + Ticks::RATE + 1);
    assert_ne!(swung.doors_shut, swinging.doors_shut, "her doors swinging");
    let end = schedule.end_tick();
    let shut = schedule.pose_at(end - 1);
    assert!(
        shut.doors_shut.values().all(|&door| door == 1.0),
        "every door shut by her end"
    );
    assert_eq!(schedule.pose_at(end).doors_shut, shut.doors_shut);
    let mut failures = -1;
    let mut failing = None;
    let mut tick = hit;
    while tick < end && failing.is_none() {
        let pose = schedule.pose_at(tick);
        if failures != -1 && pose.opened.len() as i32 > failures {
            failing = Some(pose.clone());
        }

        failures = pose.opened.len() as i32;
        tick += 7;
    }

    assert!(failing.is_some(), "more of her gives way");
    assert_eq!(
        schedule.pose_at(end).opened,
        schedule.pose_at(end + 1).opened,
        "what has failed kept"
    );
}
