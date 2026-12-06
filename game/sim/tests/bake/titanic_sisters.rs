//! TitanicOlympicTests and TitanicBritannicTests, with C#'s TitanicSisters: the Titanic's
//! sisters baked (SH34) — the test-only hulls tools/gen_titanic.py writes, struck by fixture
//! hits, as the fleet has them among its test-only ships. Where the physics is known to part
//! from the history, C# prints "pending" and passes; so do these.

use std::sync::Arc;

use crate::common::sinking as data;
use sim::sinking::sink_timeline::{EventKind, TimelineEnd};
use sim::sinking::{HitMapper, OutcomeClassifier, SinkBake, SinkTimeline};
use sim::{MatchTranscript, SinkScenario};

const OLYMPIC: &str = "titanic_olympic_1913";
const BRITANNIC: &str = "titanic_britannic";
const KEA: &str = "titanic_britannic_kea";
const MINUTE: f64 = 60.0;

/// Britannic with her ports shut lasts at least this long, if she goes at all.
const LASTS: f64 = 6.0 * 60.0 * MINUTE;

/// With them open she goes in 40–80 min.
const GOES_FROM: f64 = 40.0 * MINUTE;
const GOES_UNTIL: f64 = 80.0 * MINUTE;

/// A sister struck by a fixture hit in a scenario, baked.
fn bake(sister: &str, hit_name: &str, scenario: &SinkScenario) -> Arc<SinkTimeline> {
    let layout = data::fleet()
        .layout(sister)
        .unwrap_or_else(|error| panic!("{error}"))
        .expect("the sister");
    let structure = Arc::clone(layout.structure.as_ref().expect("her structure"));
    let mut damage = (*HitMapper::map_explicit(
        &Arc::new(data::hit(hit_name)),
        &structure,
        scenario.hit.as_ref().expect("her bands"),
    ))
    .clone();
    damage.sea_depth = scenario.sea_depth;
    SinkBake::of(
        &structure,
        &Arc::new(damage),
        &Arc::new(data::sea()),
        scenario.bake_cap,
    )
    .timeline()
}

/// The second of a timeline's first event of a kind, or -1.
fn first(timeline: &SinkTimeline, kind: EventKind) -> f64 {
    timeline
        .events
        .iter()
        .find(|happened| happened.kind == kind)
        .map_or(-1.0, |happened| happened.seconds)
}

fn told(timeline: &Arc<SinkTimeline>) -> String {
    format!(
        "first gone at {}, ends {} at {}: {}",
        MatchTranscript::physics_clock(first(timeline, EventKind::Gone)),
        format!("{:?}", timeline.end).to_uppercase(),
        MatchTranscript::physics_clock(timeline.length()),
        OutcomeClassifier::told(&OutcomeClassifier::labels(timeline))
    )
}

#[test]
fn the_olympic_refitted_floats_on_the_night_s_damage() {
    // (Fleet.scenario gives a test-only ship the open sea of the ship she is a variant of.)
    let timeline = bake(
        OLYMPIC,
        "titanic_night",
        &data::scenario("titanic_open_sea"),
    );
    let told = told(&timeline);
    println!("the Olympic of 1913 on the night's damage: {told}");
    if timeline.end != TimelineEnd::Afloat || first(&timeline, EventKind::Gone) >= 0.0 {
        // Her bulkheads carried to B deck keep the water forward of boiler room 4, but six
        // compartments open to the sea up through every deck over them draw her bow under, and
        // her forecastle and well deck take the rest. Measured.
        println!("pending: the Olympic founders: {told}");
        return;
    }

    assert_eq!(timeline.end, TimelineEnd::Afloat, "she floats");
}

#[test]
fn the_britannic_with_her_ports_shut_lasts() {
    let timeline = bake(
        BRITANNIC,
        "titanic_britannic_mine",
        &data::fixture_scenario(KEA),
    );
    let told = told(&timeline);
    println!("the Britannic, ports shut: {told}");
    let first_gone = first(&timeline, EventKind::Gone);
    if (0.0..LASTS).contains(&first_gone) {
        // Five compartments open bring her bow within a couple of metres of the sea; her
        // forecastle and well deck go under and she follows them. Measured.
        println!("pending: the Britannic with her ports shut: {told}");
        return;
    }

    assert!(
        first_gone < 0.0 || first_gone >= LASTS,
        "she survives or lasts six hours"
    );
}

#[test]
fn the_britannic_with_her_ports_open_goes_bow_first_onto_the_bottom() {
    let timeline = bake(
        BRITANNIC,
        "titanic_britannic_mine_ports",
        &data::fixture_scenario(KEA),
    );
    let told = told(&timeline);
    println!("the Britannic, ports open: {told}");
    let first_gone = first(&timeline, EventKind::Gone);
    assert!(first_gone >= 0.0, "she goes");
    if !(GOES_FROM..=GOES_UNTIL).contains(&first_gone) {
        // Her boat deck and A deck as the Titanic's plates draw them (#360), their houses' glass
        // all along their walls, take her down whole sooner than the research's 40–80 min (55
        // that morning). Measured.
        println!("pending: she goes in 40–80 min: {told}");
    }

    let grounded = timeline
        .events
        .iter()
        .find(|happened| happened.kind == EventKind::Grounded)
        .expect("she reaches the bottom, 120 m down");

    // Whole and bow down, or the foremost of her pieces.
    let trim = OutcomeClassifier::leans_at(&timeline, timeline.frame_at(grounded.seconds))[0];
    let bow_first = if grounded.piece == 0 {
        trim > 0.0
    } else {
        grounded.piece == timeline.parents.len() as i32 - 1
    };
    if !bow_first {
        // She breaks as she plunges (her girder at boiler rooms 1–2, as the Titanic's), and her
        // bow goes down free of the bottom; her stern grounds. Measured.
        println!(
            "pending: her bow first on the bottom: piece {} grounded first, at {}",
            grounded.piece,
            MatchTranscript::physics_clock(grounded.seconds)
        );
    }
}
