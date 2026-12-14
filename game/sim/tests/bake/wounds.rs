//! A match's wounds (ADR 0146): drawn from their causes, mapped as one damage, drawn again alike.

use std::sync::Arc;

use crate::common::flooding;
use crate::common::sinking as data;
use sim::match_config::MatchConfig;
use sim::sinking::hit_bands::WoundCause;
use sim::sinking::must_sink::MustSink;
use sim::sinking::ship_wall::WallAxis;
use sim::sinking::sink_timeline::TimelineEnd;
use sim::sinking::{HitBands, HitMapper, IcebergHit, SinkPacing};
use sim::{SeedStreams, SinkScenario, Vec2};

fn steamer() -> Arc<sim::sinking::ShipStructure> {
    Arc::new(flooding::structure("steamer"))
}

fn bands() -> Arc<HitBands> {
    Arc::clone(
        data::scenario("steamer_open_sea")
            .hit
            .as_ref()
            .expect("her bands"),
    )
}

/// Only `cause`, `wounds` of it at a time.
fn only(name: &str, wounds: f64) -> Arc<HitBands> {
    let mut bands = (*bands()).clone();
    let mut cause = (**bands.cause(name).expect("the cause")).clone();
    cause.weight = 1.0;
    cause.with = vec![name.to_string()];
    bands.causes = vec![Arc::new(cause)];
    bands.wounds = Vec2::new(wounds, wounds);
    Arc::new(bands)
}

fn gash(side: i32, from: f64, to: f64) -> Arc<IcebergHit> {
    let mut hit = data::explicit_hit(side, from, to, 1.0, 0.05, 1.0);
    hit.cause = "test".to_string();
    Arc::new(hit)
}

#[test]
fn bands_without_causes_draw_as_one_hit_did() {
    let structure = steamer();
    let mut lone = (*bands()).clone();
    lone.causes.clear();
    let lone = Arc::new(lone);
    for seed in 1..20 {
        let mut stream = SeedStreams::derive(seed, "sink");
        let (hit, wounds, damage) = MustSink::drawn(&lone, &structure, &mut stream);
        let mut before = SeedStreams::derive(seed, "sink");
        let was = Arc::new(IcebergHit::draw(&lone, &mut before));
        let was_damage = HitMapper::map(&was, &structure, &lone, &mut before);
        assert!(wounds.is_empty(), "seed {seed}: a lone hit has no wounds");
        assert_eq!(hit.start_x, was.start_x, "seed {seed}: the same hit");
        assert_eq!(
            damage.area(),
            was_damage.area(),
            "seed {seed}: the same damage"
        );
        assert_eq!(
            stream.randi(),
            before.randi(),
            "seed {seed}: the stream left alike"
        );
    }
}

#[test]
fn wounds_are_pure_in_the_seed_and_within_their_count() {
    let bands = bands();
    let mut counts = Vec::new();
    for seed in 1..60 {
        let draw = || IcebergHit::draw_wounds(&bands, &mut SeedStreams::derive(seed, "sink"));
        let (first, again) = (draw(), draw());
        let told = |hits: &[Arc<IcebergHit>]| {
            hits.iter()
                .map(|hit| format!("{} {} {}", hit.cause, hit.start_x, hit.width))
                .collect::<Vec<_>>()
        };
        assert_eq!(told(&first), told(&again), "seed {seed}: drawn alike twice");
        assert!(
            !first.is_empty() && first[0].breach,
            "seed {seed}: the first wound holes her"
        );
        assert!(
            first.iter().all(|hit| hit.moment == first[0].moment),
            "seed {seed}: struck at one moment"
        );
        let causes = first
            .iter()
            .filter(|hit| hit.side == first[0].side || !hit.breach)
            .count();
        counts.push(causes);
        assert!(
            first.len() <= 2 * bands.wounds.y as usize,
            "seed {seed}: within the count"
        );
    }

    assert!(
        counts.iter().any(|&count| count > 1),
        "some match has several wounds"
    );
}

#[test]
fn a_mirrored_cause_holes_both_her_sides_alike() {
    let hits =
        IcebergHit::draw_wounds(&only("bow_crush", 1.0), &mut SeedStreams::derive(5, "sink"));
    assert_eq!(hits.len(), 2, "one wound, two sides");
    assert_eq!(hits[0].side, -hits[1].side, "port and starboard");
    assert_eq!(hits[0].start_x, hits[1].start_x, "the same crush");
}

#[test]
fn each_wound_s_holes_keep_names_of_their_own() {
    let structure = steamer();
    let hits = [gash(1, 0.0, 6.0), gash(1, 2.0, 8.0), gash(-1, 0.0, 6.0)];
    let damage = HitMapper::map_wounds(&hits, &structure, &bands(), None);
    let mut names: Vec<&str> = damage
        .openings
        .iter()
        .map(|hole| hole.name.as_str())
        .collect();
    let all = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all, "no two holes share a name");
    assert!(
        names.iter().any(|name| name.starts_with("gash1_")),
        "the second wound's"
    );
    assert!(
        names.iter().any(|name| name.starts_with("gash_")),
        "the first wound's as before"
    );
}

#[test]
fn a_fire_weakens_the_wall_nearest_it_and_holes_nothing() {
    let structure = steamer();
    let mut fire = (*gash(1, 1.0, 2.0)).clone();
    fire.breach = false;
    let hits = [gash(1, -15.0, -14.0), Arc::new(fire)];
    let damage = HitMapper::map_wounds(&hits, &structure, &bands(), None);
    let alone = HitMapper::map_wounds(&hits[..1], &structure, &bands(), None);
    assert_eq!(
        damage.openings.len(),
        alone.openings.len(),
        "no hole of its own"
    );
    let nearest = structure
        .walls
        .iter()
        .filter(|wall| wall.axis == WallAxis::Across)
        .min_by(|a, b| (a.at - 1.0).abs().total_cmp(&(b.at - 1.0).abs()))
        .expect("a wall");
    assert!(
        damage.weakened.contains(&nearest.name),
        "{} weakened",
        nearest.name
    );
}

#[test]
fn compartments_count_the_spans_between_her_walls_holed() {
    let structure = steamer();
    let damage = HitMapper::map_wounds(&[gash(1, -18.0, 15.0)], &structure, &bands(), None);
    let compartments = damage.compartments(&structure.walls);
    let one = HitMapper::map_wounds(&[gash(1, 6.0, 7.0)], &structure, &bands(), None);
    assert!(
        compartments > 1,
        "a long gash holes several: {compartments}"
    );
    assert_eq!(one.compartments(&structure.walls), 1, "a short one, one");
}

#[test]
fn a_client_draws_the_host_s_wounds_again() {
    let structure = steamer();
    let scenario = Arc::new(data::scenario("steamer_open_sea"));
    let sea = Arc::new(data::sea());
    let mut several = 0;
    for seed in 1..8 {
        let stream = SeedStreams::derive(seed, "sink");
        let host = MustSink::choose(&structure, &scenario, &stream, &sea);
        let timeline = host.timeline.as_ref().expect("its timeline");
        let client = MustSink::replay(&structure, &scenario, &stream, timeline)
            .unwrap_or_else(|| panic!("seed {seed}: drawn again"));
        let holes = |damage: &sim::sinking::HitDamage| {
            damage
                .openings
                .iter()
                .map(|hole| format!("{} {}", hole.name, hole.area))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            client.wounds.len(),
            host.wounds.len(),
            "seed {seed}: as many wounds"
        );
        assert_eq!(
            holes(client.damage.as_ref().expect("damage")),
            holes(host.damage.as_ref().expect("damage")),
            "seed {seed}: the host's holes"
        );
        several += i32::from(host.wounds.len() > 1);
    }

    assert!(several > 0, "some with several wounds");
}

#[test]
fn a_sinking_too_fast_is_drawn_again() {
    let structure = steamer();
    let mut scenario = data::scenario("steamer_open_sea");
    scenario.sinks_after = 1500.0;
    let scenario = Arc::new(scenario);
    let sea = Arc::new(data::sea());
    for seed in 1..6 {
        let choice = MustSink::choose(
            &structure,
            &scenario,
            &SeedStreams::derive(seed, "sink"),
            &sea,
        );
        let timeline = choice.timeline.as_ref().expect("its timeline");
        assert!(
            choice.sure || timeline.end != TimelineEnd::Gone || timeline.gone_at >= 1500.0,
            "seed {seed}: gone at {} s",
            timeline.gone_at
        );
    }
}

#[test]
fn a_swell_comes_only_with_its_chance() {
    let mut scenario = SinkScenario {
        wave_height: Vec2::new(0.5, 2.0),
        ..SinkScenario::default()
    };
    let mut always = SeedStreams::derive(3, "sink");
    let mut before = SeedStreams::derive(3, "sink");
    assert_eq!(
        scenario.draw_wave_height(&mut always),
        before.randf_range(0.5, 2.0),
        "a chance of 1 draws as before"
    );
    scenario.swell_chance = 0.0;
    for seed in 1..20 {
        assert_eq!(
            scenario.draw_wave_height(&mut SeedStreams::derive(seed, "sink")),
            0.0,
            "calm"
        );
    }

    scenario.swell_chance = 0.5;
    let swells = (1..200)
        .filter(|&seed| scenario.draw_wave_height(&mut SeedStreams::derive(seed, "sink")) > 0.0)
        .count();
    assert!((60..140).contains(&swells), "about half: {swells} of 199");
}

#[test]
fn her_match_lasts_as_her_sinking_s_root_within_its_bounds() {
    let pacing = SinkPacing {
        length: 900.0,
        length_least: 0.5,
        length_most: 1.5,
        ..SinkPacing::default()
    };
    let gone = |seconds: f64| vec![seconds * 0.5, seconds];
    assert_eq!(
        pacing.length_of(&gone(3600.0), 0.0),
        900.0,
        "no typical: every one alike"
    );
    assert_eq!(
        pacing.length_of(&gone(2700.0), 2700.0),
        900.0,
        "typical: the length"
    );
    assert_eq!(
        pacing.length_of(&gone(675.0), 2700.0),
        450.0,
        "a quarter: half"
    );
    assert_eq!(
        pacing.length_of(&gone(60.0), 2700.0),
        450.0,
        "held at the least"
    );
    assert_eq!(
        pacing.length_of(&gone(60000.0), 2700.0),
        1350.0,
        "held at the most"
    );
    assert_eq!(
        pacing.length_of(&[-1.0; 2], 2700.0),
        900.0,
        "never gone: the length"
    );
}

#[test]
fn data_without_the_newer_fields_hashes_as_before() {
    let frozen = data::fixture_scenario("titanic_britannic_kea");
    let told = MatchConfig::describe(&frozen);
    for field in [
        "Causes=",
        "Wounds=",
        "SinksAfter=",
        "SwellChance=",
        "SinksTypically=",
    ] {
        assert!(!told.contains(field), "{field} told for data without it");
    }

    let ours = MatchConfig::describe(&data::scenario("titanic_open_sea"));
    assert!(
        ours.contains("Causes=") && ours.contains("SwellChance="),
        "told when set"
    );
}

#[test]
fn every_scenario_s_causes_are_sound() {
    for ship in [
        "barque",
        "ferry",
        "freighter",
        "steamer",
        "titanic",
        "trawler",
        "tug",
    ] {
        let scenario = data::scenario(&format!("{ship}_open_sea"));
        let bands = scenario.hit.as_ref().expect("her bands");
        assert!(!bands.causes.is_empty(), "{ship}: wounds drawn from causes");
        assert!(
            scenario.problems().is_empty(),
            "{ship}: {:?}",
            scenario.problems()
        );
        let told: Vec<&WoundCause> = bands.causes.iter().map(|cause| &**cause).collect();
        assert!(
            told.iter().all(|cause| !cause.told.is_empty()),
            "{ship}: each told"
        );
    }
}
