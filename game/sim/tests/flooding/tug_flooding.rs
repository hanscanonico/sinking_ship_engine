//! TugFloodingTests (Godot), §5b.4 layer 3 (SH36): holes × 0.9–1.1, one outcome (R21).

use std::sync::{Arc, OnceLock};

use crate::common::flooding::{self, MARGINS};
use sim::sinking::outcome_classifier::Outcome;
use sim::sinking::sink_timeline::TimelineEnd;
use sim::sinking::SinkTimeline;
use sim::sinking::{HitMapper, IcebergHit, OutcomeClassifier, SeaPhysics, ShipStructure};
use sim::{SimMath, SinkScenario, Vec2, Vec3};

const GONE_WITHIN: f64 = 1200.0;
const SOONER_BY: f64 = 1800.0;
const SHUT_HOLDS: f64 = 1800.0;

struct Tug {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    scenario: SinkScenario,
}

fn tug() -> &'static Tug {
    static TUG: OnceLock<Tug> = OnceLock::new();
    TUG.get_or_init(|| Tug {
        structure: Arc::new(flooding::structure("tug")),
        sea: Arc::new(flooding::sea()),
        scenario: crate::common::sinking::scenario("tug_open_sea"),
    })
}

#[test]
fn her_casing_door_left_open_takes_her_down_by_the_stern_in_minutes() {
    // The sea on her towing deck goes down the open casing door into her engine room.
    for scale in MARGINS {
        let what = flooding::times(scale);
        let opened = bake(flooding::hit("tug_casing_door"), scale);
        let shut = bake(flooding::hit("tug_casing_door_shut"), scale);
        println!(
            "{what}: open, gone at {:.0} s; shut, {:?} at {:.0} s",
            opened.gone_at,
            shut.end,
            shut.length()
        );
        assert!(opened.is_gone(), "{what}: open, gone");
        assert!(
            OutcomeClassifier::labels(&opened).contains(&Outcome::ByTheStern),
            "{what}: by the stern"
        );
        assert!(
            opened.gone_at < GONE_WITHIN,
            "{what}: open, gone within 20 min"
        );
        let shut_gone = if shut.is_gone() {
            shut.gone_at
        } else {
            f64::INFINITY
        };
        assert!(
            opened.gone_at + SOONER_BY < shut_gone,
            "{what}: open, half an hour sooner"
        );
    }
}

#[test]
fn her_casing_door_shut_she_survives_or_goes_slowly() {
    // Validation only (§5b.4, the research's small-boat pair).
    for scale in MARGINS {
        let timeline = bake(flooding::hit("tug_casing_door_shut"), scale);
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
    for scale in MARGINS {
        let what = flooding::times(scale);
        let timeline = bake(flooding::hit("tug_light"), scale);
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
fn on_her_coast_her_sure_hit_rests_her_on_the_bottom_her_wheelhouse_dry() {
    let her = tug();
    let coast = crate::common::sinking::scenario("tug_coast");
    let sure = her.structure.sure_hit.as_ref().expect("her sure hit");
    let bands = coast.hit.as_ref().expect("her coast's bands");
    let mut damage = (*HitMapper::map_explicit(sure, &her.structure, bands)).clone();
    damage.sea_depth = coast.sea_depth;
    let timeline = flooding::uncompacted(&her.structure, damage, &her.sea, coast.bake_cap);
    assert_eq!(timeline.end, TimelineEnd::Aground, "at rest on the bottom");
    let dry = clear_of_sea(&timeline, timeline.count() - 1, "wheelhouse");
    println!("her wheelhouse's floor {dry:.2} m over the sea at rest");
    assert!(dry > 0.0, "her wheelhouse's floor out of the sea");
}

/// In the roughest sea her open sea draws, every state kept.
fn bake(hit: IcebergHit, scale: f64) -> Arc<SinkTimeline> {
    let her = tug();
    let bands = her.scenario.hit.as_ref().expect("her bands");
    let damage = HitMapper::map_explicit(&Arc::new(hit), &her.structure, bands);
    let mut scaled = flooding::scaled(&damage, scale);
    scaled.wave_height = her.scenario.wave_height.y;
    flooding::uncompacted(&her.structure, scaled, &her.sea, her.scenario.bake_cap)
}

/// The floor's lowest corner over the sea, in metres: below 0, it is under.
fn clear_of_sea(timeline: &SinkTimeline, frame: i32, room_name: &str) -> f64 {
    let mut lowest = f64::INFINITY;
    for room in &crate::common::sinking::layout("tug").rooms {
        if room.name != room_name {
            continue;
        }

        let area = room.area;
        for corner in [
            area.position,
            area.end(),
            Vec2::new(area.position.x, area.end().y),
            Vec2::new(area.end().x, area.position.y),
        ] {
            let point = Vec3::new(corner.x, room.floor_height, corner.y);
            lowest = SimMath::min(lowest, flooding::up_height(timeline, frame, point));
        }
    }

    lowest - timeline.seas[frame as usize]
}
