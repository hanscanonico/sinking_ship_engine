//! SinkTimelineTests: the baked timeline, pure in (ship, scenario, seed); its compaction, its
//! events each warned before it happens, its bytes read back exactly and its digest moved by any
//! byte. Bakes alone, no match played.

use indexmap::IndexSet;
use std::sync::Arc;

use crate::common::flooding;
use crate::common::sinking as data;
use sim::shared::Shared;
use sim::sinking::sink_timeline::{EventKind, TimelineEnd};
use sim::sinking::{HitMapper, IcebergHit, SeaPhysics, ShipStructure, SinkBake, SinkStepper};
use sim::sinking::{SinkFailures, SinkTimeline};
use sim::{ExactMath, MatchConfig, SeedStreams, SimMath, SinkScenario};

const SEED: i64 = 1701;

/// How far apart, in physics seconds, the compaction is read between the bake's states.
const BETWEEN: f64 = 0.5;

/// The steamer as the sim loads her, her open sea's scenario and the shipped sea.
struct Steamer {
    structure: Arc<ShipStructure>,
    scenario: SinkScenario,
    sea: Arc<SeaPhysics>,
}

impl Steamer {
    fn new() -> Self {
        Steamer {
            structure: Arc::new(flooding::structure("steamer")),
            scenario: data::scenario("steamer_open_sea"),
            sea: Arc::new(data::sea()),
        }
    }

    /// The bake of an explicit hit, under a sea — the shipped physics unless told.
    fn bake(&self, hit: IcebergHit, sea: Option<SeaPhysics>) -> SinkBake {
        let physics = sea.map_or_else(|| Arc::clone(&self.sea), Arc::new);
        let damage = HitMapper::map_explicit(
            &Arc::new(hit),
            &self.structure,
            self.scenario.hit.as_ref().expect("her bands"),
        );
        let stepper = SinkStepper::new(Arc::clone(&self.structure), damage, Arc::clone(&physics));
        SinkBake::new(Shared::new(stepper), physics, self.scenario.bake_cap, None)
    }
}

fn config(seed: i64) -> MatchConfig {
    MatchConfig::from_rules(&Arc::new(data::match_rules("default")), seed, 0, "", None)
}

/// The angle in degrees between two unit quaternions, w x y z.
fn degrees_apart(one: &[f64], other: &[f64]) -> f64 {
    let dot: f64 = (0..4).map(|part| one[part] * other[part]).sum();
    let cos = SimMath::min(dot.abs(), 1.0);
    let half = ExactMath::atan2((1.0 - cos * cos).sqrt(), cos);
    2.0 * half * 180.0 / SimMath::PI
}

fn truth(rotations: &[f64], state: usize) -> Vec<f64> {
    SinkTimeline::quaternion_of(&rotations[state * 9..state * 9 + 9])
}

fn micros(seconds: f64) -> i64 {
    SimMath::round_half_away(seconds * SinkTimeline::PER_SECOND) as i64
}

/// A timeline read at a second of physics, as SinkSchedule reads it between two kept states:
/// the sea, every cell's head, her rotation, and every cell's pocket.
struct Reading {
    sea: f64,
    heads: Vec<f64>,
    quaternion: Vec<f64>,
    pockets: Vec<f64>,
}

impl Reading {
    fn new(timeline: &SinkTimeline, seconds: f64) -> Self {
        let frame = timeline.frame_at(seconds);
        let next = (frame + 1).min(timeline.count() - 1);
        let (f, n) = (frame as usize, next as usize);
        let span = timeline.times[n] - timeline.times[f];
        let weight = if span > 0.0 {
            SimMath::clamp((seconds - timeline.times[f]) / span, 0.0, 1.0)
        } else {
            0.0
        };
        let cells = timeline.cells as usize;
        let mut heads = Vec::with_capacity(cells);
        let mut pockets = Vec::with_capacity(cells);
        for cell in 0..cells {
            let a = timeline.heads[f * cells + cell];
            heads.push(a + (timeline.heads[n * cells + cell] - a) * weight);
            pockets.push(timeline.pocket(frame, next, weight, cell as i32));
        }

        Reading {
            sea: timeline.seas[f] + (timeline.seas[n] - timeline.seas[f]) * weight,
            heads,
            quaternion: timeline.blended(frame, next, weight, 0),
            pockets,
        }
    }
}

#[test]
fn timeline_is_pure_in_ship_scenario_and_seed() {
    let straight = config(SEED)
        .sinking()
        .expect("a sinking")
        .timeline
        .clone()
        .expect("its timeline");

    // Another stream rolled first, and the bake run a few steps a slice: the same bytes.
    SeedStreams::derive(SEED, "match").randi();
    let sliced = config(SEED);
    let mut slices = 0;
    while !sliced.bake_some(7) {
        slices += 1;
    }

    assert!(slices > 10, "baked across many slices");
    let sliced = sliced
        .sinking()
        .expect("a sinking")
        .timeline
        .clone()
        .expect("its timeline");
    assert_eq!(
        sliced.digest(),
        straight.digest(),
        "the same seed, the same"
    );
    assert_eq!(sliced.to_bytes(), straight.to_bytes(), "byte for byte");
    let other = config(SEED + 1).sinking().expect("a sinking");
    assert_ne!(
        other.timeline.as_ref().expect("its timeline").digest(),
        straight.digest(),
        "another seed"
    );
    let mut given = data::scenario("steamer_open_sea");
    given.explicit_hit = Some(Arc::new(data::hit("fast")));
    let mut config = config(SEED);
    config.scenario = Arc::new(given);
    let chosen = config.sinking().expect("a sinking");
    assert_ne!(
        chosen.timeline.as_ref().expect("its timeline").digest(),
        straight.digest(),
        "another scenario"
    );
}

#[test]
fn compaction_stays_within_tolerance() {
    let steamer = Steamer::new();
    let mut bake = steamer.bake(data::hit("steep"), None);
    let timeline = bake.timeline();
    let every = bake.uncompacted();
    assert!(timeline.count() < every.count(), "states dropped");
    assert_eq!(
        every.count() as usize,
        bake.times().len(),
        "the uncompacted keeps them all"
    );
    let turn = steamer.sea.keep_turn_deg + 1e-3;
    let level = steamer.sea.keep_level + 1e-6;
    let air = steamer.sea.keep_air + (1.0 / SinkTimeline::PER_METRE);
    let mut worst_level: f64 = 0.0;
    let mut worst_turn: f64 = 0.0;
    let mut worst_air: f64 = 0.0;
    let mut pockets = 0;
    let times = bake.times().to_vec();
    let seas = bake.seas();
    let heads = bake.heads();
    let baked_pockets = bake.pockets();
    let rotations = bake.rotations();
    let cells = bake.cells() as usize;
    for state in 0..times.len() {
        // At the microsecond the timeline holds it at: a pocket comes or goes on a kept state's
        // very second.
        let at = SimMath::round_half_away(times[state] * SinkTimeline::PER_SECOND)
            / SinkTimeline::PER_SECOND;
        let read = Reading::new(&timeline, at);
        worst_level = SimMath::max(worst_level, (read.sea - seas[state]).abs());
        for cell in 0..cells {
            let off = read.heads[cell] - heads[state * cells + cell];

            // Up her, and in the world, where her height in the sea carries it too.
            worst_level = SimMath::max(
                SimMath::max(worst_level, off.abs()),
                (off - read.sea + seas[state]).abs(),
            );
            let truth = baked_pockets[state * cells + cell];
            let pocket = read.pockets[cell];
            assert_eq!(pocket > 0.0, truth > 0.0, "a pocket where the bake has one");
            worst_air = SimMath::max(worst_air, (pocket - truth).abs());
            pockets += i32::from(truth > 0.0);
        }

        worst_turn = SimMath::max(
            worst_turn,
            degrees_apart(&read.quaternion, &truth(&rotations, state)),
        );
    }

    assert!(
        worst_level <= level,
        "every state's water within keep_level: {worst_level}"
    );
    assert!(
        worst_turn <= turn,
        "every state's attitude within keep_turn_deg: {worst_turn}"
    );
    assert!(pockets > 0, "air trapped on the way");
    assert!(
        worst_air <= air,
        "every pocket's pressure within keep_air: {worst_air}"
    );

    // Between the states too, against the uncompacted read the same way: no step.
    let mut seconds = 0.0;
    let mut between_level: f64 = 0.0;
    let mut between_turn: f64 = 0.0;
    while seconds < timeline.length() {
        let one = Reading::new(&timeline, seconds);
        let other = Reading::new(&every, seconds);
        between_level = SimMath::max(between_level, (one.sea - other.sea).abs());
        for cell in 0..timeline.cells as usize {
            between_level =
                SimMath::max(between_level, (one.heads[cell] - other.heads[cell]).abs());
        }

        between_turn = SimMath::max(
            between_turn,
            degrees_apart(&one.quaternion, &other.quaternion),
        );
        seconds += BETWEEN;
    }

    assert!(
        between_level <= level + (1.0 / SinkTimeline::PER_METRE),
        "water, read between: {between_level}"
    );
    assert!(
        between_turn <= turn,
        "attitude, read between: {between_turn}"
    );
}

#[test]
fn events_keep_their_exact_times() {
    let steamer = Steamer::new();
    let mut bake = steamer.bake(data::hit("steep"), None);
    bake.run(SinkBake::EVERY_STEP);
    let baked: Vec<f64> = bake
        .events()
        .iter()
        .map(|happened| happened.seconds)
        .collect();
    let timeline = SinkTimeline::from_bytes(&bake.timeline().to_bytes()).expect("read back");
    assert_eq!(timeline.events.len(), baked.len(), "every event kept");
    let mut kinds = IndexSet::new();
    for (happened, &seconds) in timeline.events.iter().zip(&baked) {
        kinds.insert(happened.kind);
        assert!(
            (happened.seconds - seconds).abs() <= 0.5 / SinkTimeline::PER_SECOND,
            "{:?} at its second",
            happened.kind
        );

        // A lurch's warning comes before it; a short falls inside its step, never landed on
        // (#112).
        if happened.kind == EventKind::Lurching || happened.kind == EventKind::Shorted {
            continue;
        }

        let frame = timeline.frame_at(happened.seconds);
        assert_eq!(
            timeline.times[frame as usize], happened.seconds,
            "a kept state at its very second"
        );
    }

    for kind in [EventKind::Full, EventKind::Spilling, EventKind::Lurched] {
        assert!(kinds.contains(&kind), "{kind:?} among them");
    }
}

#[test]
fn the_step_lands_on_each_ceiling_it_reaches() {
    // With the failures stage off: a wall's panel giving way just under a ceiling pours in
    // faster than LAND_TRIES guesses close on (SH31).
    let steamer = Steamer::new();
    let mut level = data::sea();
    level.attitude = false;
    level.failures = false;
    let mut bake = steamer.bake(data::hit("fast"), Some(level));
    bake.run(SinkBake::EVERY_STEP);

    // Level, each cell's ceiling stays put: how far its water is from full is read off it — a
    // full cell's head is the push it passes on.
    let cells = bake.cells() as usize;
    let waters = bake.waters();
    let times = bake.times().to_vec();
    let mut full = 0;
    for happened in bake.events() {
        if happened.kind != EventKind::Full {
            continue;
        }

        let cell = steamer.structure.cell_named(&happened.name);
        let state = times
            .iter()
            .position(|&time| time == happened.seconds)
            .expect("its state");
        let room = bake.room(cell, waters[state * cells + cell as usize]);
        let before = bake.room(cell, waters[(state - 1) * cells + cell as usize]);
        assert!(
            before > SinkFailures::REACHED,
            "{}: under it a step before",
            happened.name
        );
        assert!(
            room.abs() <= 1e-2,
            "{}: landed on its ceiling",
            happened.name
        );
        full += 1;
    }

    assert!(full > 2, "cells filled to their ceilings");
}

#[test]
fn every_warning_comes_before_its_event() {
    let steamer = Steamer::new();
    let mut lurches = 0;
    let mut falls = 0;
    let mut timelines = vec![steamer.bake(data::hit("steep"), None).timeline()];
    for seed in 1..13 {
        timelines.push(
            data::match_hit(seed)
                .timeline
                .clone()
                .expect("its timeline"),
        );
    }

    for timeline in &timelines {
        for happened in &timeline.events {
            assert!(
                happened.warned <= happened.seconds,
                "warned no later than it happens"
            );
            if happened.kind == EventKind::FunnelFalling {
                // A funnel's fall, at its creak (SH31): never less than fall_warning ahead.
                falls += 1;
                assert!(
                    happened.warned
                        <= SimMath::max(happened.seconds - steamer.sea.fall_warning, 0.0)
                );
                let creaked = timeline.events.iter().any(|warning| {
                    warning.kind == EventKind::FunnelStraining && warning.seconds == happened.warned
                });
                assert!(creaked, "its creak at its warning's second");
                continue;
            }

            if happened.kind != EventKind::Lurched {
                assert_eq!(
                    happened.warned, happened.seconds,
                    "nothing else is warned of"
                );
                continue;
            }

            lurches += 1;
            if happened.warned > 0.0 {
                // In the whole microseconds the timeline keeps its seconds in: a warning placed
                // exactly lurch_warning ahead is ahead by it, whatever the floats' last bit says
                // of its second less one.
                let ahead = micros(steamer.sea.lurch_warning);
                assert!(
                    micros(happened.warned) <= micros(happened.seconds) - ahead,
                    "a second ahead"
                );
            }

            let told = timeline.events.iter().any(|warning| {
                warning.kind == EventKind::Lurching
                    && warning.seconds == happened.warned
                    && warning.heel_deg == happened.heel_deg
            });
            assert!(told, "a lurch coming at its warning's second");
        }
    }

    assert!(lurches > 0, "lurches among them");
    assert!(falls > 0, "and funnels' falls");
}

#[test]
fn bytes_round_trip_exactly() {
    let steamer = Steamer::new();
    let timeline = config(SEED)
        .sinking()
        .expect("a sinking")
        .timeline
        .clone()
        .expect("its timeline");
    for made in [
        Arc::clone(&timeline),
        steamer.bake(data::hit("steep"), None).timeline(),
    ] {
        let bytes = made.to_bytes();
        let back = SinkTimeline::from_bytes(&bytes).expect("read back");
        assert_eq!(back.to_bytes(), bytes, "the same bytes again");
        assert_eq!(back.digest(), made.digest());
        assert_eq!(back.times, made.times);
        assert_eq!(back.seas, made.seas);
        assert_eq!(back.rotations, made.rotations);
        assert_eq!(back.heads, made.heads);
        assert_eq!(back.origin, made.origin);
        assert_eq!(
            back.passages, made.passages,
            "the openings it keeps flows for"
        );
        assert_eq!(back.flows, made.flows, "the water through each");
        assert_eq!(back.sunk, made.sunk, "her flooding, as the clock paces it");
        assert_eq!(back.end, made.end);
        assert_eq!(
            [
                back.gone_at,
                back.rest,
                f64::from(back.steps),
                back.length()
            ],
            [
                made.gone_at,
                made.rest,
                f64::from(made.steps),
                made.length()
            ]
        );
        assert_eq!(back.events.len(), made.events.len());
        for (one, other) in back.events.iter().zip(&made.events) {
            assert_eq!(one.kind, other.kind);
            assert_eq!(one.name, other.name);
            assert_eq!(
                [one.seconds, one.heel_deg, one.lasts, one.warned],
                [other.seconds, other.heel_deg, other.lasts, other.warned]
            );
        }
    }

    // A page at a time, as a client takes them: out of order, or not as claimed, refused.
    let sections = timeline.sections();
    assert!(sections.len() > 2, "more than one page");
    let mut coming = SinkTimeline::opened(&sections[0]).expect("its header");
    assert_eq!(coming.count(), 0);
    assert_eq!(coming.total(), timeline.count());
    assert!(
        !coming.add_page(&sections[2]),
        "the second page before the first"
    );
    for (page, section) in sections.iter().enumerate().skip(1) {
        assert!(coming.add_page(section), "page {page}");
    }

    assert_eq!(
        coming.sunk, timeline.sunk,
        "paced from the header alone, before any page"
    );
    assert!(coming.is_whole());
    assert_eq!(coming.digest(), timeline.digest());
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the test's own threads, hashing: no match is played"
)]
fn hash_changes_with_any_byte() {
    let steamer = Steamer::new();
    let bytes = steamer.bake(data::hit("fast"), None).timeline().to_bytes();
    let digest = SinkTimeline::digest_of_bytes(&bytes);
    // Each byte flipped and the whole hashed again: the bytes shared out between threads, each
    // flipping its own copy's byte and back (a sum, the same whatever the threads' order).
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let share = bytes.len().div_ceil(threads);
    let same: usize = std::thread::scope(|scope| {
        let (bytes, digest) = (&bytes, &digest);
        let counts: Vec<_> = (0..bytes.len())
            .step_by(share)
            .map(|from| {
                scope.spawn(move || {
                    let mut changed = bytes.clone();
                    let mut same = 0;
                    for index in from..(from + share).min(bytes.len()) {
                        changed[index] ^= 0x01 << (index % 8);
                        same += usize::from(SinkTimeline::digest_of_bytes(&changed) == *digest);
                        changed[index] = bytes[index];
                    }
                    same
                })
            })
            .collect();
        counts
            .into_iter()
            .map(|c| c.join().expect("no panic"))
            .sum()
    });

    assert_eq!(
        same,
        0,
        "every one of {} bytes moves the digest",
        bytes.len()
    );
    let opened = SinkTimeline::from_bytes(&bytes).expect("read back");
    let mut tampered = bytes;
    let at = tampered.len() - 3;
    tampered[at] ^= 0x10;
    assert!(
        SinkTimeline::from_bytes(&tampered).is_none(),
        "a page not as its header claims is refused"
    );
    assert_eq!(opened.digest(), digest);
}

#[test]
fn her_flooding_is_recorded_as_she_takes_it() {
    // The second she first holds each fortieth of the most water she holds by the time she goes
    // — her cells fill on as she goes down, past what sank her: rising, each the first state
    // that holds that much, the last no later than her going.
    let steamer = Steamer::new();
    let mut bake = steamer.bake(data::hit("fast"), None);
    let timeline = bake.timeline();
    assert_eq!(timeline.end, TimelineEnd::Gone, "the fast hit sinks her");
    assert_eq!(timeline.sunk.len() as i32, SinkTimeline::SUNK_STEPS);
    let cells = bake.cells() as usize;
    let waters = bake.waters();
    let times = bake.times().to_vec();
    let gone_at = bake.gone_at();
    let mut held = Vec::new();
    let mut most: f64 = 0.0;
    for (state, &time) in times.iter().enumerate() {
        if time > gone_at {
            break;
        }

        let water: f64 = waters[state * cells..state * cells + cells].iter().sum();
        most = SimMath::max(most, water);
        held.push(most);
    }

    let mut before = 0.0;
    for (step, &at) in timeline.sunk.iter().enumerate() {
        assert!(at >= before, "step {step} rises");
        before = at;
        let state = times
            .iter()
            .position(|&time| (time - at).abs() < 1e-6)
            .unwrap_or_else(|| panic!("step {step} stands on a state of the bake"));
        let share = (step as f64 + 1.0) / f64::from(SinkTimeline::SUNK_STEPS);
        assert!(
            held[state] >= most * share - 1e-6,
            "step {step} holds its share"
        );
        if state > 0 {
            assert!(
                held[state - 1] < most * share - 1e-6,
                "and the state before does not"
            );
        }
    }

    assert!(
        timeline.sunk[SinkTimeline::SUNK_STEPS as usize - 1] <= timeline.gone_at,
        "full as she goes"
    );
}

#[test]
fn its_flows_keep_the_water_each_opening_passed() {
    // Per opening the stepper sweeps, by name, how fast water passed it on average over each
    // kept stretch: over the stretches together, what the bake found passing it in every step,
    // to the hundredth of a m³ a second each stretch is kept to.
    let steamer = Steamer::new();
    let mut bake = steamer.bake(data::hit("fast"), None);
    let timeline = bake.timeline();
    let stepper = SinkStepper::new(
        Arc::clone(&steamer.structure),
        HitMapper::map_explicit(
            &Arc::new(data::hit("fast")),
            &steamer.structure,
            steamer.scenario.hit.as_ref().expect("her bands"),
        ),
        Arc::clone(&steamer.sea),
    );
    assert_eq!(
        timeline.passages,
        stepper.opening_names(),
        "the stepper's openings, in order"
    );
    let count_of = timeline.passages.len();
    assert_eq!(timeline.flows.len(), timeline.count() as usize * count_of);
    let states = bake.times().len();
    let mut poured = 0;
    for passage in 0..count_of {
        let truth: f64 = (0..states)
            .map(|state| bake.passed[state * count_of + passage])
            .sum();
        let mut kept = 0.0;
        for frame in 1..timeline.count() {
            let span = timeline.times[frame as usize] - timeline.times[frame as usize - 1];
            let flow = timeline.flow(frame - 1, frame, passage as i32);
            assert!(flow >= 0.0, "either way, a rate");
            kept += flow * span;
        }

        let slack = (0.5 / SinkTimeline::PER_FLOW * timeline.length()) + 1e-6;
        assert!(
            (kept - truth).abs() <= slack,
            "{}: its water, {kept} against {truth}",
            timeline.passages[passage]
        );
        poured += i32::from(truth > 1.0);
    }

    assert!(poured > 1, "water through more than one opening");
    assert_eq!(timeline.flow(0, 0, 0), 0.0, "none before the first state");
}
