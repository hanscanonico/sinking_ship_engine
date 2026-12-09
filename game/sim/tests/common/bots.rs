//! P5's test helpers: C#'s `HeldPose` (a sinking held at one pose) and `GraphWalks` (a room by
//! its name, and a body walked by the walk graph alone).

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
use sim::surfaces::Surfaces;
use sim::transform3d::Transform3D;
use sim::{Shared, ShipLayout, ShipPose, SinkSchedule, Ticks, Vec2, Vec3};
use std::sync::Arc;

/// C#'s `HeldPose`: a schedule whose every tick is one pose.
struct Held(ShipPose);

impl SinkScheduleHooks for Held {
    fn posed(&self, _schedule: &SinkSchedule, _tick: i32) -> Option<ShipPose> {
        Some(self.0.clone())
    }
}

/// A schedule held at a pose (C#'s `new HeldPose(pose)`).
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

/// A match's sinking held at a pose, its surfaces honouring it (C#'s `HeldPose.Hold`).
pub fn hold(match_sim: &mut MatchSim, pose: &Arc<ShipPose>) {
    match_sim.schedule = Arc::new(held_schedule(pose));
    match_sim
        .surfaces
        .borrow_mut()
        .honour(pose, None, None, false);
}

/// A layout level, sunk until the sea stands so many metres over her main deck: each cell named
/// in the waters holds water up to the ship-local height its entry gives first, and with a
/// second, a pocket over it whose air stands that many metres of sea over the atmosphere's;
/// every other cell is dry (C#'s `HeldPose.Flooded`).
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

/// A layout's room by its name, or WalkGraph.None.
pub fn room(layout: &ShipLayout, room_name: &str) -> i32 {
    layout
        .rooms
        .iter()
        .position(|room| room.name == room_name)
        .map_or(WalkGraph::NONE, |index| index as i32)
}

/// A layout's platform by its name (C#'s `TestData.PlatformNamed`).
pub fn platform_named(layout: &ShipLayout, name: &str) -> i32 {
    layout
        .platforms
        .iter()
        .position(|platform| platform.name == name)
        .unwrap_or_else(|| panic!("no platform {name}")) as i32
}

/// A layout level and dry, as the physics has her before the hit.
pub fn dry(layout: &ShipLayout) -> Arc<ShipPose> {
    flooded(layout, -layout.freeboard, &IndexMap::new())
}

/// A layout's walk graph over Surfaces of its own.
pub fn graph_of(layout: &Arc<ShipLayout>) -> Shared<WalkGraph> {
    let surfaces = Shared::new(deck::surfaces(layout));
    Shared::new(WalkGraph::new(
        Arc::clone(layout),
        surfaces,
        Arc::new(deck::rules()),
    ))
}

/// Seat 0 of a sim walks a graph's steer points toward a goal for up to so many seconds, or
/// until it stands in that zone off any ramp; returns the zones it passed through, in order,
/// and whether it crawled on the way.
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

/// A bot at seat 0 and every other seat idle, stepped as MatchRunner steps them (asked in seat
/// order, then shown each snapshot and the pose at it): here so that a test can read the bot and
/// change the sim between ticks, as the C# reads its source and the sim the runner holds.
pub struct BotMatch {
    pub sim: MatchSim,
    pub bot: sim::ai::BotInputSource,
}

impl BotMatch {
    /// C#'s `new MatchRunner(sim, { bot, new InputSource(), ... })`: the bot is shown the first
    /// snapshot.
    pub fn new(sim: MatchSim, profile: Arc<BotProfile>) -> Self {
        let bot = sim::ai::BotInputSource::new(0, profile, Arc::clone(&sim.config), None);
        Self::of(sim, bot)
    }

    /// The same, of a bot made already (floors of its own, a brain set beforehand).
    pub fn of(mut sim: MatchSim, mut bot: sim::ai::BotInputSource) -> Self {
        let snapshot = sim.snapshot();
        bot.observe(&snapshot, &sim.pose());
        BotMatch { sim, bot }
    }

    /// MatchRunner.Step.
    pub fn step(&mut self) {
        self.step_events();
    }

    /// MatchRunner.Step, with the tick's events.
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

    /// The bot's seat.
    pub fn seat(&self) -> &sim::PlayerState {
        &self.sim.state.seats[0]
    }

    /// MatchRunner.Run.
    pub fn run(&mut self, ticks: i32) {
        for _ in 0..ticks {
            self.step();
        }
    }

    /// Steps up to so many seconds, until done says so; whether it did.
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

/// TestData.Bot(tier): a tier's profile, loaded anew.
pub fn tier(name: &str) -> BotProfile {
    BotProfile::for_tier(&deck::root(), name)
        .unwrap()
        .unwrap_or_else(|| panic!("the {name} bot"))
}

/// A profile made to go at any seat it can reach, wherever it stands, as the battle royale's
/// bots went before every match was played for survival (ADR 0056): off its perch at full score
/// (survival_hunt_scale 1) and with no wander to pull it to the high ground instead
/// (wander_weight 0) — for the tests of how a bot gets to a seat, not whether it would.
pub fn goes_at_anyone(mut profile: BotProfile) -> BotProfile {
    profile.survival_hunt_scale = 1.0;
    profile.wander_weight = 0.0;
    profile
}

/// TestData.Bot: the normal bot's profile, loaded anew.
pub fn bot() -> Arc<BotProfile> {
    Arc::new(
        BotProfile::for_tier(&deck::root(), "normal")
            .unwrap()
            .expect("the normal bot"),
    )
}

/// The schedule of a layout's sinking as the walk graph's tests make one: seeded 1, no structure
/// of hers (C#'s `WalkGraphTests.Schedule`).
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

/// The pose of such a schedule at its first tick.
pub fn pose_of(layout: &ShipLayout, scenario: SinkScenario) -> Arc<ShipPose> {
    schedule_of(layout, scenario).pose_at(0)
}

/// A layout's walk graph over Surfaces the test keeps too (the C# tests hand both one Surfaces).
pub fn graph_over(layout: &Arc<ShipLayout>) -> (Shared<Surfaces>, Shared<WalkGraph>) {
    let surfaces = Shared::new(deck::surfaces(layout));
    let graph = Shared::new(WalkGraph::new(
        Arc::clone(layout),
        surfaces.clone(),
        Arc::new(deck::rules()),
    ));
    (surfaces, graph)
}

/// The zones a route arrives in, in order.
pub fn zones_on(route: &[Portal]) -> Vec<i32> {
    route.iter().map(|leg| leg.to_zone).collect()
}

/// Two lists of portals the same, leg for leg (C# compares the graph's own objects).
pub fn same_legs(one: &[Portal], other: &[Portal]) -> bool {
    format!("{one:?}") == format!("{other:?}")
}
