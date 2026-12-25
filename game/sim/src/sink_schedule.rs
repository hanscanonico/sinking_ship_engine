//! The one water-and-air authority: baked at start, then pure in (ship, scenario, seed, tick).

use crate::aabb::Aabb;
use crate::basis::Basis;
use crate::funnel_fall::FunnelFall;
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
use crate::room_burst::RoomBurst;
use crate::seed_streams::SeedStreams;
use crate::ship_layout::ShipLayout;
use crate::ship_lift::{LiftPose, ShipLift};
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::sim_rng::SimRng;
use crate::sink_event;
use crate::sink_event::SinkEvent;
use crate::sink_keyframe::SinkKeyframe;
use crate::sink_scenario::SinkScenario;
use crate::sinking::cell_map::CellMap;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::must_sink;
use crate::sinking::must_sink::MustSink;
use crate::sinking::paced_clock::PacedClock;
use crate::sinking::piece_structure::PieceStructure;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_opening::OpeningStart;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_openings::SinkOpenings;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::sinking::sink_timeline::TimelineEnd;
use crate::sinking::sink_timeline::{Event as TimelineEvent, EventKind as TimelineEventKind};
use crate::sinking::water_fronts::WaterFronts;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::transform3d::Transform3D;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;
use std::sync::Mutex;

#[derive(Clone, Debug)]
pub struct Scheduled {
    pub event: SinkEvent,
    /// `at` for what is not telegraphed.
    pub warned_at: i32,
    pub at: i32,
    /// When a lurch's swing is back; anything else, `at`.
    pub ends_at: i32,
}

impl Scheduled {
    pub fn new(scheduled_event: &SinkEvent, tick: i32) -> Self {
        let event = scheduled_event.clone();
        let mut warned_at = tick;
        let mut ends_at = tick;
        if event.kind == sink_event::EventKind::Lurch
            || event.kind == sink_event::EventKind::Collapse
        {
            warned_at = tick - Ticks::from_seconds(event.warning);
        }

        if event.kind == sink_event::EventKind::Lurch {
            ends_at = tick + Ticks::from_seconds(event.duration);
        }

        Scheduled {
            event,
            warned_at,
            at: tick,
            ends_at,
        }
    }
}

/// Never stored in a snapshot.
pub struct SinkSchedule {
    freeboard: f64,
    pivot: Vec3,
    start_tick: i32,
    keyframe_ticks: Vec<i32>,
    keyframes: Vec<SinkKeyframe>,
    events: Vec<Scheduled>,
    hit_tick: i32,
    /// None for an authored sinking.
    baked: Option<Baked>,
    /// Only for a structure never struck, at rest: every cell dry, as before any hit.
    dry_cells: Option<Arc<CellMap>>,
    doors: Vec<String>,
    door_times: Vec<f64>,
    passages: Vec<ShipOpening>,
    failing: Vec<ShipOpening>,
    clock: f64,
    /// Physics to match seconds by how far she has flooded; one to one until a timeline paces it.
    paced: PacedClock,
    physics_events: Vec<SimEvent>,
    gone_tick: i32,
    plunge_tick: i32,
    /// Per piece; hinge_ticks two a hinge (started, parted or ran out); -1 for never.
    structures: Vec<Arc<ShipStructure>>,
    piece_cells: Vec<Arc<CellMap>>,
    pivots: Vec<Vec3>,
    anchors: Vec<Vec3>,
    cell_of: Vec<Vec<i32>>,
    gone_ticks: Vec<i32>,
    hinge_ticks: Vec<i32>,
    hinge_pieces: Vec<i32>,
    /// Three ticks a lurch: warned, swings, over; -1 ticks for never.
    lurch_ticks: Vec<i32>,
    lurch_heels: Vec<f64>,
    flooding_tick: i32,
    afloat_tick: i32,
    /// In the timeline's order; states as ShipPose.Opened.
    failed_ticks: Vec<i32>,
    failed_names: Vec<String>,
    failed_states: Vec<u8>,
    falls: Vec<FunnelFall>,
    /// In the timeline's order.
    bursts: Vec<RoomBurst>,
    aground_tick: i32,
    /// Each with the tick its power is gone for good.
    lifts: Vec<(ShipLift, i32)>,
    /// The C# subclasses' overrides; None for the match's own.
    hooks: Option<Arc<dyn SinkScheduleHooks>>,
    /// Never match state; a `Mutex` so poses are asked through the shared `&self`, by the sim alone.
    cache: Mutex<PoseCache>,
}

/// All of them or none.
struct Baked {
    choice: Arc<must_sink::Choice>,
    hit: Arc<IcebergHit>,
    damage: Arc<HitDamage>,
    timeline: Arc<SinkTimeline>,
    cells: Arc<CellMap>,
    sea: Arc<SeaPhysics>,
}

struct PoseCache {
    /// Latest first: a frame asks of several ticks (host, client, shown, sound, contact watch).
    kept_ticks: Vec<i32>,
    kept_poses: Vec<Arc<ShipPose>>,
    /// Made from the timeline as it had come; `fronts_of` its rows then.
    fronts: Option<Arc<WaterFronts>>,
    fronts_of: i32,
}

impl Default for PoseCache {
    fn default() -> Self {
        PoseCache {
            kept_ticks: Vec::new(),
            kept_poses: Vec::new(),
            fronts: None,
            fronts_of: -1,
        }
    }
}

/// A tool's or test's own schedule (a C# subclass): `None` leaves a method to the base.
pub trait SinkScheduleHooks: Send + Sync {
    fn posed(&self, _schedule: &SinkSchedule, _tick: i32) -> Option<ShipPose> {
        None
    }

    fn physics_tick(&self, _schedule: &SinkSchedule, _seconds: f64) -> Option<i32> {
        None
    }

    fn piece_gone_tick(&self, _schedule: &SinkSchedule, _piece: i32) -> Option<i32> {
        None
    }

    fn passages(&self, _schedule: &SinkSchedule) -> Option<Vec<ShipOpening>> {
        None
    }

    /// `Some(None)` for no bake.
    fn timeline(&self, _schedule: &SinkSchedule) -> Option<Option<Arc<SinkTimeline>>> {
        None
    }
}

fn floor_corners(box_: Aabb) -> [Vec3; 4] {
    [
        box_.position,
        box_.position + Vec3::new(box_.size.x, 0.0, 0.0),
        box_.position + Vec3::new(0.0, 0.0, box_.size.z),
        box_.position + Vec3::new(box_.size.x, 0.0, box_.size.z),
    ]
}

fn needed(data_root: Option<&str>) -> &str {
    data_root.unwrap_or_else(|| {
        panic!(
            "dataRoot: a physical schedule needs its sea and its pacing, or the Data folder to read them from"
        )
    })
}

/// C#'s `Array.IndexOf`.
fn index_of(values: &[i32], value: i32) -> i32 {
    values
        .iter()
        .position(|&one| one == value)
        .map_or(-1, |at| at as i32)
}

impl SinkSchedule {
    /// Phase marks (est.); listing against trimmed, whichever lean is more of its own mark.
    pub const CAPSIZING_DEG: f64 = 30.0;

    pub const LISTING_DEG: f64 = 5.0;

    pub const TRIMMED_DEG: f64 = 2.0;

    pub const KEPT_POSES: i32 = 8;

    /// A lurch is told of, to players and bots, this long before: her warning can run minutes.
    pub const LURCH_SOON_S: f64 = 5.0;

    /// The one place the "sink" stream is drawn from; given `chosen` it draws and bakes nothing.
    pub fn new(
        scenario: Arc<SinkScenario>,
        freeboard: f64,
        sink_stream: Option<SimRng>,
        structure: Option<Arc<ShipStructure>>,
        sea: Option<Arc<SeaPhysics>>,
        chosen: Option<Arc<must_sink::Choice>>,
        data_root: Option<String>,
    ) -> Self {
        let start_tick = Ticks::from_seconds(scenario.starts_at);
        let keyframes = scenario.keyframes.clone();
        let keyframe_ticks = keyframes
            .iter()
            .map(|keyframe| Ticks::from_seconds(keyframe.at))
            .collect();
        let mut events = Vec::new();
        let mut plunge_tick = -1;
        for sink_event in &scenario.events {
            events.push(Scheduled::new(
                sink_event,
                start_tick + Ticks::from_seconds(sink_event.at),
            ));
            if sink_event.kind == sink_event::EventKind::Plunge && plunge_tick == -1 {
                plunge_tick = events[events.len() - 1].at;
            }
        }

        let mut dry_cells = None;
        if let Some(structure) = &structure {
            if !scenario.is_physical() && keyframes.is_empty() {
                dry_cells = Some(Arc::new(CellMap::new(Arc::clone(structure))));
            }
        }

        let mut schedule = SinkSchedule {
            freeboard,
            pivot: scenario.pivot,
            start_tick,
            keyframe_ticks,
            keyframes,
            events,
            hit_tick: -1,
            baked: None,
            dry_cells,
            doors: Vec::new(),
            door_times: Vec::new(),
            passages: Vec::new(),
            failing: Vec::new(),
            clock: 1.0,
            paced: PacedClock::even(),
            physics_events: Vec::new(),
            gone_tick: -1,
            plunge_tick,
            structures: Vec::new(),
            piece_cells: Vec::new(),
            pivots: Vec::new(),
            anchors: Vec::new(),
            cell_of: Vec::new(),
            gone_ticks: Vec::new(),
            hinge_ticks: Vec::new(),
            hinge_pieces: Vec::new(),
            lurch_ticks: Vec::new(),
            lurch_heels: Vec::new(),
            flooding_tick: -1,
            afloat_tick: -1,
            failed_ticks: Vec::new(),
            failed_names: Vec::new(),
            failed_states: Vec::new(),
            falls: Vec::new(),
            bursts: Vec::new(),
            aground_tick: -1,
            lifts: Vec::new(),
            hooks: None,
            cache: Mutex::new(PoseCache::default()),
        };
        let Some(structure) = structure else {
            return schedule;
        };
        if !scenario.is_physical() {
            return schedule;
        }

        let physics = match sea {
            Some(given) => given,
            None => Arc::new(
                SeaPhysics::load_default(needed(data_root.as_deref()))
                    .unwrap_or_else(|error| panic!("{error}")),
            ),
        };
        let choice = if let Some(chosen) = chosen {
            chosen
        } else if scenario.explicit_hit.is_some() {
            MustSink::given(&structure, &scenario, &physics)
        } else {
            MustSink::choose(
                &structure,
                &scenario,
                sink_stream
                    .as_ref()
                    .expect("a drawn hit needs the sinking stream"),
                &physics,
            )
        };
        let hit = choice.hit.clone().expect("a chosen hit");
        let damage = choice.damage.clone().expect("a chosen hit's damage");
        let timeline = choice.timeline.clone().expect("a chosen hit's bake");
        schedule.hit_tick = start_tick + Ticks::from_seconds(hit.moment);
        let cells = Arc::new(CellMap::new(Arc::clone(&structure)));
        schedule.baked = Some(Baked {
            choice: Arc::clone(&choice),
            hit,
            damage: Arc::clone(&damage),
            timeline: Arc::clone(&timeline),
            cells: Arc::clone(&cells),
            sea: Arc::clone(&physics),
        });
        schedule.clock = scenario.clock;
        let pacing = match &scenario.pacing {
            Some(own) => Arc::clone(own),
            None => scenario.paced(needed(data_root.as_deref())),
        };
        schedule.paced = pacing.clock_with(&timeline.sunk, scenario.sinks_typically);
        schedule.cut(&structure, &timeline, &cells);
        for opening in &structure.openings {
            if opening.shuts_at_hit && !damage.jammed.contains(&opening.name) {
                schedule.doors.push(opening.name.clone());
                schedule.door_times.push(opening.shut_time);
            }

            if opening.starts == OpeningStart::Open || damage.left_open.contains(&opening.name) {
                schedule.passages.push(opening.clone());
            }
        }

        schedule.passages.extend(damage.openings.iter().cloned());
        if physics.failures {
            schedule.failing = SinkFailures::shut(&structure, &damage);
        }

        for timeline_event in &timeline.events {
            let mut tick = schedule.tick_of(timeline_event.seconds);
            if timeline_event.kind == TimelineEventKind::Straining {
                let bursts = schedule.tick_of(timeline_event.seconds + timeline_event.lasts);
                tick = RoomBurst::warned_at(tick, bursts, physics.burst_warning);
            }

            schedule.physics_events.push(SimEvent::physics(
                tick,
                timeline_event.kind as i32,
                &timeline_event.name,
                timeline_event.heel_deg,
            ));
            match timeline_event.kind {
                TimelineEventKind::Plunging => schedule.plunge_tick = tick,
                TimelineEventKind::Flooding => {
                    if schedule.flooding_tick == -1 {
                        schedule.flooding_tick = tick;
                    }
                }
                TimelineEventKind::Lurching => schedule.lurch_ticks.push(tick),
                TimelineEventKind::Lurched => {
                    schedule.lurch_ticks.push(tick);
                    let ends = schedule.tick_of(timeline_event.seconds + timeline_event.lasts);
                    schedule.lurch_ticks.push(ends);
                    schedule.lurch_heels.push(timeline_event.heel_deg);
                }
                TimelineEventKind::Burst => {
                    schedule.failed_ticks.push(tick);
                    schedule.failed_names.push(timeline_event.name.clone());
                    schedule.failed_states.push(2);
                    let warned = schedule.tick_of(timeline_event.warned);
                    let opening = schedule
                        .failing
                        .iter()
                        .find(|opening| opening.name == timeline_event.name)
                        .expect("a burst among what can fail");
                    schedule.bursts.push(RoomBurst {
                        opening: opening.clone(),
                        warned_at: RoomBurst::warned_at(warned, tick, physics.burst_warning),
                        at: tick,
                        head: timeline_event.heel_deg,
                        piece: timeline_event.piece,
                    });
                }
                TimelineEventKind::Leaking | TimelineEventKind::GaveWay => {
                    schedule.failed_ticks.push(tick);
                    schedule.failed_names.push(timeline_event.name.clone());
                    schedule.failed_states.push(
                        if timeline_event.kind == TimelineEventKind::GaveWay {
                            2
                        } else {
                            1
                        },
                    );
                }
                TimelineEventKind::FunnelFalling => {
                    let fall = schedule.fall_of(&structure, timeline_event, tick);
                    schedule.falls.push(fall);
                }
                TimelineEventKind::Grounded => schedule.aground_tick = tick,
                TimelineEventKind::Gone => {
                    schedule.gone_ticks[timeline_event.piece as usize] = tick;
                }
                TimelineEventKind::Hinging => {
                    schedule.hinge_ticks.push(tick);
                    let ends = schedule.tick_of(timeline_event.seconds + timeline_event.lasts);
                    schedule.hinge_ticks.push(ends);
                    schedule.hinge_pieces.push(timeline_event.piece);
                }
                TimelineEventKind::Parted => {
                    let hinge = schedule
                        .hinge_pieces
                        .iter()
                        .rposition(|&piece| piece == timeline_event.piece)
                        .expect("a hinge before it parts");
                    schedule.hinge_ticks[(hinge * 2) + 1] = tick;
                }
                _ => {}
            }
        }

        if timeline.gone_at >= 0.0 {
            schedule.gone_tick = schedule.tick_of(timeline.gone_at);
        }

        if timeline.end == TimelineEnd::Afloat {
            schedule.afloat_tick = schedule.end_tick();
        }

        // Made as her match loads: half a second on the Titanic would be a hitch mid-match.
        schedule.water_fronts();

        schedule
    }

    fn cut(
        &mut self,
        structure: &Arc<ShipStructure>,
        timeline: &SinkTimeline,
        cells: &Arc<CellMap>,
    ) {
        let leaves = &timeline.leaves;
        let mut firsts = Vec::new();
        let mut first = 0;
        for &count_of in &timeline.leaf_cells {
            firsts.push(first);
            first += count_of;
        }

        for piece in 0..timeline.parents.len() as i32 {
            let span = timeline.span_of(piece);
            let made = if piece == 0 {
                Arc::clone(structure)
            } else {
                PieceStructure::cut(structure, span.x, span.y)
            };
            self.piece_cells.push(if piece == 0 {
                Arc::clone(cells)
            } else {
                Arc::new(CellMap::new(Arc::clone(&made)))
            });
            let centre = made.mass_centre();
            self.pivots.push(Vec3::new(centre[0], centre[1], centre[2]));
            self.structures.push(made);
            self.gone_ticks.push(-1);
        }

        for piece in 0..self.structures.len() {
            let span = timeline.span_of(piece as i32);
            let mut at = Vec::new();
            for cell in &self.structures[piece].cells {
                for (leaf, &leaf_piece) in leaves.iter().enumerate() {
                    let leaf_span = timeline.span_of(leaf_piece);
                    let index = self.structures[leaf_piece as usize].cell_named(&cell.name);
                    if leaf_span.x >= span.x && leaf_span.y <= span.y && index != -1 {
                        at.push(firsts[leaf] + index);
                        break;
                    }
                }
            }

            self.cell_of.push(at);
            if piece == 0 {
                self.anchors.push(self.pivots[0]);
                continue;
            }

            let born = timeline.born[piece];
            let frame = timeline.frame_at(born);
            let next = SimMath::min_i32(frame + 1, timeline.count() - 1);
            let length = timeline.times[next as usize] - timeline.times[frame as usize];
            let weight = if length > 0.0 {
                SimMath::clamp((born - timeline.times[frame as usize]) / length, 0.0, 1.0)
            } else {
                0.0
            };
            let parent = self.placed(timeline, timeline.parents[piece], frame, next, weight, born);
            self.anchors.push(parent.transform * self.pivots[piece]);
        }
    }

    /// Built as `made_as` (MatchConfig.ScheduleAs) when given.
    pub fn for_match(config: &MatchConfig, made_as: Option<Maker>) -> SinkSchedule {
        let sink_stream = SeedStreams::derive(config.match_seed, "sink");
        let sinks = config.ship.structure.is_some() && config.scenario.is_physical();
        let sea = if sinks { Some(config.sea()) } else { None };
        let chosen = config.sinking();
        let mut schedule = match made_as {
            Some(kind) => kind(
                &config.scenario,
                config.ship.freeboard,
                Some(&sink_stream),
                config.ship.structure.as_ref(),
                sea.as_ref(),
                chosen.as_ref(),
                Some(&config.data_root),
            ),
            None => SinkSchedule::new(
                Arc::clone(&config.scenario),
                config.ship.freeboard,
                Some(sink_stream),
                config.ship.structure.clone(),
                sea,
                chosen,
                Some(config.data_root.clone()),
            ),
        };
        schedule.place_falls(&config.ship, config.rules.railing_height, &config.grid());
        schedule.place_lifts(&config.ship);
        schedule
    }

    pub fn with_hooks(mut self, hooks: Arc<dyn SinkScheduleHooks>) -> SinkSchedule {
        self.hooks = Some(hooks);
        self
    }

    /// Roofs too light for a fall collapse as it lands, telegraphed from its creak; railings fail.
    pub fn place_falls(
        &mut self,
        layout: &Arc<ShipLayout>,
        railing_height: f64,
        grid: &Arc<IndexRules>,
    ) {
        if self.falls.is_empty() {
            return;
        }

        let mut surfaces = Surfaces::new(Arc::clone(layout), Some(Arc::clone(grid)), None);
        for fall in &self.falls {
            for platform_name in fall.lands_on(layout, &mut surfaces) {
                let collapse = SinkEvent {
                    kind: sink_event::EventKind::Collapse,
                    platform: platform_name,
                    warning: Ticks::to_seconds(fall.lands_at - fall.warned_at),
                    ..Default::default()
                };
                self.events.push(Scheduled::new(&collapse, fall.lands_at));
            }

            for railing in fall.crosses(&mut surfaces, railing_height) {
                let failing = SinkEvent {
                    kind: sink_event::EventKind::RailingFail,
                    railing,
                    ..Default::default()
                };
                self.events.push(Scheduled::new(&failing, fall.lands_at));
            }
        }
    }

    /// When each lift stops for good, looked for a second at a time.
    fn place_lifts(&mut self, layout: &ShipLayout) {
        let mut placed: Vec<(ShipLift, i32)> = Vec::new();
        let mut shafts = Vec::new();
        for lift in &layout.lifts {
            let car = layout.car_of(lift);
            shafts.push(car.map(|car| layout.blockers[car].area.get_center()));
            placed.push((lift.clone(), ShipLift::NEVER));
        }

        let mut tick = SimMath::max_i32(self.hit_tick, 0);
        while tick <= self.end_tick() && placed.iter().any(|lift| lift.1 == ShipLift::NEVER) {
            let pose = self.posed(tick);
            for ((lift, fails), shaft) in placed.iter_mut().zip(&shafts) {
                let runs = shaft.is_some_and(|shaft| lift.runs(&pose, shaft));
                if *fails == ShipLift::NEVER && !runs {
                    *fails = tick;
                }
            }

            tick += Ticks::RATE;
        }

        self.lifts = placed;
    }

    fn lifts_at(&self, tick: i32) -> Vec<LiftPose> {
        self.lifts
            .iter()
            .map(|(lift, fails)| lift.pose_at(tick, *fails))
            .collect()
    }

    fn fall_of(
        &self,
        structure: &Arc<ShipStructure>,
        timeline_event: &TimelineEvent,
        tick: i32,
    ) -> FunnelFall {
        let funnel = structure
            .fittings
            .iter()
            .rev()
            .find(|fitting| fitting.name == timeline_event.name)
            .expect("the funnel the fall names");
        let lands = self.tick_of(timeline_event.seconds + timeline_event.lasts);
        FunnelFall::new(
            funnel,
            timeline_event.along,
            self.tick_of(timeline_event.warned),
            tick,
            lands,
        )
    }

    /// The one conversion: paced clock, then the scenario's clock, then Ticks.
    fn tick_of(&self, seconds: f64) -> i32 {
        self.hit_tick + Ticks::from_seconds(self.paced.match_of(seconds) / self.clock)
    }

    /// -1 without a physical sinking.
    pub fn physics_tick(&self, seconds: f64) -> i32 {
        if let Some(answer) = self
            .hooks
            .as_ref()
            .and_then(|hooks| hooks.physics_tick(self, seconds))
        {
            return answer;
        }

        if self.baked.is_some() {
            self.tick_of(seconds)
        } else {
            -1
        }
    }

    /// `tick_of` read the other way.
    fn seconds_at(&self, tick: i32) -> f64 {
        self.paced
            .physics_of(Ticks::to_seconds(tick - self.hit_tick) * self.clock)
    }

    /// 0 without a physical sinking: what a transcript tells of how far it had come.
    pub fn physics_at(&self, tick: i32) -> f64 {
        if self.baked.is_some() {
            self.seconds_at(tick)
        } else {
            0.0
        }
    }

    fn weight(&self, timeline: &SinkTimeline, frame: i32, tick: i32) -> f64 {
        let next = SimMath::min_i32(frame + 1, timeline.count() - 1);
        let span = timeline.times[next as usize] - timeline.times[frame as usize];
        if span <= 0.0 {
            return 0.0;
        }

        SimMath::clamp(
            (self.seconds_at(tick) - timeline.times[frame as usize]) / span,
            0.0,
            1.0,
        )
    }

    /// (frame, next, weight, physics second); the first state and 0 before the hit.
    fn reading(&self, timeline: &SinkTimeline, tick: i32) -> (i32, i32, f64, f64) {
        let mut frame = 0;
        let mut weight = 0.0;
        if tick > self.hit_tick {
            frame = timeline.frame_at(self.seconds_at(tick));
            weight = self.weight(timeline, frame, tick);
        }

        let next = SimMath::min_i32(frame + 1, timeline.count() - 1);
        let seconds = if tick > self.hit_tick {
            self.seconds_at(tick)
        } else {
            0.0
        };
        (frame, next, weight, seconds)
    }

    /// Built once and handed out again while kept: the same answer a fresh schedule builds.
    pub fn pose_at(&self, tick: i32) -> Arc<ShipPose> {
        // The lock is let go while a pose is made: making it reads the fronts, kept behind it.
        let found = {
            let mut cache = self.cache.lock().expect("the pose cache");
            match cache.kept_ticks.iter().position(|&kept| kept == tick) {
                Some(0) => return Arc::clone(&cache.kept_poses[0]),
                Some(kept) => {
                    cache.kept_ticks.remove(kept);
                    Some(cache.kept_poses.remove(kept))
                }
                None => None,
            }
        };
        let fresh = found.is_none();
        let pose = found.unwrap_or_else(|| Arc::new(self.posed(tick)));
        let mut cache = self.cache.lock().expect("the pose cache");
        if fresh && cache.kept_ticks.len() == Self::KEPT_POSES as usize {
            cache.kept_ticks.pop();
            cache.kept_poses.pop();
        }

        cache.kept_ticks.insert(0, tick);
        cache.kept_poses.insert(0, Arc::clone(&pose));
        pose
    }

    /// The one place a pose is made.
    pub fn posed(&self, tick: i32) -> ShipPose {
        if let Some(pose) = self
            .hooks
            .as_ref()
            .and_then(|hooks| hooks.posed(self, tick))
        {
            return pose;
        }

        if let Some(baked) = &self.baked {
            let mut physical = self.physical(&baked.timeline, tick);
            self.happened(&mut physical, tick);
            physical.lifts = self.lifts_at(tick);
            physical.share_with_pieces();
            return physical;
        }

        let mut pose = self.keyframed(tick);
        pose.lifts = self.lifts_at(tick);
        if self.dry_cells.is_some() {
            self.dry(&mut pose);
        }

        let swing = self.happened(&mut pose, tick);
        if swing != 0.0 {
            pose.heel_deg += swing;
            pose.transform = self.transform_of(pose.sink, pose.trim_deg, pose.heel_deg);
        }

        pose
    }

    /// Water at each floor's lowest corner, as the bake has a cell before any hit, not the sea.
    fn dry(&self, pose: &mut ShipPose) {
        let dry_cells = Arc::clone(self.dry_cells.as_ref().expect("her dry cells"));
        let mut levels = Vec::with_capacity(dry_cells.count() as usize);
        for cell in 0..dry_cells.count() {
            let mut lowest = f64::INFINITY;
            for corner in floor_corners(dry_cells.box_of(cell)) {
                lowest = SimMath::min(lowest, pose.world_height(corner));
            }

            levels.push(lowest);
        }

        pose.cells = Some(dry_cells);
        pose.levels = levels;
    }

    fn warn(pose: &mut ShipPose, heel_deg: f64, ticks: i32) {
        pose.lurch_warning = heel_deg;
        if ticks <= Ticks::from_seconds(Self::LURCH_SOON_S) {
            pose.lurch_soon = heel_deg;
        }
    }

    /// Returns the heel the lurch under way adds.
    fn happened(&self, pose: &mut ShipPose, tick: i32) -> f64 {
        let mut swing = 0.0;
        for scheduled in &self.events {
            let sink_event = &scheduled.event;
            if tick >= scheduled.warned_at && tick < scheduled.at {
                if sink_event.kind == sink_event::EventKind::Lurch {
                    Self::warn(pose, sink_event.heel_deg, scheduled.at - tick);
                } else if sink_event.kind == sink_event::EventKind::Collapse {
                    pose.collapsing.push(sink_event.platform.clone());
                }
            }

            if tick < scheduled.at {
                continue;
            }

            match sink_event.kind {
                sink_event::EventKind::Lurch => {
                    if tick < scheduled.ends_at {
                        pose.lurch = sink_event.heel_deg;
                        let swung = (tick - scheduled.at) as f64
                            / (scheduled.ends_at - scheduled.at) as f64;
                        swing += sink_event.heel_deg * SimMath::sin(SimMath::PI * swung);
                    }
                }
                sink_event::EventKind::Collapse => {
                    pose.collapsed.push(sink_event.platform.clone());
                }
                sink_event::EventKind::RailingFail => {
                    pose.broken_railings.push(sink_event.railing);
                }
                sink_event::EventKind::Plunge => {}
            }
        }

        swing
    }

    /// She turns about her centre of mass, which keeps its world place.
    fn physical(&self, timeline: &SinkTimeline, tick: i32) -> ShipPose {
        let (frame, next, weight, seconds) = self.reading(timeline, tick);
        let mut pose = self.piece_pose(timeline, 0, frame, next, weight, seconds);
        if self.structures.len() > 1 {
            pose.standing = timeline.pieces_at(seconds);
            for piece in 1..self.structures.len() as i32 {
                let own = self.piece_pose(timeline, piece, frame, next, weight, seconds);
                pose.pieces.push(Arc::new(own));
            }
        }

        if tick > self.hit_tick && !timeline.passages.is_empty() {
            pose.passages = timeline.passages.clone();

            // As SinkTimeline.Flow reads each, the row at once.
            let count_of = timeline.passages.len();
            let row = SimMath::max_i32(frame, next) as usize * count_of;
            pose.flows = timeline.flows[row..row + count_of].to_vec();
            if let Some(fronts) = self.water_fronts() {
                fronts.pose(&mut pose, seconds);
            }
        }

        self.doors_of(&mut pose, tick, seconds);
        for fall in &self.falls {
            if fall.warned_at <= tick {
                pose.falls.push(fall.clone());
            }

            if fall.lands_at <= tick {
                pose.felled.push(fall.clone());
            }
        }

        for lurch in 0..self.lurch_heels.len() {
            if tick >= self.lurch_ticks[lurch * 3] && tick < self.lurch_ticks[(lurch * 3) + 1] {
                Self::warn(
                    &mut pose,
                    self.lurch_heels[lurch],
                    self.lurch_ticks[(lurch * 3) + 1] - tick,
                );
            } else if tick >= self.lurch_ticks[(lurch * 3) + 1]
                && tick < self.lurch_ticks[(lurch * 3) + 2]
            {
                pose.lurch = self.lurch_heels[lurch];
            }
        }

        pose
    }

    /// Pure in the timeline, remade as more of it comes; whole-ship cells, pieces keep theirs.
    pub fn water_fronts(&self) -> Option<Arc<WaterFronts>> {
        let baked = self.baked.as_ref()?;
        let timeline = &baked.timeline;
        if timeline.passages.is_empty() {
            return None;
        }

        {
            let cache = self.cache.lock().expect("the pose cache");
            if cache.fronts_of == timeline.count() {
                return cache.fronts.clone();
            }
        }

        let structure = &self.structures[0];
        let wet: Vec<u8> = (0..structure.cells.len() as i32)
            .map(|cell| u8::from(self.holds_water(baked, cell, 0)))
            .collect();
        let rises: Vec<f64> = (0..timeline.count())
            .map(|frame| {
                let standing = self.standing_at(timeline, 0, timeline.times[frame as usize]);
                let leaf = timeline.leaf_of(standing);
                self.freeboard - (timeline.sea_of(frame, leaf) - timeline.rest)
            })
            .collect();
        let mut more: Vec<ShipOpening> = baked.damage.openings.clone();
        more.extend(self.failing.iter().cloned());
        let sea = &baked.sea;
        let mut fronts = WaterFronts::new(
            Arc::clone(timeline),
            Arc::clone(structure),
            more,
            &self.cell_of[0],
            &wet,
            sea.spread_froude,
            sea.gravity,
            Some(&rises),
        );

        // Wet already as its first front starts (a leak, a deck's gaps): wet everywhere.
        for cell in fronts.spreading_cells().to_vec() {
            if self.holds_water(baked, cell, timeline.frame_at(fronts.span_of(cell).x)) {
                fronts.drop(cell);
            }
        }

        let made = if fronts.is_empty() {
            None
        } else {
            Some(Arc::new(fronts))
        };
        let mut cache = self.cache.lock().expect("the pose cache");
        cache.fronts_of = timeline.count();
        cache.fronts = made.clone();
        made
    }

    /// More than CellMap.Dry over its floor's lowest corner as she lies then.
    fn holds_water(&self, baked: &Baked, cell: i32, frame: i32) -> bool {
        let timeline = &baked.timeline;
        let seconds = timeline.times[frame as usize];
        let turn = Basis::from_quat(timeline.blend(
            frame,
            frame,
            0.0,
            timeline.leaf_of(self.standing_at(timeline, 0, seconds)),
        ));
        let box_ = baked.cells.box_of(cell);
        let mut lowest = f64::INFINITY;
        for corner in floor_corners(box_) {
            lowest = SimMath::min(lowest, (turn * corner).y);
        }

        timeline.heads[((frame * timeline.cells) + self.cell_of[0][cell as usize]) as usize]
            > lowest + CellMap::DRY
    }

    /// Her first piece's leans without the rest of the pose: the HUD's banner asks each frame.
    pub fn leans_at(&self, tick: i32) -> Vec<f64> {
        let Some(baked) = &self.baked else {
            let pose = self.posed(tick);
            return vec![pose.trim_deg, pose.heel_deg];
        };
        let timeline = &baked.timeline;
        let (frame, next, weight, seconds) = self.reading(timeline, tick);
        let leaf = timeline.leaf_of(self.standing_at(timeline, 0, seconds));
        Self::leans_of(Basis::from_quat(timeline.blend(frame, next, weight, leaf)))
    }

    fn piece_pose(
        &self,
        timeline: &SinkTimeline,
        piece: i32,
        frame: i32,
        next: i32,
        weight: f64,
        seconds: f64,
    ) -> ShipPose {
        let mut pose = self.placed(timeline, piece, frame, next, weight, seconds);
        let origin = pose.transform.origin;
        pose.cells = Some(Arc::clone(&self.piece_cells[piece as usize]));
        let cells = &self.cell_of[piece as usize];
        let count = timeline.cells;
        pose.levels = Vec::with_capacity(cells.len());
        pose.pockets = Vec::with_capacity(cells.len());
        pose.lit = Vec::with_capacity(cells.len());
        for &at in cells {
            let head = SimMath::lerp(
                timeline.heads[((frame * count) + at) as usize],
                timeline.heads[((next * count) + at) as usize],
                weight,
            );
            pose.levels.push(head + origin.y);
            pose.pockets.push(timeline.pocket(frame, next, weight, at));
            pose.lit.push(timeline.lit(frame, at) as u8);
        }

        pose
    }

    /// PiecePose without its cells.
    fn placed(
        &self,
        timeline: &SinkTimeline,
        piece: i32,
        frame: i32,
        next: i32,
        weight: f64,
        seconds: f64,
    ) -> ShipPose {
        let standing = self.standing_at(timeline, piece, seconds);
        let leaf = timeline.leaf_of(standing);
        let sea = SimMath::lerp(
            timeline.sea_of(frame, leaf),
            timeline.sea_of(next, leaf),
            weight,
        );
        let turn = Basis::from_quat(timeline.blend(frame, next, weight, leaf));
        let sink = sea - timeline.rest;
        let origin = (turn * -self.pivots[standing as usize]) + self.anchors[standing as usize];
        let origin = origin.with_y(self.freeboard - sink);
        let leans = Self::leans_of(turn);
        ShipPose::new(sink, leans[0], leans[1], Transform3D::new(turn, origin))
    }

    fn doors_of(&self, pose: &mut ShipPose, tick: i32, seconds: f64) {
        for failed in 0..self.failed_ticks.len() {
            if self.failed_ticks[failed] > tick {
                break;
            }

            pose.opened.insert(
                self.failed_names[failed].clone(),
                self.failed_states[failed] as i32,
            );
        }

        if tick >= self.hit_tick {
            for door in 0..self.doors.len() {
                pose.doors_shut.insert(
                    self.doors[door].clone(),
                    1.0 - SinkOpenings::open_share(self.door_times[door], seconds, 0.0),
                );
            }
        }
    }

    /// Off the timeline alone, never kept: for a ShapeWarmer off the main thread.
    pub fn placed_at(&self, tick: i32) -> Option<Arc<ShipPose>> {
        let timeline = &self.baked.as_ref()?.timeline;
        let (frame, next, weight, seconds) = self.reading(timeline, tick);
        let mut pose = self.placed(timeline, 0, frame, next, weight, seconds);
        self.doors_of(&mut pose, tick, seconds);
        if self.structures.len() > 1 {
            pose.standing = timeline.pieces_at(seconds);
            for piece in 1..self.structures.len() as i32 {
                let mut own = self.placed(timeline, piece, frame, next, weight, seconds);
                own.doors_shut = pose.doors_shut.clone();
                own.opened = pose.opened.clone();
                pose.pieces.push(Arc::new(own));
            }
        }

        Some(Arc::new(pose))
    }

    /// Its ancestor standing then, or once broken the first it broke into: whose place it has.
    fn standing_at(&self, timeline: &SinkTimeline, piece: i32, seconds: f64) -> i32 {
        let mut at = piece;
        while timeline.born[at as usize] > seconds {
            at = timeline.parents[at as usize];
        }

        let mut first = index_of(&timeline.parents, at);
        while first != -1 && timeline.born[first as usize] < seconds {
            at = first;
            first = index_of(&timeline.parents, at);
        }

        at
    }

    /// Positive bow down and starboard down: the one reading, poses and labels alike.
    pub fn leans_of(turn: Basis) -> Vec<f64> {
        let trim = SimMath::rad_to_deg(SimMath::atan2(-turn.x().y, turn.x().x));
        vec![
            trim,
            SimMath::rad_to_deg(SimMath::atan2(turn.y().z, turn.z().z)),
        ]
    }

    /// Funnel falls' collapses and railing failures included (PlaceFalls).
    pub fn fired(&self, tick: i32) -> Vec<Scheduled> {
        self.events
            .iter()
            .filter(|scheduled| scheduled.at <= tick)
            .cloned()
            .collect()
    }

    /// The strike, the physics', then telegraphs starting, then events happening.
    pub fn events_at(&self, tick: i32) -> Vec<SimEvent> {
        let mut found = Vec::new();
        if tick == self.hit_tick {
            found.push(SimEvent::holed(tick));
        }

        for physics_event in &self.physics_events {
            if physics_event.tick == tick {
                found.push(physics_event.clone());
            }
        }

        for scheduled in &self.events {
            if scheduled.warned_at == tick && scheduled.warned_at < scheduled.at {
                found.push(SimEvent::sinking(tick, &scheduled.event, true));
            }
        }

        for scheduled in &self.events {
            if scheduled.at == tick {
                found.push(SimEvent::sinking(tick, &scheduled.event, false));
            }
        }

        found
    }

    pub fn end_tick(&self) -> i32 {
        if let Some(baked) = &self.baked {
            return self.tick_of(baked.timeline.length());
        }

        match self.keyframe_ticks.last() {
            None => -1,
            Some(last) => self.start_tick + last,
        }
    }

    /// -1 for never: an authored fixture, or an explicit hit she floats on.
    pub fn gone_tick(&self) -> i32 {
        self.gone_tick
    }

    /// Whoever is still in it then goes out; -1 for never.
    pub fn piece_gone_tick(&self, piece: i32) -> i32 {
        if let Some(answer) = self
            .hooks
            .as_ref()
            .and_then(|hooks| hooks.piece_gone_tick(self, piece))
        {
            return answer;
        }

        if self.gone_ticks.is_empty() {
            self.gone_tick
        } else {
            self.gone_ticks[piece as usize]
        }
    }

    pub fn structure_of(&self, piece: i32) -> Arc<ShipStructure> {
        Arc::clone(&self.structures[piece as usize])
    }

    pub fn piece_count(&self) -> i32 {
        SimMath::max_i32(self.structures.len() as i32, 1)
    }

    pub fn span_of(&self, piece: i32) -> Vec2 {
        match &self.baked {
            Some(baked) => baked.timeline.span_of(piece),
            None => Vec2::new(f64::NEG_INFINITY, f64::INFINITY),
        }
    }

    pub fn parent_of(&self, piece: i32) -> i32 {
        match &self.baked {
            Some(baked) => baked.timeline.parents[piece as usize],
            None => -1,
        }
    }

    /// Her main deck under the sea, or an authored Plunge; -1 for never.
    pub fn plunge_tick(&self) -> i32 {
        self.plunge_tick
    }

    pub fn choice(&self) -> Option<Arc<must_sink::Choice>> {
        self.baked.as_ref().map(|baked| Arc::clone(&baked.choice))
    }

    /// Open from the start or left open, and the gash's.
    pub fn passages(&self) -> Vec<ShipOpening> {
        if let Some(answer) = self.hooks.as_ref().and_then(|hooks| hooks.passages(self)) {
            return answer;
        }

        self.passages.clone()
    }

    /// Shut until the pose has it leaking or given way (SinkFailures.Shut, ShipPose.Opened).
    pub fn failing(&self) -> &[ShipOpening] {
        &self.failing
    }

    /// Godot's scheduled(): a class and a function cannot share a name here.
    pub fn bursts(&self) -> &[RoomBurst] {
        &self.bursts
    }

    pub fn scheduled_events(&self) -> &[Scheduled] {
        &self.events
    }

    pub fn timeline(&self) -> Option<Arc<SinkTimeline>> {
        if let Some(answer) = self.hooks.as_ref().and_then(|hooks| hooks.timeline(self)) {
            return answer;
        }

        self.baked.as_ref().map(|baked| Arc::clone(&baked.timeline))
    }

    pub fn hit(&self) -> Option<Arc<IcebergHit>> {
        self.baked.as_ref().map(|baked| Arc::clone(&baked.hit))
    }

    pub fn damage(&self) -> Option<Arc<HitDamage>> {
        self.baked.as_ref().map(|baked| Arc::clone(&baked.damage))
    }

    /// Ticks from `tick` to the lurch whose warning is under way, the nearest; None outside one.
    pub fn lurch_in(&self, tick: i32) -> Option<i32> {
        let scheduled = self
            .events
            .iter()
            .filter(|scheduled| {
                scheduled.event.kind == sink_event::EventKind::Lurch
                    && tick >= scheduled.warned_at
                    && tick < scheduled.at
            })
            .map(|scheduled| scheduled.at - tick);
        let baked = self
            .lurch_ticks
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|&&[warned, at, _]| tick >= warned && tick < at)
            .map(|&[_, at, _]| at - tick);
        scheduled.chain(baked).min()
    }

    pub fn hit_tick(&self) -> i32 {
        self.hit_tick
    }

    /// One of PHASES from where she stands, or ""; a fixture's by its keyframes.
    pub fn phase_at(&self, tick: i32) -> String {
        if self.baked.is_some() {
            return self.physical_phase(tick);
        }

        let elapsed = tick - self.start_tick;
        let mut phase = "";
        for (index, keyframe) in self.keyframes.iter().enumerate() {
            if self.keyframe_ticks[index] > elapsed {
                break;
            }

            if !keyframe.phase.is_empty() {
                phase = &keyframe.phase;
            }
        }

        phase.to_string()
    }

    fn physical_phase(&self, tick: i32) -> String {
        if tick < self.hit_tick {
            return String::new();
        }

        for hinge in (0..self.hinge_ticks.len()).step_by(2) {
            if tick >= self.hinge_ticks[hinge] && tick < self.hinge_ticks[hinge + 1] {
                return "Breaking".to_string();
            }
        }

        if self.afloat_tick != -1 && tick >= self.afloat_tick {
            return "Afloat".to_string();
        }

        if self.aground_tick != -1 && tick >= self.aground_tick {
            "Aground".to_string()
        } else {
            self.leaning_phase(tick).to_string()
        }
    }

    fn leaning_phase(&self, tick: i32) -> &'static str {
        let leans = self.leans_at(tick);
        let trim = leans[0];
        let heel = leans[1];
        let listing = SimMath::abs(heel) / Self::LISTING_DEG;
        let trimmed = SimMath::abs(trim) / Self::TRIMMED_DEG;
        if SimMath::abs(heel) >= Self::CAPSIZING_DEG {
            return "Capsizing";
        }

        if listing >= 1.0 && listing >= trimmed {
            return "Listing";
        }

        if trimmed >= 1.0 {
            return if trim > 0.0 {
                "By the head"
            } else {
                "By the stern"
            };
        }

        if self.flooding_tick != -1 && tick >= self.flooding_tick {
            "Flooding"
        } else {
            "Holed"
        }
    }

    fn keyframed(&self, tick: i32) -> ShipPose {
        let elapsed = tick - self.start_tick;
        if elapsed < 0 || self.keyframes.is_empty() {
            return self.pose(0.0, 0.0, 0.0);
        }

        let last = self.keyframes.len() - 1;
        if elapsed >= self.keyframe_ticks[last] {
            let held = &self.keyframes[last];
            return self.pose(held.sink, held.trim_deg, held.heel_deg);
        }

        if elapsed <= self.keyframe_ticks[0] {
            let first = &self.keyframes[0];
            return self.pose(first.sink, first.trim_deg, first.heel_deg);
        }

        let mut next = 1;
        while self.keyframe_ticks[next] <= elapsed {
            next += 1;
        }

        let from = &self.keyframes[next - 1];
        let to = &self.keyframes[next];
        let span = self.keyframe_ticks[next] - self.keyframe_ticks[next - 1];
        let weight = (elapsed - self.keyframe_ticks[next - 1]) as f64 / span as f64;
        self.pose(
            SimMath::lerp(from.sink, to.sink, weight),
            SimMath::lerp(from.trim_deg, to.trim_deg, weight),
            SimMath::lerp(from.heel_deg, to.heel_deg, weight),
        )
    }

    fn pose(&self, sink: f64, trim_deg: f64, heel_deg: f64) -> ShipPose {
        ShipPose::new(
            sink,
            trim_deg,
            heel_deg,
            self.transform_of(sink, trim_deg, heel_deg),
        )
    }

    /// Positive trim bow down, positive heel starboard down, about the scenario's pivot.
    fn transform_of(&self, sink: f64, trim_deg: f64, heel_deg: f64) -> Transform3D {
        let tilt = Basis::from_axis_angle(Vec3::BACK, -SimMath::deg_to_rad(trim_deg))
            * Basis::from_axis_angle(Vec3::RIGHT, SimMath::deg_to_rad(heel_deg));

        // Held in 32 bits as Godot's Vector3: an authored stand_depth lands a hair over it.
        let origin =
            Vec3::new(0.0, self.freeboard - sink, 0.0).held() + self.pivot - (tilt * self.pivot);
        Transform3D::new(tilt, origin)
    }
}

/// MatchConfig.ScheduleAs: a constructor, where Godot is handed a class.
pub type Maker = Arc<
    dyn Fn(
            &Arc<SinkScenario>,
            f64,
            Option<&SimRng>,
            Option<&Arc<ShipStructure>>,
            Option<&Arc<SeaPhysics>>,
            Option<&Arc<must_sink::Choice>>,
            Option<&str>,
        ) -> SinkSchedule
        + Send
        + Sync,
>;
