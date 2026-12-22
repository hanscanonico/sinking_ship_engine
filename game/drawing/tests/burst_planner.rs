//! A room bursting as it is drawn (ADR 0311): seams spurt, then a side is torn and the sea is in.

use crate::common;
use crate::sinking_common::sim;
use drawing::burst_planner::{BurstPlanner, STRAIN_TICKS};
use drawing::burst_sites;
use drawing::fx_cue::{FxCue, Kind, What};
use drawing::gash_rents;
use sim::room_burst::RoomBurst;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec3::Vec3;
use std::sync::Arc;

const ATMOSPHERE: f64 = 10.0;

fn made(ship: &str, seed: &str) -> (Arc<SinkSchedule>, BurstPlanner) {
    let (config, schedule) = sim(ship, seed);
    let planner = BurstPlanner::new(Arc::clone(&schedule), &config.ship, ATMOSPHERE);
    (schedule, planner)
}

fn first(schedule: &SinkSchedule, up: bool) -> RoomBurst {
    let mut bursts = schedule.bursts().iter();
    let found = bursts.find(|burst| (burst.opening.facing() == 1) == up);
    found.expect("one of her rooms bursts").clone()
}

/// Of that burst alone: her others may be straining too.
fn planned(planner: &mut BurstPlanner, burst: &RoomBurst, from: i32, tick: i32) -> Vec<FxCue> {
    let mut cues = Vec::new();
    planner.plan(from, tick, &mut cues);
    let reach = burst.opening.size.length() * 0.5 + 3.0;
    cues.retain(|cue| cue.position.distance_to(burst.opening.centre) <= reach);
    cues
}

fn count(cues: &[FxCue], kind: Kind) -> usize {
    cues.iter().filter(|cue| cue.what == kind).count()
}

#[test]
fn a_side_spurts_as_it_strains_then_is_torn_and_the_sea_jets_in() {
    let (schedule, mut planner) = made("trawler", "1");
    let burst = first(&schedule, false);
    let before = planned(
        &mut planner,
        &burst,
        burst.warned_at - 2,
        burst.warned_at - 1,
    );
    assert!(before.is_empty(), "nothing till it strains");

    let mut spurts = Vec::new();
    for tick in burst.warned_at..burst.at {
        let cues = planned(&mut planner, &burst, tick - 1, tick);
        assert_eq!(count(&cues, Kind::Rent), 0, "whole yet");
        spurts.extend(cues.into_iter().filter(|cue| cue.what == Kind::Spurt));
    }
    let beats = (burst.at - burst.warned_at - 1) / STRAIN_TICKS + 1;
    assert_eq!(spurts.len() as i32, beats, "a seam at every beat");
    let rise = |cue: &FxCue| match cue.what {
        What::Spurt { rise } => rise,
        _ => 0.0,
    };
    let (weak, hard) = (&spurts[0], &spurts[spurts.len() - 1]);
    assert!(rise(hard) > rise(weak) * 2.0, "harder as it nears its end");

    let cues = planned(&mut planner, &burst, burst.at - 1, burst.at);
    assert!(count(&cues, Kind::Rent) >= 1, "torn");
    assert_eq!(
        count(&cues, Kind::Spray),
        2,
        "its white water, and the jet's"
    );
    assert_eq!(count(&cues, Kind::Dust), 1);
    assert_eq!(
        count(&cues, Kind::Cloud),
        0,
        "lit as the open sky lights it"
    );
    assert_eq!(count(&cues, Kind::Jet), 1, "and the sea jets in at once");
    let shell = burst.opening.centre.z;
    let seen = |cue: &&FxCue| cue.what == Kind::Rent && cue.inside;
    let rent = cues.iter().find(seen).expect("torn as the room sees it");
    let inside = (shell - rent.position.z) * shell.signum();
    assert!(inside > 0.25, "on the plating, {inside} m inside her shell");
    let spray = cues.iter().find(|cue| cue.what == Kind::Spray).unwrap();
    let inward = -burst.opening.centre.z.signum();
    assert!(spray.toward.z * inward > 0.5, "into the room");
    for cue in &cues {
        assert!(cue.position.y.is_finite() && cue.strength.is_finite());
    }

    let after = planned(&mut planner, &burst, burst.at, burst.at + 1);
    assert_eq!(count(&after, Kind::Rent), 0, "torn once");
    assert_eq!(count(&after, Kind::Spray), 0);
}

#[test]
fn a_match_joined_late_finds_it_torn_and_hears_no_burst() {
    let (schedule, mut planner) = made("trawler", "1");
    let burst = first(&schedule, false);
    let late = planned(&mut planner, &burst, burst.at + 30, burst.at + 31);
    assert!(count(&late, Kind::Rent) >= 1, "torn already");
    assert_eq!(count(&late, Kind::Spray) + count(&late, Kind::Cloud), 0);
}

#[test]
fn a_deck_tears_upward() {
    let (schedule, mut planner) = made("freighter", "1");
    let burst = first(&schedule, true);
    let strains = planned(&mut planner, &burst, burst.warned_at - 1, burst.warned_at);
    assert_eq!(count(&strains, Kind::Dust), 1, "dust through its seams");
    let cues = planned(&mut planner, &burst, burst.at - 1, burst.at);
    let spray = cues.iter().find(|cue| cue.what == Kind::Spray);
    assert!(spray.expect("white water").toward.y > 0.9, "straight up");
    let rent = cues.iter().find(|cue| cue.what == Kind::Rent);
    let rent = rent.expect("her deck torn");
    assert_eq!(rent.toward, Vec3::UP);
    let mesh = gash_rents::shape(
        rent.position,
        rent.end,
        rent.radius,
        rent.toward,
        rent.inside,
    );
    let (vertices, _) = mesh.to_mesh();
    let heights: Vec<f32> = vertices.iter().map(|vertex| vertex.pos[1]).collect();
    let least = heights.iter().copied().fold(f32::INFINITY, f32::min);
    let most = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        f64::from(most - least) < rent.radius,
        "it lies in the deck, {least} to {most}, not across it"
    );
}

/// Laid again by `cargo run --profile play -p drawing --example bursts -- --write`.
#[test]
fn her_data_holds_her_bursts_where_they_are_laid() {
    for ship in [
        "trawler",
        "tug",
        "steamer",
        "barque",
        "ferry",
        "freighter",
        "titanic",
    ] {
        let layout = common::ship(ship);
        let laid = burst_sites::laid_bursts(&layout);
        let structure = layout.structure.as_ref().expect("her structure");
        let openings = structure.openings.iter();
        let held: Vec<&ShipOpening> = openings
            .filter(|opening| opening.kind == OpeningKind::Burst)
            .collect();
        assert!(!laid.is_empty(), "{ship}: nothing of hers bursts");
        assert_eq!(laid.len(), held.len(), "{ship}: bursts laid and held");
        for (laid, held) in laid.iter().zip(held) {
            let same = laid.name == held.name
                && laid.joins == held.joins
                && laid.centre.distance_to(held.centre) < 1e-3
                && (laid.collapse_head - held.collapse_head).abs() < 1e-3
                && (laid.area - held.area).abs() < 1e-3;
            assert!(same, "{ship}: {laid:?} laid, {held:?} held");
        }
    }
}
