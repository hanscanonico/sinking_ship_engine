//! P5's test helpers: C#'s `HeldPose` and `GraphWalks`.

use super::{deck, sims, sinking};
use indexmap::IndexMap;
use sim::ai::walk_graph::Portal;
use sim::ai::{BotProfile, WalkGraph};
use sim::basis::Basis;
use sim::match_sim::MatchSim;
use sim::seed_streams::SeedStreams;
use sim::sim_rng::SimRng;
use sim::sink_scenario::SinkScenario;
use sim::sink_schedule::SinkScheduleHooks;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::surfaces::Surfaces;
use sim::transform3d::Transform3D;
use sim::{Shared, ShipLayout, ShipPose, SinkSchedule, Ticks, Vec2, Vec3};
use std::sync::Arc;

struct Held(ShipPose);

impl SinkScheduleHooks for Held {
    fn posed(&self, _schedule: &SinkSchedule, _tick: i32) -> Option<ShipPose> {
        Some(self.0.clone())
    }
}

pub fn held_schedule(pose: &ShipPose) -> SinkSchedule {
    SinkSchedule::new(
        Arc::new(sims::calm()),
        0.0,
        Some(SimRng::new(0)),
        None,
        None,
        None,
        None,
    )
    .with_hooks(Arc::new(Held(pose.clone())))
}

pub fn hold(match_sim: &mut MatchSim, pose: &Arc<ShipPose>) {
    match_sim.schedule = Arc::new(held_schedule(pose));
    match_sim
        .surfaces
        .borrow_mut()
        .honour(pose, None, None, false);
}

/// `waters`: a cell's ship-local water height, then any pocket's air in metres of sea over 1 atm.
pub fn flooded(layout: &ShipLayout, sea: f64, waters: &IndexMap<&str, Vec<f64>>) -> Arc<ShipPose> {
    let origin = -sea;
    let mut pose = ShipPose::new(
        layout.freeboard + sea,
        0.0,
        0.0,
        Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, origin, 0.0).held()),
    );
    let structure = Arc::clone(layout.structure.as_ref().expect("a structure"));
    let physics = sinking::sea();
    let atmosphere = physics.air_pressure / (physics.sea_density * physics.gravity);
    pose.cells = Some(Arc::new(CellMap::new(Arc::clone(&structure))));
    let mut levels = Vec::new();
    let mut pockets = Vec::new();
    for cell in &structure.cells {
        let water = waters
            .get(cell.name.as_str())
            .cloned()
            .unwrap_or_else(|| vec![cell.low.y]);
        levels.push(water[0] + origin);
        pockets.push(if water.len() > 1 {
            atmosphere + water[1]
        } else {
            0.0
        });
    }

    pose.levels = levels;
    pose.pockets = pockets;
    Arc::new(pose)
}

pub fn room(layout: &ShipLayout, room_name: &str) -> i32 {
    layout
        .rooms
        .iter()
        .position(|room| room.name == room_name)
        .map_or(WalkGraph::NONE, |index| index as i32)
}

pub fn platform_named(layout: &ShipLayout, name: &str) -> i32 {
    layout
        .platforms
        .iter()
        .position(|platform| platform.name == name)
        .unwrap_or_else(|| panic!("no platform {name}")) as i32
}

pub fn dry(layout: &ShipLayout) -> Arc<ShipPose> {
    flooded(layout, -layout.freeboard, &IndexMap::new())
}

/// The same pose with her rooms in it, no water in any: a plain scenario's is all sea.
pub fn dry_within(layout: &ShipLayout, pose: &ShipPose) -> Arc<ShipPose> {
    let structure = layout.structure.as_ref().expect("a structure");
    let mut made = pose.clone();
    made.levels = vec![-100.0; structure.cells.len()];
    made.pockets = vec![0.0; structure.cells.len()];
    made.cells = Some(Arc::new(CellMap::new(Arc::clone(structure))));
    Arc::new(made)
}

pub fn graph_of(layout: &Arc<ShipLayout>) -> Shared<WalkGraph> {
    let surfaces = Shared::new(deck::surfaces(layout));
    Shared::new(WalkGraph::new(
        Arc::clone(layout),
        surfaces,
        Arc::new(deck::rules()),
    ))
}

/// Seat 0 steered by the graph alone: the zones it passed through, and whether it crawled.
pub fn walk(
    match_sim: &mut MatchSim,
    graph: &Shared<WalkGraph>,
    goal: i32,
    seconds: f64,
) -> (Vec<i32>, bool) {
    let calm = match_sim.pose();
    let rules = deck::rules();
    let mut passed: Vec<i32> = Vec::new();
    let mut crawled = false;
    for _ in 0..Ticks::from_seconds(seconds) {
        let (pos, surface) = {
            let walker = &match_sim.state.seats[0];
            (walker.pos, walker.surface)
        };
        let zone = graph.borrow().zone_at(pos, surface);
        if zone != WalkGraph::NONE && passed.last() != Some(&zone) {
            passed.push(zone);
        }

        crawled = crawled || rules.height_at(&match_sim.surfaces.borrow(), pos) < rules.body_height;
        if zone == goal && !match_sim.surfaces.borrow().is_ramp(surface) {
            break;
        }

        let toward = graph.borrow_mut().steer(pos, surface, goal, &calm);
        let move_ = match toward.first() {
            Some(point) => Vec2::new(point.x - pos.x, point.z - pos.z).normalized(),
            None => Vec2::ZERO,
        };
        sims::step_frame(match_sim, sims::frame(0, move_, 0, f64::NAN), 1);
    }

    (passed, crawled)
}

/// MatchRunner's stepping, kept open so a test can read the bot and change the sim between ticks.
pub struct BotMatch {
    pub sim: MatchSim,
    pub bot: sim::ai::BotInputSource,
}

impl BotMatch {
    pub fn new(sim: MatchSim, profile: Arc<BotProfile>) -> Self {
        let bot = sim::ai::BotInputSource::new(0, profile, Arc::clone(&sim.config), None);
        Self::of(sim, bot)
    }

    pub fn of(mut sim: MatchSim, mut bot: sim::ai::BotInputSource) -> Self {
        let snapshot = sim.snapshot();
        bot.observe(&snapshot, &sim.pose());
        BotMatch { sim, bot }
    }

    pub fn step(&mut self) {
        self.step_events();
    }

    pub fn step_events(&mut self) -> Vec<sim::SimEvent> {
        if self.sim.is_over() {
            return Vec::new();
        }

        let tick = self.sim.state.tick;
        let mut frames = vec![None; self.sim.config.seats as usize];
        frames[0] = self.bot.next_frame(tick);
        let events = self.sim.step(&frames);
        let snapshot = self.sim.snapshot();
        self.bot.observe(&snapshot, &self.sim.pose());
        events
    }

    pub fn seat(&self) -> &sim::PlayerState {
        &self.sim.state.seats[0]
    }

    pub fn run(&mut self, ticks: i32) {
        for _ in 0..ticks {
            self.step();
        }
    }

    /// Whether `done` said so within the seconds.
    pub fn until(&mut self, seconds: f64, mut done: impl FnMut(&MatchSim) -> bool) -> bool {
        for _ in 0..Ticks::from_seconds(seconds) {
            self.step();
            if done(&self.sim) {
                return true;
            }
        }

        false
    }
}

/// Of no temper, so that a seat's number changes nothing.
pub fn tier(name: &str) -> BotProfile {
    let mut tier = BotProfile::for_tier(&deck::root(), name)
        .unwrap()
        .unwrap_or_else(|| panic!("the {name} bot"));
    tier.temper_spread = 0.0;
    tier
}

/// For tests of how a bot gets to a seat, not whether it would (ADR 0056).
pub fn goes_at_anyone(mut profile: BotProfile) -> BotProfile {
    profile.survival_hunt_scale = 1.0;
    profile.wander_weight = 0.0;
    profile
}

pub fn seat_of(seen: &Snapshot, seat: i32) -> Arc<Snapshot> {
    let Some(SnapValue::Records(seats)) = seen.get("seats") else {
        panic!("a snapshot's seats are records");
    };
    Arc::clone(&seats[seat as usize])
}

pub fn bot() -> Arc<BotProfile> {
    Arc::new(tier("normal"))
}

/// C#'s `WalkGraphTests.Schedule`: no structure of hers.
pub fn schedule_of(layout: &ShipLayout, scenario: SinkScenario) -> SinkSchedule {
    SinkSchedule::new(
        Arc::new(scenario),
        layout.freeboard,
        Some(SeedStreams::derive(1, "sink")),
        None,
        None,
        None,
        Some(deck::root()),
    )
}

pub fn pose_of(layout: &ShipLayout, scenario: SinkScenario) -> Arc<ShipPose> {
    schedule_of(layout, scenario).pose_at(0)
}

/// The C# tests hand the graph and themselves one Surfaces.
pub fn graph_over(layout: &Arc<ShipLayout>) -> (Shared<Surfaces>, Shared<WalkGraph>) {
    let surfaces = Shared::new(deck::surfaces(layout));
    let graph = Shared::new(WalkGraph::new(
        Arc::clone(layout),
        surfaces.clone(),
        Arc::new(deck::rules()),
    ));
    (surfaces, graph)
}

pub fn zones_on(route: &[Portal]) -> Vec<i32> {
    route.iter().map(|leg| leg.to_zone).collect()
}

/// C# compares the graph's own objects; here their debug text.
pub fn same_legs(one: &[Portal], other: &[Portal]) -> bool {
    format!("{one:?}") == format!("{other:?}")
}
