//! BarqueFloodingTests (from the Godot tests/unit/core/test_barque_flooding.gd), §5b.4 layer 3,
//! the barque (SH37): the knockdown — a gash in her starboard side tank with her companionways
//! and main hatch left open, as the Marques sailed, and the same hit with them shut — and
//! light_hit, a scrape over her waterline. Each baked alone and with its holes' area × 0.9 and
//! × 1.1 to the same outcome (R21). Outcomes are labels and bands, never exact times.

use std::sync::{Arc, OnceLock};

use crate::common::flooding::{self, MARGINS};
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::sink_timeline::TimelineEnd;
use sim::sinking::SinkTimeline;
use sim::sinking::{HitMapper, IcebergHit, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::{SimMath, SinkScenario};

/// knockdown: open, she is laid past her beam ends within this many seconds of the hit, and at
/// least SOONER_BY sooner than with them shut.
const CAPSIZES_WITHIN: f64 = 600.0;
const SOONER_BY: f64 = 3600.0;

/// knockdown shut: she lies over between these lists, in degrees, from HANGS_FROM to
/// HANGS_UNTIL seconds after the hit, neither righted nor over.
const HANGS_LIST_LEAST: f64 = 20.0;
const HANGS_LIST_MOST: f64 = 60.0;
const HANGS_FROM: f64 = 300.0;
const HANGS_UNTIL: f64 = 1200.0;

struct Barque {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    scenario: SinkScenario,
}

fn barque() -> &'static Barque {
    static BARQUE: OnceLock<Barque> = OnceLock::new();
    BARQUE.get_or_init(|| Barque {
        structure: Arc::new(flooding::structure("barque")),
        sea: Arc::new(flooding::sea()),
        scenario: crate::common::sinking::scenario("barque_open_sea"),
    })
}

#[test]
fn her_companionways_left_open_lay_her_over() {
    // The gash floods her starboard side tank and heels her far, until the sea stands at her
    // companionways. Left open, it pours down onto her 'tween deck and lays her on her side in
    // minutes; shut, she lies over on her tank's water and holds there.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let opened = bake(flooding::hit("barque_knockdown"), scale);
        let shut = bake(flooding::hit("barque_knockdown_shut"), scale);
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
        assert!(over < CAPSIZES_WITHIN, "{what}: over within 10 min");
        assert!(
            over + SOONER_BY < flooding::capsized_at(&shut),
            "{what}: open, over an hour sooner"
        );
    }
}

#[test]
fn her_companionways_shut_she_lies_over_and_holds() {
    // Validation only: knockdown's hit with every opening shut heels her far over on her
    // flooded tank, and she lies there, neither righted nor laid over, a quarter of an hour.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let lists = lists_within(
            &bake(flooding::hit("barque_knockdown_shut"), scale),
            HANGS_FROM,
            HANGS_UNTIL,
        );
        println!(
            "{what}: lists {:.1}°…{:.1}° from 5 to 20 min",
            lists[0], lists[1]
        );
        assert!(lists[0] > HANGS_LIST_LEAST, "{what}: heeled past 20°");
        assert!(lists[1] < HANGS_LIST_MOST, "{what}: not past 60°");
    }
}

#[test]
fn light_hit_ends_afloat() {
    // Validation only: no match draws it. A scrape along her bow over her waterline, in the
    // roughest sea her matches draw: it opens her fore peak, and the sea never reaches it.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(flooding::hit("barque_light"), scale);
        assert_eq!(timeline.end, TimelineEnd::Afloat, "afloat, {what}");
        let last = (timeline.count() - 1) as usize;
        assert!(
            flooding::last_heel(&timeline).abs() < 7.0,
            "listing under 7°, {what}"
        );
        assert!(
            timeline.seas[last] < SinkTimeline::MAIN_DECK,
            "her main deck clear, {what}"
        );
    }
}

/// A hit on her, as her open sea maps it, baked with every hole of its gash scale times as
/// big, every state the physics stepped through kept.
fn bake(hit: IcebergHit, scale: f64) -> Arc<SinkTimeline> {
    let her = barque();
    let bands = her.scenario.hit.as_ref().expect("her bands");
    let damage = HitMapper::map_explicit(&Arc::new(hit), &her.structure, bands);
    let mut scaled = flooding::scaled(&damage, scale);
    scaled.wave_height = her.scenario.wave_height.y;
    flooding::uncompacted(&her.structure, scaled, &her.sea, her.scenario.bake_cap)
}

/// Her least and her most list, in degrees, from one second to another.
fn lists_within(timeline: &Arc<SinkTimeline>, from: f64, until: f64) -> [f64; 2] {
    let mut lists = [f64::INFINITY, f64::NEG_INFINITY];
    for frame in 0..timeline.count() {
        let at = timeline.times[frame as usize];
        if at < from || at > until {
            continue;
        }

        let list = OutcomeClassifier::leans_at(timeline, frame)[1].abs();
        lists[0] = SimMath::min(lists[0], list);
        lists[1] = SimMath::max(lists[1], list);
    }

    lists
}
