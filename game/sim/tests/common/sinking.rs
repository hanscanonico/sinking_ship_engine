//! The sinking package's part of C#'s `TestData` (and the Godot tests' SimFixtures): the
//! data, fixtures, scenarios, hits and configs its tests load anew.

#![allow(dead_code)]

use std::collections::HashMap;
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

/// The Data folder, as a path the loaders take.
pub fn root() -> String {
    super::data_root().to_string_lossy().into_owned()
}

/// The Godot tests' fixtures (C#'s `sim/Core.Tests/Fixtures`): `tests/fixtures`.
pub fn fixture_root() -> PathBuf {
    super::manifest_dir().join("tests/fixtures")
}

/// A fixture hit (tests/fixtures/sinking/hits/NAME), loaded anew.
pub fn hit(name: &str) -> IcebergHit {
    let file = format!("sinking/hits/{name}.json");
    let value = DataFiles::new(fixture_root()).file(&file).expect(&file);
    SinkingLoaders::read_iceberg_hit(&value, &file).unwrap_or_else(|error| panic!("{error}"))
}

/// SimFixtures.explicit_hit: the explicit hit on the steamer's side from one x to another
/// along her, a depth under her waterline, a width as one even slit, biting in.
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

/// A fixture scenario (tests/fixtures/sinking/NAME), loaded anew.
pub fn fixture_scenario(name: &str) -> SinkScenario {
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(fixture_root());
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The fleet of the Data folder, its test-only ships the fixtures'.
pub fn fleet() -> Fleet {
    Fleet::new(
        &root(),
        Some(&fixture_root().join("ships").to_string_lossy()),
    )
}

/// A test-only ship's layout (tests/fixtures/ships/NAME), whole and loaded anew.
pub fn fixture_layout(name: &str) -> ShipLayout {
    let file = format!("ships/{name}.json");
    let value = DataFiles::new(fixture_root()).file(&file).expect(&file);
    let kinds = Arc::new(PropKinds::new(&root()));
    let mut layout = ShipLoaders::read_ship_layout(&value, &file, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// A ship's layout, whole and loaded anew, her props handed the kinds of the Data folder.
pub fn layout(name: &str) -> ShipLayout {
    let file = format!("ships/{name}.json");
    let value = DataFiles::new(root()).file(&file).expect(&file);
    let kinds = Arc::new(PropKinds::new(&root()));
    let mut layout = ShipLoaders::read_ship_layout(&value, &file, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// The brawl's rules as the Data folder has them, loaded anew.
pub fn rules() -> BrawlRules {
    BrawlRules::load_default(&root()).unwrap_or_else(|error| panic!("{error}"))
}

/// A sinking scenario, loaded anew, by its file's name under Data/sinking.
pub fn scenario(name: &str) -> SinkScenario {
    let file = format!("sinking/{name}.json");
    let files = DataFiles::new(root());
    let value = files.file(&file).expect(&file);
    SinkingLoaders::read_sink_scenario(&value, &file, Some(&files))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// A sinking scenario's hit bands, loaded anew.
pub fn bands(scenario: &str) -> HitBands {
    let file = format!("sinking/{scenario}.json");
    let value = DataFiles::new(root()).file(&file).expect(&file);
    let hit = value.field("hit").expect("a hit");
    SinkingLoaders::read_hit_bands(hit, &format!("{file}.hit"))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The sea's constants, loaded anew.
pub fn sea() -> SeaPhysics {
    SeaPhysics::load_default(&root()).unwrap_or_else(|error| panic!("{error}"))
}

/// The match rules of a file under Data/match, loaded anew.
pub fn match_rules(name: &str) -> MatchRules {
    MatchRules::load(&root(), &format!("match/{name}.json"))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// SimFixtures.scenario: a scenario from rows of at, sink, trim_deg, heel_deg.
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

/// SimFixtures.calm: a ship that never moves — held so for sims::HELD seconds, so a match on her
/// plays on with one seat left (every match is played for survival, ADR 0056).
pub fn calm() -> SinkScenario {
    scenario_of(
        &[[0.0, 0.0, 0.0, 0.0], [super::sims::HELD, 0.0, 0.0, 0.0]],
        0.0,
    )
}

/// SimFixtures.lurch: a lurch at some seconds swinging the heel by so many degrees and back
/// over a duration, telegraphed a warning ahead, unjittered (C# defaults 3 s and 1 s).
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

/// SimFixtures.collapse: the platforms called a name collapsing at some seconds, telegraphed
/// a warning ahead, unjittered (C#'s default warning 3 s).
pub fn collapse(at: f64, platform: &str, warning: f64) -> SinkEvent {
    SinkEvent {
        kind: EventKind::Collapse,
        at,
        platform: platform.to_string(),
        warning,
        ..Default::default()
    }
}

/// SimFixtures.with_events: a scenario with some events.
pub fn with_events(mut scenario: SinkScenario, events: Vec<SinkEvent>) -> SinkScenario {
    scenario.events = events;
    scenario
}

/// SimFixtures.config: a match on the flat deck, or on a layout when one is given, on a calm
/// sea unless a sinking is.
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

/// A scenario of keyframes held at its last for sims::HELD seconds: every match is played for
/// survival (ADR 0056), over once one seat is left and her sinking is, so a match of one on a
/// fixture over in seconds would end in seconds — before what the test plays has happened. One
/// the physics sinks is left as it is: her timeline says when she is over.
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

/// The spatial indexes' cells as the Data folder has them.
pub fn grid() -> Arc<IndexRules> {
    Arc::new(IndexRules::load_default(&root()).unwrap_or_else(|error| panic!("{error}")))
}

/// SimFixtures.match_hit: the steamer's match hit on a seed in her open sea, as the must-sink
/// rule chooses it; worked out once per seed for every test of the binary.
pub fn match_hit(seed: i64) -> Arc<Choice> {
    static MATCH_HITS: OnceLock<Mutex<HashMap<i64, Arc<Choice>>>> = OnceLock::new();
    let hits = MATCH_HITS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut hits = hits.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(hits.entry(seed).or_insert_with(|| {
        MustSink::choose(
            &Arc::new(super::flooding::structure("steamer")),
            &Arc::new(scenario("steamer_open_sea")),
            &SeedStreams::derive(seed, "sink"),
            &Arc::new(sea()),
        )
    }))
}

/// TestData.MatchSchedule: a layout's schedule as a match builds it — on her structure, the
/// Data folder's sea, a choice when given, her funnels' falls placed — calm unless a sinking
/// is (C#'s default seed is 1).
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

/// SimFixtures.platform_named: the index of a layout's platform by its name.
pub fn platform_named(layout: &ShipLayout, platform_name: &str) -> i32 {
    layout
        .platforms
        .iter()
        .position(|platform| platform.name == platform_name)
        .map_or(Surfaces::NONE, |index| index as i32)
}

/// TestData.SurfacePoints: the corners of every surface of a layout — each platform's and
/// blocker's top, each ramp's end edges — at their heights.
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

/// TestData.WeakChoice: the weak hull's (steamer_weak) match hit on a pinned seed in her open
/// sea, as the must-sink rule chooses it; worked out once per seed for every test of the binary.
pub fn weak_choice(seed_name: &str) -> Arc<Choice> {
    static WEAK_CHOICES: OnceLock<Mutex<HashMap<String, Arc<Choice>>>> = OnceLock::new();
    let choices = WEAK_CHOICES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut choices = choices
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(choices.entry(seed_name.to_string()).or_insert_with(|| {
        MustSink::choose(
            &Arc::new(super::flooding::fixture_structure("steamer_weak")),
            &Arc::new(scenario("steamer_open_sea")),
            &SeedStreams::derive(pinned_seed(seed_name), "sink"),
            &Arc::new(sea()),
        )
    }))
}

/// TestData.BreakingSchedule (SimFixtures.breaking's schedule): the weak hull's match on her
/// pinned breaks_in_two seed, which parts her in two, as a MatchConfig of hers has its schedule
/// — over a layout of hers.
pub fn breaking_schedule(layout: &Arc<ShipLayout>) -> SinkSchedule {
    let scenario = fleet()
        .scenario("steamer_weak")
        .unwrap_or_else(|error| panic!("{error}"))
        .expect("her scenario");
    match_schedule(
        layout,
        Some(scenario),
        pinned_seed("breaks_in_two"),
        Some(weak_choice("breaks_in_two")),
    )
}

/// The weak hull's layout, as the fleet has it.
pub fn weak() -> ShipLayout {
    fleet()
        .layout("steamer_weak")
        .unwrap_or_else(|error| panic!("{error}"))
        .expect("the weak hull")
}

/// TestData.Bake (SimFixtures.bake): the bake of an explicit hit on the steamer, its width
/// scaled.
pub fn bake(hit: &IcebergHit, scale: f64) -> sim::sinking::SinkTimeline {
    let mut struck = hit.clone();
    struck.width = hit.width * scale;
    let structure = Arc::new(super::flooding::structure("steamer"));
    let scenario = scenario("steamer_open_sea");
    let sea = Arc::new(sea());
    let damage = sim::sinking::HitMapper::map_explicit(
        &Arc::new(struck),
        &structure,
        scenario.hit.as_ref().expect("her bands"),
    );
    let stepper = sim::sinking::SinkStepper::new(structure, damage, Arc::clone(&sea));
    sim::sinking::SinkTimeline::bake(sim::shared::Shared::new(stepper), &sea, scenario.bake_cap)
}

/// TestData.PinnedSeed: a pinned seed by its name (tests/fixtures/pinned_seeds.json).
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

/// Sims.Breaking: a match of the weak hull on her pinned breaks_in_two seed, which parts her in
/// two (MatchConfig.FromRules on steamer_weak), with no countdown.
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
    made
}

/// TestData.AfterParting: the tick some seconds after a schedule's hull first parts; -1 when it
/// never does.
pub fn after_parting(schedule: &sim::SinkSchedule, seconds: f64) -> i32 {
    let timeline = schedule.timeline().expect("a physical sinking");
    for happened in &timeline.events {
        if happened.kind == sim::sinking::sink_timeline::EventKind::Parted {
            return schedule.physics_tick(happened.seconds) + sim::Ticks::from_seconds(seconds);
        }
    }

    -1
}
