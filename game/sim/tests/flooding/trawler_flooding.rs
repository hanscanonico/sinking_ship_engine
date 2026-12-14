//! TrawlerFloodingTests (Godot), §5b.4 layer 3 (SH30): holes × 0.9–1.1, one outcome (R21).

use std::sync::{Arc, OnceLock};

use crate::common::flooding::{self, MARGINS};
use crate::common::sinking::pinned_seed;
use sim::sinking::must_sink::{Choice, MustSink};
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::sink_timeline::TimelineEnd;
use sim::sinking::SinkTimeline;
use sim::sinking::{HitDamage, HitMapper, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::{SeedStreams, SimMath, SinkScenario};

const SOONER_BY: f64 = 60.0;
const SHUT_HOLDS: f64 = 1800.0;
const ROLLS_PAST: f64 = 150.0;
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
        scenario: Arc::new(crate::common::sinking::reference_scenario(
            "trawler_open_sea",
        )),
    })
}

#[test]
fn open_hatch_takes_her_down_by_the_head_and_sooner() {
    // The hold under it fills from the well; shut, the same hit lays her over instead.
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
    // Validation only: open_hatch's hit, all shut (§5b.4, the research's small-boat pair).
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
    // Validation only: over her waterline, in the roughest sea her matches draw.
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
    // Floats on her trapped air 1½–3½ min (measured) until it leaks (SH32).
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

fn match_hit(seed_name: &str) -> Arc<Choice> {
    let her = trawler();
    let stream = SeedStreams::derive(pinned_seed(seed_name), "sink");
    MustSink::choose(&her.structure, &her.scenario, &stream, &her.sea)
}

/// Every state kept.
fn bake(damage: &HitDamage, scale: f64) -> Arc<SinkTimeline> {
    let her = trawler();
    let mut scaled = flooding::scaled(damage, scale);
    scaled.wave_height = damage.wave_height;
    flooding::uncompacted(&her.structure, scaled, &her.sea, her.scenario.bake_cap)
}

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

/// [longest upside down on end (s), most roll (°)], a capsize as OutcomeClassifier reads it.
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
