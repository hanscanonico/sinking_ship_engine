//! FreighterFloodingTests (from the Godot tests/unit/core/test_freighter_flooding.gd), §5b.4
//! layer 3, the ore freighter (SH38): breaking in two — a gash amidships into her middle hold,
//! whose water sags her girder until she parts there —, the same gash into her fore tank that
//! sinks her whole, her sure hit founding her in both her scenarios, and light_hit. The
//! signature baked alone and with its holes' area × 0.9 and × 1.1 to the same outcome (R21).

use std::sync::{Arc, OnceLock};

use crate::common::flooding::{self, MARGINS};
use sim::sinking::must_sink::MustSink;
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::sink_timeline::{EventKind, TimelineEnd};
use sim::sinking::{HitMapper, IcebergHit, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::sinking::{SinkBake, SinkTimeline};
use sim::{SimMath, SinkScenario};

/// hold: she parts within this many seconds of the hit, and at least BEFORE_GONE before the
/// last of her is gone.
const PARTS_WITHIN: f64 = 1800.0;
const BEFORE_GONE: f64 = 10.0;

const SCENARIOS: [&str; 2] = ["freighter_open_sea", "freighter_coast"];

struct Freighter {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    /// Her open sea, then her coast.
    scenarios: [SinkScenario; 2],
}

fn freighter() -> &'static Freighter {
    static FREIGHTER: OnceLock<Freighter> = OnceLock::new();
    FREIGHTER.get_or_init(|| Freighter {
        structure: Arc::new(flooding::structure("freighter")),
        sea: Arc::new(flooding::sea()),
        scenarios: SCENARIOS.map(crate::common::sinking::scenario),
    })
}

#[test]
fn her_hold_flooded_breaks_her_in_two() {
    // The gash floods her middle hold faster than its screen bulkheads let the water on: its
    // weight on top of her ore's sags her amidships past what her hatch row keeps, the hinge
    // runs, and she parts — two pieces, each going down on its own.
    let her = freighter();
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(flooding::hit("freighter_hold"), &her.scenarios[0], scale);
        let parted = parted_at(&timeline);
        println!(
            "{what}: parted at {parted:.0} s, gone at {:.0} s",
            timeline.gone_at
        );
        assert_eq!(timeline.leaves.len(), 2, "{what}: in two pieces");
        assert!(
            OutcomeClassifier::labels(&timeline).contains(&Outcome::BrokeInTwo),
            "{what}: broke in two"
        );
        assert_eq!(timeline.end, TimelineEnd::Gone, "{what}: every piece gone");
        assert!(parted < PARTS_WITHIN, "{what}: parted within 30 min");
        assert!(
            parted + BEFORE_GONE < timeline.gone_at,
            "{what}: parted before she went"
        );
    }
}

#[test]
fn her_fore_end_flooded_sinks_her_whole() {
    // The same gash forward of her holds: she goes down by the head, her water at her end and
    // not on her hatch row, whose bending never comes to what her weakest spot keeps. One
    // bake: her sag is the same at × 0.9 and × 1.1, about 0.6.
    let her = freighter();
    let timeline = bake(flooding::hit("freighter_bow"), &her.scenarios[0], 1.0);
    let mut weakest = 1.0;
    for spot in &her.structure.strength.as_ref().expect("her girder").weak {
        weakest = SimMath::min(weakest, spot.share);
    }

    println!(
        "gone at {:.0} s, {} pieces, bending {:.2} at {:.1} m",
        timeline.gone_at,
        timeline.leaves.len(),
        timeline.bending,
        timeline.bending_x
    );
    assert_eq!(timeline.end, TimelineEnd::Gone, "gone");
    assert_eq!(timeline.leaves.len(), 1, "whole");
    assert_eq!(parted_at(&timeline), f64::INFINITY, "never parted");
    assert!(
        timeline.bending.abs() < weakest,
        "her bending short of her weakest spot's"
    );
}

#[test]
fn she_founders_on_her_sure_hit_in_both_scenarios() {
    // The must-sink rule's last rung, her hull breaking as it may: gone in the open sea, gone
    // or aground with part of her dry on the coast — what a match plays.
    let her = freighter();
    let sure = her.structure.sure_hit.as_ref().expect("her sure hit");
    for (scenario, path) in her.scenarios.iter().zip(SCENARIOS) {
        let timeline = bake((**sure).clone(), scenario, 1.0);
        println!(
            "{path}: {:?} at {:.0} s, {} pieces",
            timeline.end,
            timeline.length(),
            timeline.leaves.len()
        );
        assert!(MustSink::played(timeline.end), "{path}: she founders");
    }
}

#[test]
fn light_hit_ends_afloat_and_whole() {
    // Validation only: no match draws it. A scrape along her bow over her waterline, in the
    // roughest sea her matches draw: the sea never reaches it, and her own ore's sag never
    // parts her.
    let her = freighter();
    let timeline = bake(flooding::hit("freighter_light"), &her.scenarios[0], 1.0);
    assert_eq!(timeline.end, TimelineEnd::Afloat, "afloat");
    assert_eq!(timeline.leaves.len(), 1, "whole");
    let last = (timeline.count() - 1) as usize;
    assert!(
        flooding::last_heel(&timeline).abs() < 7.0,
        "listing under 7°"
    );
    assert!(
        timeline.seas[last] < SinkTimeline::MAIN_DECK,
        "her spar deck clear"
    );
}

/// A hit on her, as a scenario maps it, baked with every hole of its gash scale times as big,
/// her hull breaking as the sea's physics has it.
fn bake(hit: IcebergHit, scenario: &SinkScenario, scale: f64) -> Arc<SinkTimeline> {
    let her = freighter();
    let bands = scenario.hit.as_ref().expect("her bands");
    let damage = HitMapper::map_explicit(&Arc::new(hit), &her.structure, bands);
    let mut scaled = flooding::scaled(&damage, scale);
    scaled.sea_depth = scenario.sea_depth;
    scaled.wave_height = scenario.wave_height.y;
    SinkBake::of(
        &her.structure,
        &Arc::new(scaled),
        &her.sea,
        scenario.bake_cap,
    )
    .timeline()
}

/// The moment a timeline first parts, in seconds; infinite for never.
fn parted_at(timeline: &SinkTimeline) -> f64 {
    timeline
        .events
        .iter()
        .find(|happened| happened.kind == EventKind::Parted)
        .map_or(f64::INFINITY, |happened| happened.seconds)
}
