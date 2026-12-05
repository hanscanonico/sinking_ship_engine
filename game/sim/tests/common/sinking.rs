//! The sinking package's part of C#'s `TestData` (and the Godot tests' SimFixtures): the
//! data, fixtures, scenarios, hits and configs its tests load anew.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use sim::data::{DataFiles, ShipLoaders, SinkingLoaders};
use sim::sink_event::EventKind;
use sim::sinking::{HitBands, IcebergHit, SeaPhysics};
use sim::{BrawlRules, Fleet, MatchConfig, MatchRules, PropKinds, ShipLayout, SinkEvent};
use sim::{SinkKeyframe, SinkScenario};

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

/// SimFixtures.calm: a ship that never moves.
pub fn calm() -> SinkScenario {
    scenario_of(&[[0.0, 0.0, 0.0, 0.0]], 0.0)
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
        Arc::new(sinking.unwrap_or_else(calm)),
        0,
    )
}

/// TestData.PinnedSeed: a pinned seed by its name (tests/fixtures/pinned_seeds.json).
pub fn pinned_seed(name: &str) -> i64 {
    let path = fixture_root().join("pinned_seeds.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let value = sim::data::Json::parse(&text).unwrap_or_else(|error| panic!("{error}"));
    let seeds = value.field("seeds").expect("the pinned seeds");
    for pair in &seeds.items {
        if pair.items[0].text == name {
            return pair.items[1].text.parse().expect("a whole seed");
        }
    }

    panic!("no pinned seed called {name}");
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
