//! OutcomeClassifierTests, whole: outcomes are labels read off a finished timeline (§5b.4) —
//! every label from a timeline made by hand, her leans at a few seconds, how it ends and the
//! events it carries, so each is the classifier's reading alone, no physics behind it.

use std::sync::Arc;

use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::sink_timeline::{Event, EventKind, TimelineEnd};
use sim::sinking::{OutcomeClassifier, SinkTimeline};
use sim::SimMath;

/// A timeline by hand: rows of [seconds, trim_deg, heel_deg], ending as end — gone at the
/// last row's second, when Gone — carrying events. Her turn at a row is the Godot test's
/// Basis(BACK, -trim) * Basis(RIGHT, heel), written out row by row. (Its sines are SimMath's,
/// where the C# test's are `Math`'s: held to the labels, never to bits.)
fn timeline(rows: &[[f64; 3]], end: TimelineEnd, events: Vec<Event>) -> Arc<SinkTimeline> {
    let mut made = SinkTimeline::default();
    for row in rows {
        made.times.push(row[0]);
        made.seas.push(0.0);
        let trim = -row[1] * std::f64::consts::PI / 180.0;
        let heel = row[2] * std::f64::consts::PI / 180.0;
        let (st, ct) = (SimMath::sin(trim), SimMath::cos(trim));
        let (sh, ch) = (SimMath::sin(heel), SimMath::cos(heel));

        // About z by trim: rows (ct, -st, 0), (st, ct, 0), (0, 0, 1); about x by heel: rows
        // (1, 0, 0), (0, ch, -sh), (0, sh, ch). Their product, row-major.
        made.rotations
            .extend([ct, -st * ch, st * sh, st, ct * ch, -ct * sh, 0.0, sh, ch]);
    }

    made.end = end;
    made.events = events;
    if end == TimelineEnd::Gone {
        made.gone_at = rows[rows.len() - 1][0];
    }

    Arc::new(made)
}

fn labels(rows: &[[f64; 3]], end: TimelineEnd) -> Vec<Outcome> {
    OutcomeClassifier::labels(&timeline(rows, end, Vec::new()))
}

#[test]
fn leans_are_read_as_the_schedule_reads_them() {
    let made = timeline(&[[0.0, 12.0, -7.0]], TimelineEnd::Afloat, Vec::new());
    let leans = OutcomeClassifier::leans_at(&made, 0);
    assert!((leans[0] - 12.0).abs() <= 1e-4, "trim, bow down");
    assert!((leans[1] + 7.0).abs() <= 1e-4, "heel, port down");
}

#[test]
fn a_hull_still_afloat_survives() {
    assert_eq!(
        labels(&[[0.0, 0.0, 0.0], [900.0, 1.0, 4.0]], TimelineEnd::Afloat),
        vec![Outcome::Afloat]
    );
    assert_eq!(
        labels(&[[0.0, 0.0, 0.0], [19800.0, 3.0, 2.0]], TimelineEnd::Capped),
        vec![Outcome::Afloat],
        "afloat at the cap"
    );
}

#[test]
fn she_founders_by_the_end_she_goes_with() {
    assert_eq!(
        labels(&[[0.0, 0.0, 0.0], [900.0, 31.0, 5.0]], TimelineEnd::Gone),
        vec![Outcome::ByTheHead, Outcome::Fast]
    );
    assert_eq!(
        labels(&[[0.0, 0.0, 0.0], [5000.0, -42.0, -3.0]], TimelineEnd::Gone),
        vec![Outcome::ByTheStern],
        "and slow"
    );
    assert_eq!(
        labels(
            &[[0.0, 0.0, 0.0], [2950.0, 2.0, 5.0], [3000.0, 8.0, 64.0]],
            TimelineEnd::Gone
        ),
        vec![Outcome::OntoHerSide]
    );
}

#[test]
fn a_fast_sinking_is_gone_within_twenty_minutes() {
    assert!(
        labels(&[[0.0, 0.0, 0.0], [1200.0, 20.0, 0.0]], TimelineEnd::Gone).contains(&Outcome::Fast),
        "at 20 min"
    );
    assert!(
        !labels(&[[0.0, 0.0, 0.0], [1201.0, 20.0, 0.0]], TimelineEnd::Gone)
            .contains(&Outcome::Fast),
        "a second past it"
    );
}

#[test]
fn rolling_past_her_beam_ends_capsizes_her() {
    let rows = [
        [0.0, 0.0, 0.0],
        [290.0, 0.0, 2.0],
        [300.0, 2.0, 60.0],
        [330.0, 4.0, 130.0],
        [400.0, 5.0, 170.0],
    ];
    assert_eq!(
        labels(&rows, TimelineEnd::Gone),
        vec![Outcome::OntoHerSide, Outcome::Capsized, Outcome::Fast]
    );

    // Capped floating bottom up: held up by the air she trapped, still leaking (§5b.1) — not
    // a survival a match keeps, but its own label.
    assert_eq!(
        labels(
            &[[0.0, 0.0, 0.0], [300.0, 0.0, -150.0]],
            TimelineEnd::Capped
        ),
        vec![Outcome::Capsized, Outcome::AfloatUpsideDown],
        "upside down"
    );
}

#[test]
fn a_heavy_list_lasts_five_minutes_afloat() {
    // 0 → 20° over 100 s, held, back to 0 over 100 s: listed 15° or more from 75 s to 525 s.
    let longer = [
        [0.0, 0.0, 0.0],
        [100.0, 0.0, -20.0],
        [500.0, 0.0, -20.0],
        [600.0, 0.0, 0.0],
        [5000.0, 25.0, 0.0],
    ];
    assert_eq!(
        labels(&longer, TimelineEnd::Gone),
        vec![Outcome::ByTheHead, Outcome::HeavyList]
    );
    let shorter = [
        [0.0, 0.0, 0.0],
        [100.0, 0.0, 20.0],
        [300.0, 0.0, 20.0],
        [400.0, 0.0, 0.0],
        [5000.0, 25.0, 0.0],
    ];
    assert_eq!(
        labels(&shorter, TimelineEnd::Gone),
        vec![Outcome::ByTheHead],
        "250 s listed is no heavy list"
    );

    // Listed only as she goes: not afloat.
    let going = [[0.0, 0.0, 0.0], [1000.0, 0.0, 2.0], [1400.0, 10.0, 20.0]];
    assert!(
        !labels(&going, TimelineEnd::Gone).contains(&Outcome::HeavyList),
        "a list she goes with is no heavy list afloat"
    );
}

#[test]
fn a_sides_boats_are_useless_as_the_timeline_says() {
    let events = vec![
        Event::new(400.0, EventKind::BoatsUseless, "port", 0.0, 0.0),
        Event::new(900.0, EventKind::BoatsUseless, "starboard", 0.0, 0.0),
    ];
    let rows = [[0.0, 0.0, 0.0], [900.0, 0.0, 18.0], [1500.0, 30.0, 18.0]];
    let found = OutcomeClassifier::labels(&timeline(&rows, TimelineEnd::Gone, events));
    assert_eq!(
        found,
        vec![
            Outcome::ByTheHead,
            Outcome::HeavyList,
            Outcome::PortBoatsUseless,
            Outcome::StarboardBoatsUseless
        ]
    );
    assert_eq!(
        OutcomeClassifier::told(&found),
        "founders by the head · heavy list · port boats useless · starboard boats useless"
    );
}

#[test]
fn a_hull_stood_on_end_has_no_list() {
    // On end by the head, she turns about her length as she goes: no capsize, no list.
    let rows = [
        [0.0, 0.0, 0.0],
        [3000.0, 30.0, 4.0],
        [3060.0, 70.0, 60.0],
        [3100.0, 85.0, 140.0],
        [3400.0, 89.0, -170.0],
    ];
    assert_eq!(labels(&rows, TimelineEnd::Gone), vec![Outcome::ByTheHead]);
}
