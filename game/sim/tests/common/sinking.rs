//! The sinking package's part of C#'s `TestData` (and the Godot tests' SimFixtures).

#![allow(dead_code, reason = "each test takes its own part of what they share")]

use indexmap::IndexMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use sim::data::{DataFiles, ShipLoaders, SinkingLoaders};
use sim::ship_blocker::BlockerShape;
use sim::sink_event::EventKind;
use sim::sinking::must_sink::{Choice, MustSink};
use sim::sinking::{HitBands, IcebergHit, SeaPhysics};
use sim::{BrawlRules, Fleet, MatchConfig, MatchRules, PropKinds, ShipLayout, SinkEvent};
use sim::{IndexRules, Rect2, SeedStreams, SinkKeyframe, SinkScenario, SinkSchedule, Surfaces};
use sim::{Vec2, Vec3};

pub fn root() -> String {
    super::data_root().to_string_lossy().into_owned()
}

/// The Godot tests' fixtures (C#'s `sim/Core.Tests/Fixtures`).
pub fn fixture_root() -> PathBuf {
    super::manifest_dir().join("tests/fixtures")
}

pub fn hit(name: &str) -> IcebergHit {
    let file = format!("sinking/hits/{name}.json");
    let value = DataFiles::new(fixture_root()).file(&file).expect(&file);
    SinkingLoaders::read_iceberg_hit(&value, &file).unwrap_or_else(|error| panic!("{error}"))
}

/// SimFixtures.explicit_hit: `depth` under her waterline, `width` one even slit.
pub fn explicit_hit(
    side: i32,
    from: f64,
    to: f64,
    depth: f64,
    width: f64,
    bite: f64,
) -> IcebergHit {
    IcebergHit {
        side,
        start_x: from,
        length: to - from,
        depth_start: depth,
        depth_end: depth,
        width,
        bite,
        ..Default::default()
    }
}

pub fn fixture_scenario(name: &str) -> SinkScenario {
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(fixture_root());
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Its test-only ships the fixtures'.
pub fn fleet() -> Fleet {
    Fleet::new(
        &root(),
        Some(&fixture_root().join("ships").to_string_lossy()),
    )
}

pub fn fixture_layout(name: &str) -> ShipLayout {
    let file = format!("ships/{name}.json");
    let value = DataFiles::new(fixture_root()).file(&file).expect(&file);
    let kinds = Arc::new(PropKinds::new(&root()));
    let mut layout = ShipLoaders::read_ship_layout(&value, &file, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

pub fn layout(name: &str) -> ShipLayout {
    let file = format!("ships/{name}.json");
    let value = DataFiles::new(root()).file(&file).expect(&file);
    let kinds = Arc::new(PropKinds::new(&root()));
    let mut layout = ShipLoaders::read_ship_layout(&value, &file, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

pub fn rules() -> BrawlRules {
    BrawlRules::load_default(&root()).unwrap_or_else(|error| panic!("{error}"))
}

pub fn scenario(name: &str) -> SinkScenario {
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(root());
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// Its bands' one hit, the ported tests' seeds picked on (ADR 0146).
pub fn reference_scenario(name: &str) -> SinkScenario {
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(super::reference_root());
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
}

pub fn bands(scenario: &str) -> HitBands {
    let file = format!("sinking/{scenario}.json");
    let value = DataFiles::new(root()).file(&file).expect(&file);
    let hit = value.field("hit").expect("a hit");
    SinkingLoaders::read_hit_bands(hit, &format!("{file}.hit"))
        .unwrap_or_else(|error| panic!("{error}"))
}

pub fn sea() -> SeaPhysics {
    SeaPhysics::load_default(&root()).unwrap_or_else(|error| panic!("{error}"))
}

pub fn match_rules(name: &str) -> MatchRules {
    MatchRules::load(&root(), &format!("match/{name}.json"))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// SimFixtures.scenario: rows of at, sink, trim_deg, heel_deg.
pub fn scenario_of(rows: &[[f64; 4]], starts_at: f64) -> SinkScenario {
    SinkScenario {
        starts_at,
        keyframes: rows
            .iter()
            .map(|row| SinkKeyframe {
                at: row[0],
                sink: row[1],
                trim_deg: row[2],
                heel_deg: row[3],
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    }
}

/// SimFixtures.calm, held for sims::HELD s so a match plays on with one seat left (ADR 0056).
pub fn calm() -> SinkScenario {
    scenario_of(
        &[[0.0, 0.0, 0.0, 0.0], [super::sims::HELD, 0.0, 0.0, 0.0]],
        0.0,
    )
}

/// SimFixtures.lurch, unjittered (C# defaults: duration 3 s, warning 1 s).
pub fn lurch(at: f64, heel_deg: f64, duration: f64, warning: f64) -> SinkEvent {
    SinkEvent {
        kind: EventKind::Lurch,
        at,
        heel_deg,
        duration,
        warning,
        ..Default::default()
    }
}

/// SimFixtures.collapse, unjittered (C#'s default warning 3 s).
pub fn collapse(at: f64, platform: &str, warning: f64) -> SinkEvent {
    SinkEvent {
        kind: EventKind::Collapse,
        at,
        platform: platform.to_string(),
        warning,
        ..Default::default()
    }
}

/// SimFixtures.with_events.
pub fn with_events(mut scenario: SinkScenario, events: Vec<SinkEvent>) -> SinkScenario {
    scenario.events = events;
    scenario
}

/// SimFixtures.config: the flat deck and a calm sea unless given.
pub fn config(
    seats: i32,
    sinking: Option<SinkScenario>,
    seed: i64,
    layout: Option<ShipLayout>,
) -> MatchConfig {
    MatchConfig::new(
        &root(),
        seed,
        seats,
        Arc::new(rules()),
        Arc::new(layout.unwrap_or_else(|| self::layout("flat_deck"))),
        Arc::new(held(sinking.unwrap_or_else(calm))),
        0,
    )
}

/// Held at its last keyframe for sims::HELD s, so a match of one plays on (ADR 0056).
pub fn held(mut scenario: SinkScenario) -> SinkScenario {
    if scenario.is_physical() {
        return scenario;
    }

    if let Some(last) = scenario.keyframes.last() {
        if last.at < super::sims::HELD {
            let mut kept = last.clone();
            kept.at = super::sims::HELD;
            scenario.keyframes.push(kept);
        }
    }

    scenario
}

pub fn grid() -> Arc<IndexRules> {
    Arc::new(IndexRules::load_default(&root()).unwrap_or_else(|error| panic!("{error}")))
}

/// SimFixtures.match_hit: the steamer's, worked out once per seed for the whole binary.
pub fn match_hit(seed: i64) -> Arc<Choice> {
    static MATCH_HITS: OnceLock<Mutex<IndexMap<i64, Arc<Choice>>>> = OnceLock::new();
    let hits = MATCH_HITS.get_or_init(|| Mutex::new(IndexMap::new()));
    let mut hits = hits.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(hits.entry(seed).or_insert_with(|| {
        MustSink::choose(
            &Arc::new(super::flooding::structure("steamer")),
            &Arc::new(reference_scenario("steamer_open_sea")),
            &SeedStreams::derive(seed, "sink"),
            &Arc::new(sea()),
        )
    }))
}

/// TestData.MatchSchedule: as a match builds it, falls placed (C#'s default seed is 1).
pub fn match_schedule(
    layout: &Arc<ShipLayout>,
    sinking: Option<SinkScenario>,
    seed: i64,
    chosen: Option<Arc<Choice>>,
) -> SinkSchedule {
    let mut schedule = SinkSchedule::new(
        Arc::new(sinking.unwrap_or_else(calm)),
        layout.freeboard,
        Some(SeedStreams::derive(seed, "sink")),
        layout.structure.clone(),
        None,
        chosen,
        Some(root()),
    );
    schedule.place_falls(layout, rules().railing_height, &grid());
    schedule
}

/// SimFixtures.platform_named.
pub fn platform_named(layout: &ShipLayout, platform_name: &str) -> i32 {
    layout
        .platforms
        .iter()
        .position(|platform| platform.name == platform_name)
        .map_or(Surfaces::NONE, |index| index as i32)
}

/// TestData.SurfacePoints: platforms' and blockers' top corners, ramps' end edges.
pub fn surface_points(layout: &ShipLayout) -> Vec<Vec3> {
    let mut feet = Vec::new();
    let mut heights = Vec::new();
    for platform in &layout.platforms {
        feet.push(platform.area);
        heights.push(platform.height);
    }

    for blocker in &layout.blockers {
        let reach = Vec2::new(blocker.radius, blocker.radius).held();
        let corner = (blocker.centre - reach).held();
        feet.push(if blocker.shape == BlockerShape::Box {
            blocker.area
        } else {
            Rect2::new(corner, reach * 2.0)
        });
        heights.push(blocker.top);
    }

    let mut points = Vec::new();
    for (area, &height) in feet.iter().zip(&heights) {
        for corner in [
            area.position,
            area.end(),
            Vec2::new(area.position.x, area.end().y),
            Vec2::new(area.end().x, area.position.y),
        ] {
            points.push(Vec3::new(corner.x, height, corner.y).held());
        }
    }

    for ramp in &layout.ramps {
        for end in 0..2 {
            for corner in ramp.end_edge(end) {
                points.push(Vec3::new(corner.x, ramp.end_point(end).y, corner.y).held());
            }
        }
    }

    points
}

/// TestData.WeakChoice: steamer_weak's, worked out once per seed for the whole binary.
pub fn weak_choice(seed_name: &str) -> Arc<Choice> {
    static WEAK_CHOICES: OnceLock<Mutex<IndexMap<String, Arc<Choice>>>> = OnceLock::new();
    let choices = WEAK_CHOICES.get_or_init(|| Mutex::new(IndexMap::new()));
    let mut choices = choices
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(choices.entry(seed_name.to_string()).or_insert_with(|| {
        MustSink::choose(
            &Arc::new(super::flooding::fixture_structure("steamer_weak")),
            &Arc::new(reference_scenario("steamer_open_sea")),
            &SeedStreams::derive(pinned_seed(seed_name), "sink"),
            &Arc::new(sea()),
        )
    }))
}

/// TestData.BreakingSchedule: steamer_weak on her breaks_in_two seed, which parts her.
pub fn breaking_schedule(layout: &Arc<ShipLayout>) -> SinkSchedule {
    let scenario = reference_scenario("steamer_open_sea");
    match_schedule(
        layout,
        Some(scenario),
        pinned_seed("breaks_in_two"),
        Some(weak_choice("breaks_in_two")),
    )
}

pub fn weak() -> ShipLayout {
    fleet()
        .layout("steamer_weak")
        .unwrap_or_else(|error| panic!("{error}"))
        .expect("the weak hull")
}

/// TestData.Bake (SimFixtures.bake).
pub fn bake(hit: &IcebergHit, scale: f64) -> sim::sinking::SinkTimeline {
    let mut struck = hit.clone();
    struck.width = hit.width * scale;
    let structure = Arc::new(super::flooding::structure("steamer"));
    let scenario = reference_scenario("steamer_open_sea");
    let sea = Arc::new(sea());
    let damage = sim::sinking::HitMapper::map_explicit(
        &Arc::new(struck),
        &structure,
        scenario.hit.as_ref().expect("her bands"),
    );
    let stepper = sim::sinking::SinkStepper::new(structure, damage, Arc::clone(&sea));
    sim::sinking::SinkTimeline::bake(sim::shared::Shared::new(stepper), &sea, scenario.bake_cap)
}

/// TestData.PinnedSeed.
pub fn pinned_seed(name: &str) -> i64 {
    let file = "pinned_seeds.json";
    let value = DataFiles::new(fixture_root()).file(file).expect(file);
    let seeds = value.field("seeds").expect("its seeds");
    seeds
        .items
        .iter()
        .find(|pair| pair.items[0].text == name)
        .map(|pair| pair.items[1].text.parse().expect("a whole number"))
        .unwrap_or_else(|| panic!("no pinned seed called {name}"))
}

/// Sims.Breaking: steamer_weak on her breaks_in_two seed, with no countdown.
pub fn breaking(seats: i32, bonus_rules: Option<Arc<sim::BonusRules>>) -> MatchConfig {
    let rules = Arc::new(match_rules("default"));
    let mut made = MatchConfig::from_rules(
        &rules,
        pinned_seed("breaks_in_two"),
        seats,
        "steamer_weak",
        Some(&fleet()),
    );
    made.countdown_ticks = 0;
    made.bonus_rules = bonus_rules;
    made.scenario = Arc::new(reference_scenario("steamer_open_sea"));
    baked_once(&mut made);
    made
}

/// Her sinking baked by the first config of her data, ship, seed and scenario, then taken.
pub fn baked_once(config: &mut MatchConfig) {
    use std::hash::{DefaultHasher, Hash, Hasher};
    static CHOSEN: OnceLock<Mutex<IndexMap<u64, Arc<Choice>>>> = OnceLock::new();
    if !config.scenario.is_physical() || config.ship.structure.is_none() {
        return;
    }

    let mut key = DefaultHasher::new();
    (&config.data_root, config.match_seed).hash(&mut key);
    MatchConfig::describe(&*config.ship).hash(&mut key);
    MatchConfig::describe(&*config.scenario).hash(&mut key);
    let key = key.finish();
    let chosen = CHOSEN.get_or_init(Default::default);
    let kept = chosen
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&key)
        .cloned();
    match kept {
        Some(kept) => assert!(config.take_sinking(kept), "nothing under way yet"),
        None => {
            if let Some(baked) = config.sinking() {
                chosen
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(key, baked);
            }
        }
    }
}

/// TestData.AfterParting: -1 when she never parts.
pub fn after_parting(schedule: &sim::SinkSchedule, seconds: f64) -> i32 {
    let timeline = schedule.timeline().expect("a physical sinking");
    for happened in &timeline.events {
        if happened.kind == sim::sinking::sink_timeline::EventKind::Parted {
            return schedule.physics_tick(happened.seconds) + sim::Ticks::from_seconds(seconds);
        }
    }

    -1
}
