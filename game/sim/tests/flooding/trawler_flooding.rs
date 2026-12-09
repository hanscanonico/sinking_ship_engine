//! TrawlerFloodingTests (from the Godot tests/unit/core/test_trawler_flooding.gd), §5b.4 layer
//! 3, the trawler (SH30): her pinned seeds' match hits — open_hatch, from SH32
//! capsize_inverted — and the explicit hits light_hit and everything_shut, each baked alone and
//! with its holes' area × 0.9 and × 1.1 to the same outcome, so the seeds sit far from every
//! threshold (R21). Outcomes are labels and bands, never exact times.

use std::sync::{Arc, OnceLock};

use crate::common::flooding::{self, MARGINS};
use crate::common::sinking::pinned_seed;
use sim::sinking::must_sink::{Choice, MustSink};
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::sink_timeline::TimelineEnd;
use sim::sinking::SinkTimeline;
use sim::sinking::{HitDamage, HitMapper, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::{SeedStreams, SimMath, SinkScenario};

/// open_hatch: she goes at least this many seconds sooner than with her hatch shut.
const SOONER_BY: f64 = 60.0;

/// everything_shut: she survives the hit, or goes no sooner than this after it.
const SHUT_HOLDS: f64 = 1800.0;

/// capsize_inverted: she rolls past this, in degrees.
const ROLLS_PAST: f64 = 150.0;

/// capsize_inverted: she floats upside down at least this many seconds on end.
const FLOATS_INVERTED: f64 = 60.0;

struct Trawler {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    scenario: Arc<SinkScenario>,
}

fn trawler() -> &'static Trawler {
    static TRAWLER: OnceLock<Trawler> = OnceLock::new();
    TRAWLER.get_or_init(|| Trawler {
        structure: Arc::new(flooding::structure("trawler")),
        sea: Arc::new(flooding::sea()),
        scenario: Arc::new(crate::common::sinking::scenario("trawler_open_sea")),
    })
}

#[test]
fn open_hatch_takes_her_down_by_the_head_and_sooner() {
    // Her fish hatch left open: the hold under it fills from the well, and its weight forward
    // takes her down by the head, sooner than the same hit with only the hatch shut, which lays
    // her on her side or capsizes her: she founders rather than capsizes.
    let her = trawler();
    let choice = match_hit("open_hatch");
    let damage = choice.damage.as_ref().expect("its damage");
    assert!(
        damage.left_open.iter().any(|name| name == "fish_hatch"),
        "her fish hatch left open"
    );
    let battened = with_shut(damage, "fish_hatch");
    let hatch = flooding::opening(&her.structure, "fish_hatch").expect("her fish hatch");
    for scale in MARGINS {
        let opened = bake(damage, scale);
        let shut = bake(&battened, scale);
        let what = flooding::times(scale);
        let labels = OutcomeClassifier::labels(&opened);
        assert!(
            labels.contains(&Outcome::ByTheHead),
            "{what}: open, by the head"
        );
        assert!(!labels.contains(&Outcome::Capsized), "{what}");
        assert!(
            flooding::under(&opened, hatch) < opened.gone_at,
            "{what}: her hatch goes under first"
        );
        let over = OutcomeClassifier::labels(&shut);
        assert!(
            over.contains(&Outcome::OntoHerSide) || over.contains(&Outcome::Capsized),
            "{what}: shut, onto her side or over"
        );
        assert!(
            opened.gone_at + SOONER_BY < shut.gone_at,
            "{what}: open, gone sooner than shut"
        );
    }
}

#[test]
fn everything_shut_she_survives_or_goes_slowly() {
    // Validation only: open_hatch's hit with every opening shut — her hatch battened, her
    // portholes shut and her watertight door shut at the hit — in the same sea leaves her
    // afloat, or going after half an hour (§5b.4, the research's small-boat pair).
    let her = trawler();
    let choice = match_hit("open_hatch");
    let mut shut = (**choice.hit.as_ref().expect("its hit")).clone();
    shut.jammed = Vec::new();
    shut.left_open = Vec::new();
    let bands = her.scenario.hit.as_ref().expect("her bands");
    let mut damage = (*HitMapper::map_explicit(&Arc::new(shut), &her.structure, bands)).clone();
    damage.wave_height = choice.damage.as_ref().expect("its damage").wave_height;
    for scale in MARGINS {
        let timeline = bake(&damage, scale);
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
    // Validation only: no match draws it. A scrape along her fo'c'sle over her waterline, in
    // the roughest sea her matches draw: it opens her, and the sea never reaches it.
    let her = trawler();
    let bands = her.scenario.hit.as_ref().expect("her bands");
    let hit = Arc::new(flooding::hit("trawler_light"));
    let mut damage = (*HitMapper::map_explicit(&hit, &her.structure, bands)).clone();
    damage.wave_height = her.scenario.wave_height.y;
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(&damage, scale);
        assert_eq!(timeline.end, TimelineEnd::Afloat, "afloat, {what}");
        let last = (timeline.count() - 1) as usize;
        assert!(
            flooding::last_heel(&timeline).abs() < 7.0,
            "listing under 7°, {what}"
        );
        assert!(
            timeline.seas[last] < SinkTimeline::MAIN_DECK,
            "her deck clear, {what}"
        );
    }
}

#[test]
fn capsize_inverted_floats_upside_down_then_goes() {
    // Holed in her port hold wing and her stores, a fo'c'sle porthole left open: she rolls
    // past 150° in under a minute, floats upside down on the air kept in her for 1½–3½ min on
    // end, measured, until it leaks and she goes under within the bake's cap (SH32).
    let choice = match_hit("capsize_inverted");
    for scale in MARGINS {
        let timeline = bake(choice.damage.as_ref().expect("its damage"), scale);
        let what = flooding::times(scale);
        assert_eq!(
            timeline.end,
            TimelineEnd::Gone,
            "{what}: gone within the cap"
        );
        let inverted = inverted(&timeline);
        assert!(inverted[1] > ROLLS_PAST, "{what}: past 150°");
        assert!(
            inverted[0] >= FLOATS_INVERTED,
            "{what}: upside down a minute and more"
        );
    }
}

/// A pinned seed's match hit on her, as the must-sink rule chooses it.
fn match_hit(seed_name: &str) -> Arc<Choice> {
    let her = trawler();
    let stream = SeedStreams::derive(pinned_seed(seed_name), "sink");
    MustSink::choose(&her.structure, &her.scenario, &stream, &her.sea)
}

/// A damage baked with every hole of its gash scale times as big, every state the physics
/// stepped through kept.
fn bake(damage: &HitDamage, scale: f64) -> Arc<SinkTimeline> {
    let her = trawler();
    let mut scaled = flooding::scaled(damage, scale);
    scaled.wave_height = damage.wave_height;
    flooding::uncompacted(&her.structure, scaled, &her.sea, her.scenario.bake_cap)
}

/// A damage with an opening shut as her data has it, not left open.
fn with_shut(damage: &HitDamage, opening_name: &str) -> HitDamage {
    let mut left_open = damage.left_open.clone();
    if let Some(at) = left_open.iter().position(|name| name == opening_name) {
        left_open.remove(at);
    }

    HitDamage {
        wave_height: damage.wave_height,
        jammed: damage.jammed.clone(),
        weakened: damage.weakened.clone(),
        weakened_to: damage.weakened_to,
        left_open,
        openings: damage.openings.clone(),
        ..HitDamage::default()
    }
}

/// The longest a timeline floats upside down on end before she is gone, in seconds, and the
/// most she rolls meanwhile, in degrees: past her beam ends and not stood on end, as
/// OutcomeClassifier reads a capsize.
fn inverted(timeline: &Arc<SinkTimeline>) -> [f64; 2] {
    let gone = if timeline.is_gone() {
        timeline.gone_at
    } else {
        timeline.length()
    };
    let mut most = [0.0, 0.0];
    let mut since = -1.0;
    for frame in 0..timeline.frame_at(gone) + 1 {
        let leans = OutcomeClassifier::leans_at(timeline, frame);
        let on_end = leans[0].abs() >= OutcomeClassifier::ON_END_DEG;
        if on_end || leans[1].abs() <= OutcomeClassifier::CAPSIZED_DEG {
            since = -1.0;
            continue;
        }

        if since < 0.0 {
            since = timeline.times[frame as usize];
        }

        most[0] = SimMath::max(most[0], timeline.times[frame as usize] - since);
        most[1] = SimMath::max(most[1], leans[1].abs());
    }

    most
}
