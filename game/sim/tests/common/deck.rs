//! What the deck's tests share (P3): the parts of `TestData` that load a ship and her
//! surfaces from the data, and the C# tests' `GoldenText` (`golden_text`), re-exported here.

use std::sync::{Arc, Mutex, OnceLock};

use indexmap::IndexMap;
use sim::data::{DataFiles, ShipLoaders};
use sim::sinking::must_sink::{Choice, MustSink};
use sim::{
    BrawlRules, IndexRules, PropKinds, PropState, SeedStreams, ShipLayout, ShipPose, ShipProp,
    SinkScenario, SinkSchedule, Surfaces, Vec3,
};

use super::data_root;

#[allow(
    unused_imports,
    reason = "each test takes its own part of what they share"
)]
pub use super::golden_text::{near, near_all, number, numbers, same, same_all, single, words};

/// The data folder, as the loaders take it.
pub fn root() -> String {
    data_root().to_string_lossy().into_owned()
}

/// TestData.Rules: the brawl's rules as the data has them, loaded anew.
pub fn rules() -> BrawlRules {
    BrawlRules::load_default(&root()).expect("the brawl's rules")
}

/// TestData.Grid: the spatial indexes' cells as the data has them.
pub fn grid() -> Arc<IndexRules> {
    Arc::new(IndexRules::load_default(&root()).expect("the grid"))
}

/// TestData.Layout: a ship's layout, whole and loaded anew, her props handed the data's kinds.
pub fn layout(name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(&root()).expect("the kinds"));
    let relative = format!("ships/{name}.json");
    let value = DataFiles::new(root()).file(&relative).expect(&relative);
    let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// TestData.Surfaces: a ship's Surfaces over a layout, on the data's grid.
pub fn surfaces(layout: &Arc<ShipLayout>) -> Surfaces {
    Surfaces::new(Arc::clone(layout), Some(grid()), None)
}

/// TestData.PlatformNamed: the first platform of a name, or Surfaces::NONE.
pub fn platform_named(layout: &ShipLayout, platform_name: &str) -> i32 {
    layout
        .platforms
        .iter()
        .position(|platform| platform.name == platform_name)
        .map_or(Surfaces::NONE, |index| index as i32)
}

/// TestData.NameOf: a surface's platform's name, or "" for any other surface.
pub fn name_of(layout: &ShipLayout, surface: i32) -> String {
    if surface < 0 || surface as usize >= layout.platforms.len() {
        return String::new();
    }

    layout.platforms[surface as usize].name.clone()
}

/// TestData.MatchHit: the steamer's match hit of a seed in her open sea, as the must-sink rule
/// chooses it; worked out once a seed for every test that reads it.
pub fn match_hit(seed: i64) -> Arc<Choice> {
    static HITS: OnceLock<Mutex<IndexMap<i64, Arc<Choice>>>> = OnceLock::new();
    let hits = HITS.get_or_init(|| Mutex::new(IndexMap::new()));
    let mut hits = hits.lock().expect("the match hits");
    let chosen = hits.entry(seed).or_insert_with(|| {
        MustSink::choose(
            &Arc::new(super::flooding::structure("steamer")),
            &Arc::new(super::sinking::scenario("steamer_open_sea")),
            &SeedStreams::derive(seed, "sink"),
            &Arc::new(super::sinking::sea()),
        )
    });
    Arc::clone(chosen)
}

/// TestData.MatchSchedule: the schedule a match of a seed makes of a layout and a sinking —
/// calm, when none is given — its funnels' falls placed on her decks.
pub fn match_schedule(
    layout: &ShipLayout,
    sinking: Option<SinkScenario>,
    seed: i64,
    chosen: Option<Arc<Choice>>,
) -> SinkSchedule {
    let mut schedule = SinkSchedule::new(
        Arc::new(sinking.unwrap_or_else(super::sinking::calm)),
        layout.freeboard,
        Some(SeedStreams::derive(seed, "sink")),
        layout.structure.clone(),
        None,
        chosen,
        Some(root()),
    );
    schedule.place_falls(&Arc::new(layout.clone()), rules().railing_height, &grid());
    schedule
}

/// TestData.MatchPose: the pose such a match starts in.
pub fn match_pose(layout: &ShipLayout, sinking: Option<SinkScenario>) -> Arc<ShipPose> {
    match_schedule(layout, sinking, 1, None).pose_at(0)
}

/// TestData.MatchSurfaces: a layout's Surfaces as a match makes them and honours them at a
/// pose: every prop stood where it starts, no railing broken.
pub fn match_surfaces(layout: &Arc<ShipLayout>, pose: &Arc<ShipPose>) -> Surfaces {
    let mut made = surfaces(layout);
    made.honour(
        pose,
        Some(&[]),
        Some(&PropState::from_layout(layout)),
        false,
    );
    made
}

/// TestData.Crate: a crate as the steamer carries them, its underside at a point.
pub fn crate_at(at: Vec3) -> ShipProp {
    let mut made = layout("steamer").props[0].clone();
    made.pos = at;
    made
}

/// TestData.Lifebuoy: a ring as the data's kind makes one, hung on a railing's span or none.
pub fn lifebuoy(at: Vec3, railing: i32) -> ShipProp {
    let kinds = Arc::new(PropKinds::new(&root()));
    let kind = kinds.named("lifebuoy").expect("the lifebuoy kind");
    ShipProp {
        kinds: Some(Arc::clone(&kinds)),
        kind: "lifebuoy".into(),
        railing,
        pos: at,
        radius: kind.radius,
        height: kind.height,
        mass: 2.5,
        grip_angle_deg: 20.0,
        friction: 3.0,
        ..ShipProp::default()
    }
}

/// TestData.Crated: the flat deck — or a layout — carrying some crates.
pub fn crated(crates: Vec<ShipProp>, layout: Option<ShipLayout>) -> ShipLayout {
    let mut loaded = layout.unwrap_or_else(|| self::layout("flat_deck"));
    loaded.props = crates;
    loaded
}
