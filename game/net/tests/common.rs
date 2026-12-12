//! What the net tests share: the C# `TestData` parts they read, over the game's data or, for
//! a test held to a number the reference pinned, its data as frozen (ADR 0117).

#![allow(dead_code, reason = "each test takes its own part of what they share")]

use net::{NetRules, SharedSource};
use sim::bonus_rules::BonusRules;
use sim::brawl_rules::BrawlRules;
use sim::data::rules_loaders::RulesLoaders;
use sim::data::{DataFiles, ShipLoaders};
use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::prop_kinds::PropKinds;
use sim::rect2::Rect2;
use sim::ship_bonus_spot::ShipBonusSpot;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_prop::ShipProp;
use sim::ship_room::ShipRoom;
use sim::sim_math::SimMath;
use sim::sink_event::{EventKind, SinkEvent};
use sim::sink_keyframe::SinkKeyframe;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::surfaces::Surfaces;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The game's data folder.
pub fn data_root() -> String {
    manifest_dir()
        .join("../../data")
        .to_string_lossy()
        .into_owned()
}

/// The Unity port's `Data/` as the sim's tests froze it (ADR 0117).
pub fn reference_root() -> String {
    manifest_dir()
        .join("../sim/tests/fixtures/reference")
        .to_string_lossy()
        .into_owned()
}

/// TestData.Layout: a ship's layout, whole and loaded anew, her props handed the data's kinds.
pub fn layout(root: &str, name: &str) -> ShipLayout {
    let kinds = Arc::new(PropKinds::load(root).expect("the kinds"));
    let relative = format!("ships/{name}.json");
    let value = DataFiles::new(root).file(&relative).expect(&relative);
    let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))
        .unwrap_or_else(|error| panic!("{error}"));
    layout.resource_name = name.to_string();
    layout
}

/// TestData.Calm: a ship that never moves.
pub fn calm() -> SinkScenario {
    SinkScenario {
        keyframes: vec![SinkKeyframe::default()],
        ..SinkScenario::default()
    }
}

/// TestData.Config: a match on a layout on a calm sea, as the data at a root has it.
pub fn config(root: &str, seats: i32, seed: i64, layout: ShipLayout) -> MatchConfig {
    config_with(root, seats, seed, layout, rules(root))
}

/// TestData.Config with the brawl's rules given.
pub fn config_with(
    root: &str,
    seats: i32,
    seed: i64,
    layout: ShipLayout,
    rules: BrawlRules,
) -> MatchConfig {
    MatchConfig::new(
        root,
        seed,
        seats,
        Arc::new(rules),
        Arc::new(layout),
        Arc::new(calm()),
        0,
    )
}

/// TestData.Rules: the brawl's rules, loaded anew.
pub fn rules(root: &str) -> BrawlRules {
    BrawlRules::load_default(root).expect("the brawl's rules")
}

/// TestData.Collapse: the platforms of a name collapsing at some seconds, a warning ahead.
pub fn collapse(at: f64, platform: &str, warning: f64) -> SinkEvent {
    SinkEvent {
        kind: EventKind::Collapse,
        at,
        platform: platform.to_string(),
        warning,
        ..Default::default()
    }
}

/// A snapshot record told whole: its keys in their order, every number to the bit, an int
/// and a long told apart (C#'s `SnapshotText.Told`).
pub fn told(record: &Snapshot) -> String {
    let mut text = String::new();
    tell_record(&mut text, record);
    text
}

/// A snapshot value told whole, as `told` tells a record's.
pub fn told_value(value: &SnapValue) -> String {
    let mut text = String::new();
    tell(&mut text, value);
    text
}

fn tell_record(text: &mut String, record: &Snapshot) {
    text.push('{');
    for (key, value) in record {
        text.push_str(key);
        text.push(':');
        tell(text, value);
        text.push(',');
    }

    text.push('}');
}

fn bits(number: f64) -> String {
    format!("{:016x}", number.to_bits())
}

fn tell(text: &mut String, value: &SnapValue) {
    match value {
        SnapValue::Records(records) => {
            text.push('[');
            for record in records.iter() {
                tell_record(text, record);
                text.push(',');
            }

            text.push(']');
        }
        SnapValue::Ints(whole) => {
            let joined: Vec<String> = whole.iter().map(i32::to_string).collect();
            write!(text, "ints[{}]", joined.join(",")).unwrap();
        }
        SnapValue::Amounts(amounts) => {
            text.push_str("amounts[");
            for amount in amounts.iter() {
                text.push_str(&bits(*amount));
                text.push(',');
            }

            text.push(']');
        }
        SnapValue::Vec3(vector) => {
            let (x, y, z) = (bits(vector.x), bits(vector.y), bits(vector.z));
            write!(text, "({x},{y},{z})").unwrap();
        }
        SnapValue::Double(number) => text.push_str(&bits(*number)),
        SnapValue::Int(number) => write!(text, "int {number}").unwrap(),
        SnapValue::Long(number) => write!(text, "long {number}").unwrap(),
        SnapValue::Bool(flag) => text.push_str(if *flag { "true" } else { "false" }),
        SnapValue::Name(name) => write!(text, "\"{name}\"").unwrap(),
    }
}

/// How long the fixtures that hold her still hold her (the sim's tests' `sims::HELD`): a sinking
/// over sooner would end the match then (ADR 0056).
pub const HELD: f64 = 3600.0;

/// TestData.ScenarioOf: a scenario from rows of at, sink, trim_deg, heel_deg.
pub fn scenario_of(rows: &[[f64; 4]]) -> SinkScenario {
    SinkScenario {
        keyframes: rows
            .iter()
            .map(|row| SinkKeyframe {
                at: row[0],
                sink: row[1],
                trim_deg: row[2],
                heel_deg: row[3],
                ..SinkKeyframe::default()
            })
            .collect(),
        ..SinkScenario::default()
    }
}

/// A scenario held at its last keyframe for HELD seconds (the sim's tests' `sinking::held`): a
/// match on it is not over before what the test plays has happened (ADR 0056).
pub fn held(mut scenario: SinkScenario) -> SinkScenario {
    if let Some(last) = scenario.keyframes.last() {
        if last.at < HELD {
            let mut kept = last.clone();
            kept.at = HELD;
            scenario.keyframes.push(kept);
        }
    }

    scenario
}

/// TestData.Config as the prediction's tests make it: a match on the game's data, on the flat
/// deck or a layout, on a calm sea or a sinking — held, as the sim's tests hold theirs.
pub fn match_config(
    seats: i32,
    sinking: Option<SinkScenario>,
    seed: i64,
    layout: Option<ShipLayout>,
) -> MatchConfig {
    let root = data_root();
    let layout = layout.unwrap_or_else(|| self::layout(&root, "flat_deck"));
    let sinking = held(sinking.unwrap_or_else(calm));
    MatchConfig::new(
        &root,
        seed,
        seats,
        Arc::new(rules(&root)),
        Arc::new(layout),
        Arc::new(sinking),
        0,
    )
}

/// The game's net rules, loaded anew.
pub fn net_rules() -> NetRules {
    NetRules::load_default(&data_root()).expect("the net rules")
}

/// Sims.Place: stands a seat at a point on whatever surface is under it, at rest, facing 0.
pub fn place(match_sim: &mut MatchSim, seat: i32, pos: Vec3) {
    let step = match_sim.config.rules.step_height;
    let surface = match_sim
        .surfaces
        .borrow()
        .under(pos.held(), step, Surfaces::NONE);
    let player = &mut match_sim.state.seats[seat as usize];
    player.pos = pos.held();
    player.vel = Vec3::ZERO;
    player.last_look = InputFrame::quantize_yaw(0.0);
    player.facing = InputFrame::yaw_angle(player.last_look);
    player.body = PlayerBody::Grounded;
    player.surface = surface;
}

/// Sims.Swim: puts a seat in the sea at a point, swimming at its depth.
pub fn swim(match_sim: &mut MatchSim, seat: i32, pos: Vec3) {
    place(match_sim, seat, pos);
    let sea = match_sim.pose().water_height(pos);
    let depth = match_sim.config.rules.swim_depth;
    let player = &mut match_sim.state.seats[seat as usize];
    player.pos = player.pos.with_y(sea - depth).held();
    player.body = PlayerBody::Swimming;
    player.surface = Surfaces::NONE;
}

/// Sims.LowDeck: the flat deck at a freeboard.
pub fn low_deck(freeboard: f64) -> ShipLayout {
    let mut made = layout(&data_root(), "flat_deck");
    made.freeboard = freeboard;
    made
}

/// Sims.Tilted: a ship held at a trim and a heel.
pub fn tilted(trim_deg: f64, heel_deg: f64) -> SinkScenario {
    scenario_of(&[
        [0.0, -10.0, trim_deg, heel_deg],
        [HELD, -10.0, trim_deg, heel_deg],
    ])
}

/// Sims.CalmUntil: a sea that stays calm until so many seconds in.
pub fn calm_until(seconds: f64) -> SinkScenario {
    scenario_of(&[[0.0, 0.0, 0.0, 0.0], [seconds, 0.0, 0.0, 0.0]])
}

/// TestData.Crate: a crate as the steamer carries them, its underside at a point.
pub fn crate_at(at: Vec3) -> ShipProp {
    let mut made = layout(&data_root(), "steamer").props[0].clone();
    made.pos = at;
    made
}

/// TestData.Crated: the flat deck carrying some crates.
pub fn crated(crates: Vec<ShipProp>) -> ShipLayout {
    let mut made = layout(&data_root(), "flat_deck");
    made.props = crates;
    made
}

/// TestData.BelowDecks(1): the flat deck with a hold under it aft, its floor 2 m down, its
/// bonus spot in its middle.
pub fn below_decks() -> ShipLayout {
    let mut made = layout(&data_root(), "flat_deck");
    made.rooms.clear();
    made.bonus_spots.clear();
    let area = Rect2::new(Vec2::new(-12.0, -3.0), Vec2::new(5.0, 6.0));
    made.platforms.push(ShipPlatform {
        name: "hold".into(),
        area,
        height: -2.0,
        ..ShipPlatform::default()
    });
    made.rooms.push(ShipRoom {
        name: "hold".into(),
        area,
        floor_height: -2.0,
        ..ShipRoom::default()
    });
    made.bonus_spots.push(ShipBonusSpot {
        point: Vec3::new(-9.5, -2.0, 0.0),
        room: 0,
    });
    made
}

/// TestData.BonusRulesOf(first): Double life alone, the first so many seconds in, then every 45 s.
pub fn bonus_rules_of(first: f64) -> BonusRules {
    let relative = "bonuses/double_life.json";
    let value = DataFiles::new(data_root())
        .file(relative)
        .expect("a bonus kind");
    let mut kind = RulesLoaders::read_bonus_kind(&value, relative).expect("a bonus kind");
    kind.resource_path = relative.to_string();
    BonusRules {
        kinds: vec![Arc::new(kind)],
        odds: vec![1.0],
        first,
        interval: 45.0,
        jitter: 0.0,
        ..BonusRules::default()
    }
}

/// A seat that walks along its stick while it is set, looking along its look, its buttons held.
#[derive(Clone, Debug, Default)]
pub struct Scripted {
    pub seat: i32,
    pub stick: Vec2,
    pub look_deg: f64,
    pub buttons: i32,
}

impl InputSource for Scripted {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let look = InputFrame::quantize_yaw(SimMath::deg_to_rad(self.look_deg));
        let stick = InputFrame::quantize(self.stick);
        Some(InputFrame::new(self.seat, tick, stick, self.buttons, look))
    }
}

/// A scripted seat a test steers while a match holds it: the share to steer, and the source.
pub fn scripted(seat: i32) -> (Arc<Mutex<Scripted>>, Box<dyn InputSource>) {
    let (shared, door) = SharedSource::of(Scripted {
        seat,
        ..Scripted::default()
    });
    (shared, Box::new(door))
}

/// A shared object, locked.
pub fn lock<T>(shared: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    shared.lock().expect("a share")
}

/// A snapshot's seats.
pub fn seats(snapshot: &Snapshot) -> &Arc<Vec<Arc<Snapshot>>> {
    sim::snapshot_field::field(snapshot, "seats").as_records()
}

/// A record's place.
pub fn pos(entry: &Snapshot) -> Vec3 {
    sim::snapshot_field::field(entry, "pos").as_vec3()
}
