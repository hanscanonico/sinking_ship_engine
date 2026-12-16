//! FateLineTests and BoatsUselessTests; the fate line is read off the baked sinking (D7).

use crate::common;

use std::sync::Arc;

use common::sinking as data;
use sim::shared::Shared;
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::sink_timeline::EventKind;
use sim::sinking::{SinkBake, SinkStepper};
use sim::MatchTranscript;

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
fn a_side_with_two_boats_is_announced_useless_once() {
    // A second boat a side, as the ferry and the Titanic hang several.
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
