//! FateLineTests and BoatsUselessTests: the results' fate line (MatchTranscript.FateLine) —
//! the ship's name, how her sinking ends and how much of it the match played, all read off the
//! baked sinking (D7) — and a side's boats told useless once by the bake.

use crate::common;

use std::sync::{Arc, OnceLock};

use common::sinking as data;
use sim::shared::Shared;
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::sink_timeline::EventKind;
use sim::sinking::{OutcomeClassifier, SinkBake, SinkStepper};
use sim::{MatchTranscript, SinkSchedule};

const SEED: i64 = 1701;

/// The steamer's sinking on SEED, as her match bakes it: once for the whole binary.
fn steamer() -> Arc<SinkSchedule> {
    static SCHEDULE: OnceLock<Arc<SinkSchedule>> = OnceLock::new();
    Arc::clone(SCHEDULE.get_or_init(|| {
        data::config(
            8,
            Some(data::scenario("steamer_open_sea")),
            SEED,
            Some(data::layout("steamer")),
        )
        .schedule()
    }))
}

#[test]
fn the_line_names_the_ship_her_end_and_the_share_played() {
    let labels = [Outcome::ByTheHead, Outcome::Fast];
    assert_eq!(
        MatchTranscript::fate_told("Steamer", &labels, 0.54),
        "Steamer · down by the head · 54% of her sinking played"
    );
    assert!(MatchTranscript::fate_told("Steamer", &labels, 1.3)
        .ends_with(" · 100% of her sinking played"));
}

#[test]
fn her_end_is_told_by_the_label_that_says_it() {
    let cases = [
        (Outcome::ByTheStern, "down by the stern"),
        (Outcome::OntoHerSide, "over on her side"),
        (Outcome::Afloat, "stays afloat"),
        (Outcome::Aground, "aground"),
        (Outcome::AfloatUpsideDown, "afloat upside down"),
    ];
    for (label, told) in cases {
        assert_eq!(MatchTranscript::founders(&[label, Outcome::Fast]), told);
    }
}

#[test]
fn a_hull_parting_is_told_before_the_way_she_goes() {
    assert_eq!(
        MatchTranscript::founders(&[Outcome::ByTheHead, Outcome::BrokeInTwo]),
        "breaks in two"
    );
    assert_eq!(
        MatchTranscript::founders(&[Outcome::ByTheStern, Outcome::BrokeInThree]),
        "breaks in three"
    );
}

#[test]
fn the_line_reads_the_baked_sinking() {
    let schedule = steamer();
    let timeline = schedule.timeline().expect("her timeline");
    let told = OutcomeClassifier::labels(&timeline);
    let hit = schedule.hit_tick();
    assert_eq!(
        MatchTranscript::fate_line("Steamer", &schedule, hit),
        MatchTranscript::fate_told("Steamer", &told, 0.0),
        "none of it played at the hit"
    );
    let gone = if timeline.is_gone() {
        schedule.gone_tick()
    } else {
        schedule.end_tick()
    };
    assert!(MatchTranscript::fate_line("Steamer", &schedule, gone)
        .ends_with(" · 100% of her sinking played"));
    let midway = (hit + gone) / 2;
    assert!((MatchTranscript::share_played(&schedule, midway) - 0.5).abs() <= 0.001);
    assert_eq!(
        MatchTranscript::fate_line("Steamer", &schedule, midway),
        MatchTranscript::fate_told("Steamer", &told, 0.5),
        "half of it played halfway from the hit to her going"
    );

    // The share is the match's time, not the physics': her paced clock (Q20) has run well past
    // half her physics by then, drawing her end out.
    let physics = schedule.physics_at(midway) / timeline.gone_at;
    assert!(
        physics > 0.6,
        "the physics runs ahead of the match: {physics}"
    );
    assert_eq!(
        MatchTranscript::fate_line("Steamer", &schedule, midway),
        MatchTranscript::fate_line("Steamer", &schedule, midway),
        "the same line every time it is asked"
    );
}

#[test]
fn a_match_without_a_sinking_tells_no_fate() {
    let calm = data::config(2, None, 1, None).schedule();
    assert!(calm.timeline().is_none());
    assert_eq!(MatchTranscript::fate_line("Deck", &calm, 900), "");
    assert_eq!(MatchTranscript::share_played(&calm, 900), 0.0);
}

#[test]
fn a_side_with_two_boats_is_announced_useless_once() {
    // heavy_list with a second boat hung on each side, as the ferry and the Titanic hang
    // several: her high side's boats go useless together, and the timeline says so once.
    let mut structure = common::flooding::structure("steamer");
    let sea = Arc::new(data::sea());
    let scenario = data::scenario("steamer_open_sea");
    for fitting in structure.fittings.clone() {
        if fitting.kind == FittingKind::Lifeboat {
            let mut second = fitting.copy();
            second.name = format!("{}_2", fitting.name);
            structure.fittings.push(second);
        }
    }

    let choice = data::match_hit(data::pinned_seed("heavy_list"));
    let stepper = SinkStepper::new(
        Arc::new(structure),
        Arc::clone(choice.damage.as_ref().expect("its damage")),
        Arc::clone(&sea),
    );
    let timeline = SinkBake::new(Shared::new(stepper), sea, scenario.bake_cap, None).uncompacted();
    let mut sides: Vec<(String, i32)> = Vec::new();
    for told in &timeline.events {
        if told.kind != EventKind::BoatsUseless {
            continue;
        }

        match sides.iter_mut().find(|(side, _)| *side == told.name) {
            Some((_, count)) => *count += 1,
            None => sides.push((told.name.clone(), 1)),
        }
    }

    assert!(!sides.is_empty(), "her high side's boats go useless");
    for (side, count) in sides {
        assert_eq!(count, 1, "her {side} boats announced useless once");
    }
}
