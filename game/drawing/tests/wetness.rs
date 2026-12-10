//! Her plating and her open decks wet by the sea (Unity's HullWetnessTests and DeckWetnessTests).

use crate::common;

use drawing::wetness::{self, deck, hull, DeckWetness, HullWetness, Side};
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_sim::MatchSim;
use sim::rect2::Rect2;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// The default match, seed 1701: the steamer, her sinking baked.
fn sim() -> MatchSim {
    let rules = Arc::new(
        MatchRules::load(&common::data_root(), MatchRules::DEFAULT_PATH).expect("match rules"),
    );
    let config = MatchChoices::new()
        .with_seed("1701")
        .config(&rules, None)
        .expect("a config");
    MatchSim::create(&config)
}

/// How high her plating shows wet at a column of a side: the top of its highest wet patch, or
/// her keel's foot.
fn wet_to(wetness: &HullWetness, side: &Side, column: usize) -> f64 {
    for row in (0..wetness.rows).rev() {
        if side.shown[(column * wetness.rows) + row] > 0 {
            return wetness.bottom + ((row + 1) as f64 * hull::ROW);
        }
    }

    wetness.bottom
}

fn step_all(wetness: &mut HullWetness, tick: i32) {
    for _ in 0..=hull::ROUND {
        wetness.step(tick);
    }
}

#[test]
fn a_patch_of_plating_dries_over_dry_seconds() {
    let dry = (hull::DRY_SECONDS * Ticks::RATE as f64) as i32;
    let half = hull::LEVELS as u8 / 2;
    assert_eq!(hull::level(-1, 100), 0, "never wet");
    assert_eq!(hull::level(100, 100), hull::LEVELS as u8, "soaked");
    assert!(
        (half..=half + 1).contains(&hull::level(100, 100 + dry / 2)),
        "half dry"
    );
    assert_eq!(hull::level(100, 100 + dry), 0, "dry");
}

#[test]
fn afloat_her_plating_is_wet_to_a_lap_over_the_sea() {
    let sim = sim();
    let mut wetness = HullWetness::new(&sim.config.ship, sim.schedule.clone());
    assert_eq!(wetness.sides().len(), 2, "a side each way");
    step_all(&mut wetness, 1);
    let pose = sim.schedule.pose_at(1);
    let middle = wetness.columns / 2;
    for side in wetness.sides() {
        let at = Vec3::new(wetness.x(middle), 0.0, side.out[middle]);
        let sea = pose.height_of(0.0, at);
        assert!(
            (wet_to(&wetness, side, middle) - (sea + hull::REACH)).abs() <= hull::ROW * 1.01,
            "wet to a lap over the sea"
        );
        assert_eq!(
            side.shown[middle * wetness.rows],
            hull::LEVELS as u8,
            "wet under the sea"
        );
    }

    let (pixels, any) = wetness.hull_pixels(&wetness.sides()[0]);
    assert!(any);
    assert_eq!(pixels.len(), wetness.columns * wetness.rows);
}

#[test]
fn what_the_sea_draws_down_off_dries_slowly() {
    let sim = sim();
    let mut wetness = HullWetness::new(&sim.config.ship, sim.schedule.clone());
    step_all(&mut wetness, 1);
    let rows = wetness.rows;
    let column = wetness.columns / 2;
    let sea = wetness.sides()[0].sea[column];
    assert!(sea > 0, "the sea meets her side");

    // The sea drawn down off her: the patch it left is as wet as it was, then dries.
    let side = &mut wetness.sides_mut()[0];
    side.sea[column] = sea + 10;
    side.highest[column] = sea + 10;
    step_all(&mut wetness, 2);
    let side = &wetness.sides()[0];
    let row = |r: i32| (column * rows) + r as usize;
    assert_eq!(
        side.shown[row(sea + 5)],
        hull::LEVELS as u8,
        "just left by the sea"
    );
    assert_eq!(
        side.wet_at[row(sea + 5)],
        2,
        "left by the sea now, to dry from now"
    );
    assert_eq!(
        side.shown[row(sea)],
        hull::LEVELS as u8,
        "still wet under the sea's lap"
    );
}

#[test]
fn going_down_by_the_head_wets_her_higher_forward() {
    let sim = sim();
    let mut wetness = HullWetness::new(&sim.config.ship, sim.schedule.clone());
    step_all(&mut wetness, 1);
    let forward = (wetness.columns * 3) / 4;
    let before = wet_to(&wetness, &wetness.sides()[0], forward);
    let late = (300.0 * Ticks::RATE as f64) as i32;
    assert!(
        wetness::whole(&sim.schedule.pose_at(late)),
        "she is whole at 5:00"
    );
    step_all(&mut wetness, late);
    assert_ne!(sim.schedule.pose_at(late).trim_deg, 0.0, "she is trimmed");
    assert!(
        wet_to(&wetness, &wetness.sides()[0], forward) > before + 0.5,
        "her forward plating wet higher as she goes down by the head"
    );
}

#[test]
fn clearing_dries_her_plating_again() {
    let sim = sim();
    let mut wetness = HullWetness::new(&sim.config.ship, sim.schedule.clone());
    step_all(&mut wetness, 1);
    wetness.clear();
    for side in wetness.sides() {
        assert!(side.shown.iter().all(|&level| level == 0));
    }
}

#[test]
fn a_patch_of_deck_dries_over_dry_seconds() {
    let dry = (deck::DRY_SECONDS * Ticks::RATE as f64) as i32;
    let half = deck::LEVELS as u8 / 2;
    assert_eq!(deck::level(-1, 100), 0);
    assert_eq!(deck::level(100, 100), deck::LEVELS as u8);
    assert!((half..=half + 1).contains(&deck::level(100, 100 + dry / 2)));
    assert_eq!(deck::level(100, 100 + dry), 0);
    assert_eq!(deck::level(100, 100 + dry + 500), 0);
}

#[test]
fn only_her_open_decks_are_tracked() {
    let sim = sim();
    let layout = sim.config.ship.clone();
    let wetness = DeckWetness::new(layout.clone(), sim.schedule.clone());
    assert!(!wetness.decks().is_empty(), "she has open decks");
    assert!(
        wetness.decks().len() < layout.platforms.len(),
        "and decks under her deckheads"
    );
    assert!(
        wetness
            .decks()
            .iter()
            .all(|deck| layout.platforms[deck.platform].name != "lower hold"),
        "a hold's floor is not out on deck"
    );
}

#[test]
fn her_sinking_soaks_her_decks() {
    let sim = sim();
    let mut wetness = DeckWetness::new(sim.config.ship.clone(), sim.schedule.clone());
    let mut soaked = 0;
    let mut tick = 1;
    while tick <= sim.schedule.end_tick() && soaked == 0 {
        if !wetness::whole(&sim.schedule.pose_at(tick)) {
            break;
        }

        wetness.step(tick);
        soaked += wetness
            .decks()
            .iter()
            .flat_map(|deck| &deck.shown)
            .filter(|&&level| level > 0)
            .count();
        tick += 1;
    }

    assert!(soaked > 0, "the sea comes over her decks");
    assert!(wetness
        .decks()
        .iter()
        .any(|deck| DeckWetness::deck_pixels(deck).1));
    wetness.clear();
    for deck in wetness.decks() {
        assert!(
            deck.shown.iter().all(|&level| level == 0),
            "a seek dries them all"
        );
    }
}

#[test]
fn a_piece_holds_its_stretch_of_a_deck() {
    let area = Rect2::new(Vec2::new(10.0, -2.0), Vec2::new(20.0, 4.0));
    let (middle, length, scale, bias) =
        wetness::stretch(area, Vec2::new(f64::NEG_INFINITY, f64::INFINITY)).unwrap();
    assert_eq!((middle, length), (20.0, 20.0));
    assert_eq!((scale.y, bias.y), (1.0, 0.0));
    let (middle, length, scale, bias) = wetness::stretch(area, Vec2::new(25.0, 40.0)).unwrap();
    assert_eq!((middle, length), (27.5, 5.0));
    assert_eq!((scale.y, bias.y), (0.25, 0.75));
    assert!(wetness::stretch(area, Vec2::new(40.0, 50.0)).is_none());
}
