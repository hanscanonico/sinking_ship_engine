//! A room bursting as its cues have it (ADR 0311): a side torn, a deck torn up and what it throws.

use crate::common;
use crate::sinking_common::sim;
use drawing::burst_look;
use drawing::burst_planner::BurstPlanner;
use drawing::burst_sites;
use drawing::fx_cue::{FxCue, Kind};
use drawing::gash_rents::GashRents;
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
fn a_side_strains_without_a_cue_and_is_torn_once_its_water_drawn_as_bodies() {
    let (schedule, mut planner) = made("trawler", "1");
    let burst = first(&schedule, false);
    for tick in burst.warned_at - 1..burst.at {
        let cues = planned(&mut planner, &burst, tick - 1, tick);
        assert!(cues.is_empty(), "whole yet");
    }

    let cues = planned(&mut planner, &burst, burst.at - 1, burst.at);
    assert!(count(&cues, Kind::Rent) >= 1, "torn");
    assert_eq!(count(&cues, Kind::Spray) + count(&cues, Kind::Jet), 0);
    assert_eq!(count(&cues, Kind::Dust), 1);
    assert_eq!(
        count(&cues, Kind::Cloud),
        0,
        "lit as the open sky lights it"
    );
    let shell = burst.opening.centre.z;
    let seen = |cue: &&FxCue| cue.what == Kind::Rent && cue.inside;
    let rent = cues.iter().find(seen).expect("torn as the room sees it");
    let inside = (shell - rent.position.z) * shell.signum();
    assert!(inside > 0.25, "on the plating, {inside} m inside her shell");
    let inward = -burst.opening.centre.z.signum();
    assert!(rent.toward.z * inward > 0.5, "its plate into the room");
    for cue in &cues {
        assert!(cue.position.y.is_finite() && cue.strength.is_finite());
    }

    let after = planned(&mut planner, &burst, burst.at, burst.at + 1);
    assert!(after.is_empty(), "torn once");
}

#[test]
fn a_match_joined_late_finds_it_torn_and_hears_no_burst() {
    let (schedule, mut planner) = made("trawler", "1");
    let burst = first(&schedule, false);
    let late = planned(&mut planner, &burst, burst.at + 30, burst.at + 31);
    assert!(count(&late, Kind::Rent) >= 1, "torn already");
    assert_eq!(count(&late, Kind::Dust), 0);
}

/// Boxes, dots and lumps of dust: its own planks and its blast of mist are drawn instead.
#[test]
fn a_roof_torn_to_the_sky_throws_no_grain_of_the_old_kinds() {
    let (config, schedule) = sim("steamer", "1");
    let mut planner = BurstPlanner::new(Arc::clone(&schedule), &config.ship, ATMOSPHERE);
    let burst = first(&schedule, true);
    assert!(burst.opening.joins.iter().any(|join| join == "sky"));
    let cues = planned(&mut planner, &burst, burst.at - 1, burst.at);
    assert!(count(&cues, Kind::Rent) >= 1, "torn");
    for old in [
        Kind::Planks,
        Kind::Debris,
        Kind::Splinters,
        Kind::Cloud,
        Kind::Spray,
        Kind::Dust,
    ] {
        assert_eq!(count(&cues, old), 0, "{old:?}");
    }
    let looks = burst_look::looks(&schedule, &config.ship);
    let look = looks.iter().find(|look| look.name == burst.opening.name);
    let blast = look.expect("its look").blast();
    assert!(blast.air && blast.toward.y > 0.9, "mist, straight up");
}

#[test]
fn a_deck_tears_upward() {
    let (schedule, mut planner) = made("freighter", "1");
    let burst = first(&schedule, true);
    let strains = planned(&mut planner, &burst, burst.warned_at - 1, burst.warned_at);
    assert_eq!(count(&strains, Kind::Dust), 1, "dust through its seams");
    let cues = planned(&mut planner, &burst, burst.at - 1, burst.at);
    let rent = cues.iter().find(|cue| cue.what == Kind::Rent);
    let rent = rent.expect("her deck torn");
    assert_eq!(rent.toward, Vec3::UP);
    let mut rents = GashRents::new();
    rents.lay(rent);
    let (vertices, _) = rents.torn()[0].tear.mesh().to_mesh();
    let heights: Vec<f32> = vertices.iter().map(|vertex| vertex.pos[1]).collect();
    let least = heights.iter().copied().fold(f32::INFINITY, f32::min);
    let most = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        f64::from(most - least) < rent.radius * 2.0,
        "it lies in the deck, its plate standing {least} to {most}, not across it"
    );
}

#[test]
fn what_flies_off_a_roof_lies_on_a_deck_of_hers_or_is_lost_to_the_sea() {
    let (mut kept, mut lost) = (0, 0);
    for ship in ["steamer", "titanic", "trawler"] {
        let (config, _) = sim(ship, "1");
        let places = burst_look::places(&config.ship);
        for look in places.iter().filter(|look| !look.inside) {
            for shard in look.shards(30.0) {
                let at = shard.w_axis.truncate().as_dvec3();
                let lies = config
                    .ship
                    .platforms
                    .iter()
                    .any(|deck| (deck.height - at.y).abs() < 0.05 && deck.contains(at.x, at.z));
                assert!(lies || at.y < -40.0, "{ship} {}: hangs at {at}", look.name);
                kept += i32::from(lies);
                lost += i32::from(!lies);
            }
        }
    }
    assert!(kept > 40 && lost > 0, "{kept} kept, {lost} lost");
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
