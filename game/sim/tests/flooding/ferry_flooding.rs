//! FerryFloodingTests (from the Godot tests/unit/core/test_ferry_flooding.gd), §5b.4 layer 3,
//! the ferry (SH35): the open car deck's capsize — a gash in her starboard wing tanks forward
//! with her bow door left open, as the Herald of Free Enterprise sailed, and the same hit with
//! it shut — and light_hit, a scrape over her waterline. Each baked alone and with its holes'
//! area × 0.9 and × 1.1 to the same outcome (R21). Outcomes are labels and bands.

use std::sync::{Arc, OnceLock};

use crate::common::flooding::{self, MARGINS};
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::sink_timeline::TimelineEnd;
use sim::sinking::SinkTimeline;
use sim::sinking::{HitMapper, IcebergHit, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::SinkScenario;

/// bow_door: open, she rolls past her beam ends within this many seconds of the hit, and at
/// least SOONER_BY sooner than with it shut.
const CAPSIZES_WITHIN: f64 = 1200.0;
const SOONER_BY: f64 = 3600.0;

/// bow_door shut: she survives the hit, or goes no sooner than this after it.
const SHUT_HOLDS: f64 = 1800.0;

struct Ferry {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    scenario: SinkScenario,
}

fn ferry() -> &'static Ferry {
    static FERRY: OnceLock<Ferry> = OnceLock::new();
    FERRY.get_or_init(|| Ferry {
        structure: Arc::new(flooding::structure("ferry")),
        sea: Arc::new(flooding::sea()),
        scenario: crate::common::sinking::scenario("ferry_open_sea"),
    })
}

#[test]
fn her_bow_door_left_open_rolls_her_over() {
    // The gash floods her starboard wing tanks forward until her bow door is under. Left open,
    // the sea pours onto her car deck, runs to her low side and rolls her over in minutes;
    // shut, its seals weep and she holds for hours before the same water takes her over.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let opened = bake(flooding::hit("ferry_bow_door"), scale);
        let shut = bake(flooding::hit("ferry_bow_door_shut"), scale);
        let over = flooding::capsized_at(&opened);
        println!(
            "{what}: open, over at {over:.0} s; shut, over at {:.0} s, gone at {:.0} s",
            flooding::capsized_at(&shut),
            shut.gone_at
        );
        assert!(
            OutcomeClassifier::labels(&opened).contains(&Outcome::Capsized),
            "{what}: over"
        );
        assert!(over < CAPSIZES_WITHIN, "{what}: over within 20 min");
        assert!(
            over + SOONER_BY < flooding::capsized_at(&shut),
            "{what}: open, over an hour sooner"
        );
    }
}

#[test]
fn her_bow_door_shut_she_survives_or_goes_slowly() {
    // Validation only: bow_door's hit with every opening shut leaves her afloat, or going
    // after half an hour (§5b.4, the research's small-boat pair).
    for scale in MARGINS {
        let timeline = bake(flooding::hit("ferry_bow_door_shut"), scale);
        assert!(
            !timeline.is_gone() || timeline.gone_at >= SHUT_HOLDS,
            "{}: afloat, or gone after 30 min (gone at {:.0} s)",
            flooding::times(scale),
            timeline.gone_at
        );
    }
}

#[test]
fn light_hit_ends_afloat() {
    // Validation only: no match draws it. A scrape along her bow over her waterline, in the
    // roughest sea her matches draw: it opens her fore peak, and the sea never reaches it.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(flooding::hit("ferry_light"), scale);
        assert_eq!(timeline.end, TimelineEnd::Afloat, "afloat, {what}");
        let last = (timeline.count() - 1) as usize;
        assert!(
            flooding::last_heel(&timeline).abs() < 7.0,
            "listing under 7°, {what}"
        );
        assert!(
            timeline.seas[last] < SinkTimeline::MAIN_DECK,
            "her car deck clear, {what}"
        );
    }
}

/// A hit on her, as her open sea maps it, baked with every hole of its gash scale times as
/// big, every state the physics stepped through kept.
fn bake(hit: IcebergHit, scale: f64) -> Arc<SinkTimeline> {
    let her = ferry();
    let bands = her.scenario.hit.as_ref().expect("her bands");
    let damage = HitMapper::map_explicit(&Arc::new(hit), &her.structure, bands);
    let mut scaled = flooding::scaled(&damage, scale);
    scaled.wave_height = her.scenario.wave_height.y;
    flooding::uncompacted(&her.structure, scaled, &her.sea, her.scenario.bake_cap)
}
