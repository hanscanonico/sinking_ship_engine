//! The deck's tests' share of C#'s `TestData` (P3), and `golden_text` re-exported.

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

pub fn root() -> String {
    data_root().to_string_lossy().into_owned()
}

pub fn rules() -> BrawlRules {
    BrawlRules::load_default(&root()).expect("the brawl's rules")
}

pub fn grid() -> Arc<IndexRules> {
    Arc::new(IndexRules::load_default(&root()).expect("the grid"))
}

/// Loaded anew, her props handed the data's kinds.
pub fn layout(name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(&root()).expect("the kinds"));
    let relative = format!("ships/{name}.json");
    let value = DataFiles::new(root()).file(&relative).expect(&relative);
    let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout.loosen(&kinds);
    layout
}

pub fn surfaces(layout: &Arc<ShipLayout>) -> Surfaces {
    Surfaces::new(Arc::clone(layout), Some(grid()), None)
}

pub fn platform_named(layout: &ShipLayout, platform_name: &str) -> i32 {
    layout
        .platforms
        .iter()
        .position(|platform| platform.name == platform_name)
        .map_or(Surfaces::NONE, |index| index as i32)
}

/// "" for a surface that is no platform.
pub fn name_of(layout: &ShipLayout, surface: i32) -> String {
    if surface < 0 || surface as usize >= layout.platforms.len() {
        return String::new();
    }

    layout.platforms[surface as usize].name.clone()
}

/// The steamer's hit in her open sea, worked out once a seed for every test.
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

/// Calm when no sinking is given; her funnels' falls placed.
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

pub fn match_pose(layout: &ShipLayout, sinking: Option<SinkScenario>) -> Arc<ShipPose> {
    match_schedule(layout, sinking, 1, None).pose_at(0)
}

/// Every prop where it starts, no railing broken.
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

/// The steamer's crate, its underside at `at`.
pub fn crate_at(at: Vec3) -> ShipProp {
    let mut made = layout("steamer").props[0].clone();
    made.pos = at;
    made
}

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

pub fn crated(crates: Vec<ShipProp>, layout: Option<ShipLayout>) -> ShipLayout {
    let mut loaded = layout.unwrap_or_else(|| self::layout("flat_deck"));
    loaded.props = crates;
    loaded
}
