//! The one water-and-air authority (D7, D13): the ship's pose at any tick, the water in every
//! cell and the air trapped over it, which watertight doors are shut, what the sinking has
//! announced, and the iceberg hit — where it struck and when. A physical scenario's sinking is
//! baked once, at match start, from the hit the must-sink rule chose (MustSink) or the explicit
//! one the scenario gives — or received baked, from the host (D11): SinkBake's timeline
//! (SinkTimeline), read between its kept states — her attitude blended from one to the next as
//! the timeline blends it, the sea, each cell's water and each cell's pocket carried between
//! them — her trim and heel read off it for the HUD and every reader, its lurches warned, and
//! the phase she is in named from where she stands; what lights each cell, what has given way,
//! and her funnels' falls (SH31) — a funnel landing on a roof too light for it collapses it,
//! and breaks the railings it lands across, as the authored collapses and railing failures did
//! (PlaceFalls). A hull that breaks (SH33) has a pose per piece: each piece of her the bake
//! followed is her structure cut to its stretch (PieceStructure), turning about its own centre
//! of mass, which keeps the place across the world it had under the pose of the piece it broke
//! from as it broke; its cells' water and air are the timeline's for the piece of her they were
//! part of then. Its physics seconds become match ticks once, through her paced clock (Q20,
//! SinkPacing) — quickened by the scenario's clock — and Ticks (D2). An authored fixture plays
//! its keyframes and events. Either way, once built it is a pure function of (ship, scenario,
//! seed, tick) — nothing a player does moves it, and it is never stored in a snapshot (D5). The
//! Godot game's walk of a piece's cells in the game's extension (NativePose) is not ported: the
//! GDScript it stands in for is the one path here.
//!
//! Ported from the C# `SinkSchedule.cs`.

use crate::aabb::Aabb;
use crate::basis::Basis;
use crate::funnel_fall::FunnelFall;
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
use crate::seed_streams::SeedStreams;
use crate::ship_layout::ShipLayout;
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

/// One of an authored scenario's events, placed on this match's ticks.
#[derive(Clone, Debug)]
pub struct Scheduled {
    pub event: SinkEvent,
    /// The tick its telegraph starts: At, for what is not telegraphed.
    pub warned_at: i32,
    /// The tick it happens.
    pub at: i32,
    /// The tick it is over: a lurch's swing is back; anything else, At.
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

/// The one water-and-air authority (D7, D13): the ship's pose at any tick, the water in every cell and the air trapped over it, which watertight doors are shut, what the sinking has announced, and the iceberg hit — where it struck and when. A physical scenario's sinking is baked once, at match start, from the hit the must-sink rule chose (MustSink) or the explicit one the scenario gives — or received baked, from the host (D11): SinkBake's timeline (SinkTimeline), read between its kept states — her attitude blended from one to the next as the timeline blends it, the sea, each cell's water and each cell's pocket carried between them — her trim and heel read off it for the HUD and every reader, its lurches warned, and the phase she is in named from where she stands; what lights each cell, what has given way, and her funnels' falls (SH31) — a funnel landing on a roof too light for it collapses it, and breaks the railings it lands across, as the authored collapses and railing failures did (PlaceFalls). A hull that breaks (SH33) has a pose per piece: each piece of her the bake followed is her structure cut to its stretch (PieceStructure), turning about its own centre of mass, which keeps the place across the world it had under the pose of the piece it broke from as it broke; its cells' water and air are the timeline's for the piece of her they were part of then. Its physics seconds become match ticks once, through her paced clock (Q20, SinkPacing) — quickened by the scenario's clock — and Ticks (D2). An authored fixture plays its keyframes and events. Either way, once built it is a pure function of (ship, scenario, seed, tick) — nothing a player does moves it, and it is never stored in a snapshot (D5). The Godot game's walk of a piece's cells in the game's extension (NativePose) is not ported: the GDScript it stands in for is the one path here.
pub struct SinkSchedule {
    freeboard: f64,
    pivot: Vec3,
    start_tick: i32,
    keyframe_ticks: Vec<i32>,
    keyframes: Vec<SinkKeyframe>,
    /// In the scenario's order.
    events: Vec<Scheduled>,
    hit_tick: i32,
    /// The physics' sinking, `None` for an authored one; and the doors the ship shuts with the seconds each takes.
    baked: Option<Baked>,
    /// Her cells, when she has a structure but is never struck and rides at rest — no hit, no keyframes: every one of them dry, as her cells are before any hit; else null.
    dry_cells: Option<Arc<CellMap>>,
    doors: Vec<String>,
    door_times: Vec<f64>,
    passages: Vec<ShipOpening>,
    failing: Vec<ShipOpening>,
    clock: f64,
    /// Physics seconds after the hit to match seconds, by how far she has flooded (Q20): the physics' own, one to one, until a timeline paces it.
    paced: PacedClock,
    /// What the physics announces, on its ticks, in the timeline's order; and the tick she is gone, or -1.
    physics_events: Vec<SimEvent>,
    gone_tick: i32,
    plunge_tick: i32,
    /// Per piece of her (SinkTimeline.Spans): its structure, its cells, its centre of mass, the place across the world that centre keeps (its pivot's while she is whole), every one of its cells' place among the timeline's — a leaf's that it was part of — and the tick it goes, -1 for never; and per hinge, the tick it started and the tick it parted the piece — or its time ran out, for one that held — and the piece it formed in.
    structures: Vec<Arc<ShipStructure>>,
    piece_cells: Vec<Arc<CellMap>>,
    pivots: Vec<Vec3>,
    anchors: Vec<Vec3>,
    cell_of: Vec<Vec<i32>>,
    gone_ticks: Vec<i32>,
    hinge_ticks: Vec<i32>,
    hinge_pieces: Vec<i32>,
    /// The physics' lurches — the ticks each is warned, swings and is over, and the list it swings her by; the tick a cell first takes water, or -1; the tick the water stopped with her afloat, or -1; and the tick she first touches the bottom, or -1.
    lurch_ticks: Vec<i32>,
    lurch_heels: Vec<f64>,
    flooding_tick: i32,
    afloat_tick: i32,
    /// What has given way, in the timeline's order: each failure's tick, what it names and how far it has gone (ShipPose.Opened); and her funnels' falls, in the same order.
    failed_ticks: Vec<i32>,
    failed_names: Vec<String>,
    failed_states: Vec<u8>,
    falls: Vec<FunnelFall>,
    aground_tick: i32,
    /// What a schedule of a tool's or a test's own does in place of the base (the C#
    /// subclasses' overrides of Posed, PhysicsTick, PieceGoneTick, Passages and Timeline);
    /// `None` for the match's own.
    hooks: Option<Arc<dyn SinkScheduleHooks>>,
    /// What asking for poses keeps between asks — never match state, no snapshot or digest
    /// holds it. Behind a `Mutex` so a pose is asked with `&self` of the `Arc<SinkSchedule>`
    /// every reader shares; only the sim's thread asks (bots read the pose they are handed).
    cache: Mutex<PoseCache>,
}

/// A physical sinking, whole: the hit and how it was chosen, its damage, the bake, her cells
/// and the sea's constants it was baked under (WaterFronts). All of them or none.
struct Baked {
    choice: Arc<must_sink::Choice>,
    hit: Arc<IcebergHit>,
    damage: Arc<HitDamage>,
    timeline: Arc<SinkTimeline>,
    cells: Arc<CellMap>,
    sea: Arc<SeaPhysics>,
}

/// What a schedule keeps between asks for poses (PoseAt, WaterFronts): the C# schedule's own
/// mutable fields, gathered behind its one lock. The C#'s shared rows of flows and shared
/// door maps, which hand one pose's arrays on to the next, are not kept: a pose here owns
/// its flows and maps, so each is read afresh — the same values.
struct PoseCache {
    /// The poses last asked for and their ticks, the latest first (PoseAt): the ticks a frame asks about — the host's and the client's, the tick shown and the one before it, the sound's a second back, the contact watch's ahead — each built once.
    kept_ticks: Vec<i32>,
    kept_poses: Vec<Arc<ShipPose>>,
    /// Where each cell's first water has run to (WaterFronts), made from the timeline as it has come, and how many rows of it then; `None` for none.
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

/// A schedule of a tool's or a test's own (C#: a subclass of SinkSchedule overriding its
/// virtual methods; HeldPose, the tests' fixed and scripted schedules). Each method answers
/// in place of the base's, or `None` to leave it to the base. Made through a Maker
/// (MatchConfig.ScheduleAs) or `SinkSchedule::with_hooks`.
pub trait SinkScheduleHooks: Send + Sync {
    /// Posed: her pose at a tick, built afresh.
    fn posed(&self, _schedule: &SinkSchedule, _tick: i32) -> Option<ShipPose> {
        None
    }

    /// PhysicsTick: the match tick so many seconds of physics after the hit.
    fn physics_tick(&self, _schedule: &SinkSchedule, _seconds: f64) -> Option<i32> {
        None
    }

    /// PieceGoneTick: the tick a piece of her is wholly under and going down.
    fn piece_gone_tick(&self, _schedule: &SinkSchedule, _piece: i32) -> Option<i32> {
        None
    }

    /// Passages: the openings water can pass after the hit.
    fn passages(&self, _schedule: &SinkSchedule) -> Option<Vec<ShipOpening>> {
        None
    }

    /// Timeline: the bake, `Some(None)` for none.
    fn timeline(&self, _schedule: &SinkSchedule) -> Option<Option<Arc<SinkTimeline>>> {
        None
    }
}

/// The four corners of a box's floor.
fn floor_corners(box_: Aabb) -> [Vec3; 4] {
    [
        box_.position,
        box_.position + Vec3::new(box_.size.x, 0.0, 0.0),
        box_.position + Vec3::new(0.0, 0.0, box_.size.z),
        box_.position + Vec3::new(box_.size.x, 0.0, box_.size.z),
    ]
}

/// The Data folder a physical schedule given no sea or pacing reads them from.
fn needed(data_root: Option<&str>) -> &str {
    data_root.unwrap_or_else(|| {
        panic!(
            "dataRoot: a physical schedule needs its sea and its pacing, or the Data folder to read them from"
        )
    })
}

/// C#'s `Array.IndexOf` on an `int[]`: the first place a value stands, or -1.
fn index_of(values: &[i32], value: i32) -> i32 {
    values
        .iter()
        .position(|&one| one == value)
        .map_or(-1, |at| at as i32)
}

impl SinkSchedule {
    /// The phases the physics names, from where she stands (§5b.4) — Breaking while a hinge forms in her (SH33) — past these many degrees of list she is capsizing, past these listing; past these of trim she is by the head or the stern — whichever lean is the more of its own mark (est.).
    pub const CAPSIZING_DEG: f64 = 30.0;

    pub const LISTING_DEG: f64 = 5.0;

    pub const TRIMMED_DEG: f64 = 2.0;

    /// How many ticks' poses are kept to be handed out again (PoseAt).
    pub const KEPT_POSES: i32 = 8;

    /// Every phase the physics names (PhysicalPhase), as the banner words them: what the catalogs each hold a line for.
    pub const PHASES: &'static [&str] = &[
        "Holed",
        "Flooding",
        "Listing",
        "By the head",
        "By the stern",
        "Capsizing",
        "Breaking",
        "Afloat",
        "Aground",
    ];

    /// The sink stream is the sinking stream, SeedStreams' (match seed, "sink"), and this is the only place it is drawn (D4): the must-sink rule draws every hit it tries from it, on a structure — the hit, then its unevenness, the doors that jam and the openings left open — before the accepted bake, under a sea's physics; or, given a choice — a bake already made, or received — it draws and bakes nothing. Without a structure — the menu's backdrop — no hit is struck. A physical scenario given no sea, or no pacing of its own, reads the Data folder at dataRoot for them, as the Godot game loads its data's.
    /// C# defaults: structure = null, sea = null, chosen = null, dataRoot = null.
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
            aground_tick: -1,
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
        schedule.paced = pacing.clock_of(&timeline.sunk);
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
            let tick = schedule.tick_of(timeline_event.seconds);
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

        // Made as her match loads, not at the first pose after the hit: half a second on the
        // Titanic would be a hitch mid-match.
        if timeline.is_whole() {
            schedule.water_fronts();
        }

        schedule
    }

    /// Every piece of her the timeline has, cut from a structure (PieceStructure): its structure, cells and centre of mass, where each of its cells' numbers lie in the timeline — the first leaf of it that has the cell — and where across the world its centre keeps its place: under the pose of the piece it broke from at the second it did.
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

    /// The schedule of a config's match: its scenario on its ship, its sinking as the config has it baked or received (MatchConfig.Sinking), its funnels' falls placed on her decks (PlaceFalls). Built as madeAs, a SinkSchedule of a tool's own (MatchConfig.ScheduleAs), when one is given — the same schedule, its class another. Its sea and its pacing are the config's Data folder's.
    /// C# defaults: madeAs = null.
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
        schedule
    }

    /// The same schedule answering through hooks of a tool's or a test's own (a C# subclass).
    pub fn with_hooks(mut self, hooks: Arc<dyn SinkScheduleHooks>) -> SinkSchedule {
        self.hooks = Some(hooks);
        self
    }

    /// Places what each funnel's fall does on a layout as the authored collapses and railing failures were placed: the roofs too light for it that it lands on collapse on its landing tick, telegraphed from its creak, and the railings it lands across, so tall, fail then — what lies under it Surfaces' to say, on a grid of the rules' cells.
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

    /// The fall an event — a FunnelFalling on a tick — places of the funnel of a structure it names: creaking from its warning, landing its fall's time on.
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

    /// The match tick so many seconds of physics after the hit is, through her paced clock, quickened by the scenario's (Q20), and Ticks: the one conversion.
    fn tick_of(&self, seconds: f64) -> i32 {
        self.hit_tick + Ticks::from_seconds(self.paced.match_of(seconds) / self.clock)
    }

    /// The match tick so many seconds of physics after the hit, or -1 without a physical sinking: where a tool jumps to a moment of the sinking (MatchJump), and by which a page of the timeline is due at a client (TimelineStream).
    /// C# `virtual`: answered by SinkScheduleHooks where a schedule has them.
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

    /// The physics second after the hit a match tick stands at: Ticks' answer, through the scenario's clock and her paced clock — the one mapping, read the other way.
    fn seconds_at(&self, tick: i32) -> f64 {
        self.paced
            .physics_of(Ticks::to_seconds(tick - self.hit_tick) * self.clock)
    }

    /// The physics second after the hit a match tick stands at, or 0 without a physical sinking: what a transcript tells of how far the sinking had come.
    pub fn physics_at(&self, tick: i32) -> f64 {
        if self.baked.is_some() {
            self.seconds_at(tick)
        } else {
            0.0
        }
    }

    /// How far, 0…1, a tick's physics second stands from a kept state to the next.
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

    /// The kept state a tick stands at or after, the next, the weight between them and its physics second: the hit's first state, and 0, before the hit.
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

    /// Her pose at a tick: built the first time it is asked for and handed out again to everyone who asks for that tick while it is kept — a value nobody changes (ShipPose), the same answer a fresh schedule builds (D7).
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

    /// Her pose at a tick, built afresh: the one place a pose is made (PoseAt), and what a schedule of a tool's or a test's own overrides to make its poses (SinkScheduleHooks::posed).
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
            physical.share_with_pieces();
            return physical;
        }

        let mut pose = self.keyframed(tick);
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

    /// A pose with her cells, each dry: its water at its floor's lowest corner, as the bake has a cell before any hit — not the sea, which an authored pose's points read in her where it has no cells.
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

    /// What the scheduled events have done to a pose by a tick — the telegraphs running, the collapses and railing failures that have happened — and the heel the lurch under way adds to it, which it gives.
    fn happened(&self, pose: &mut ShipPose, tick: i32) -> f64 {
        let mut swing = 0.0;
        for scheduled in &self.events {
            let sink_event = &scheduled.event;
            if tick >= scheduled.warned_at && tick < scheduled.at {
                if sink_event.kind == sink_event::EventKind::Lurch {
                    pose.lurch_warning = sink_event.heel_deg;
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

    /// The pose the bake has at a tick, read between the two kept states either side of its physics second: her rotation blended from one to the other (SinkTimeline.Blend), the sea's height up her and every cell's water carried between them, and every cell's pocket as the timeline reads it (SinkTimeline.Pocket); at rest before the hit and as last kept after the end. She turns about her centre of mass, which keeps its place across the world, and stands as high as the sea up her says — at rest at her freeboard, as an authored pose does. Her trim and heel are read off the rotation.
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

            // Each passage's flow as SinkTimeline.Flow reads it, its stretch of flows at once.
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
                pose.lurch_warning = self.lurch_heels[lurch];
            } else if tick >= self.lurch_ticks[(lurch * 3) + 1]
                && tick < self.lurch_ticks[(lurch * 3) + 2]
            {
                pose.lurch = self.lurch_heels[lurch];
            }
        }

        pose
    }

    /// Where each cell's first water has run to (WaterFronts, #642): a pure function of the timeline, made once — again as more of a timeline still coming comes — `None` without a physical sinking or with no cell spreading. Her whole ship's cells: a piece she breaks into keeps its water as before.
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

        // A cell holding water already as its first front starts — through a leak or a deck's
        // gaps, which start none — keeps it everywhere.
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

    /// Whether a cell of her whole ship holds water at a kept state: more than CellMap.Dry over its floor's lowest corner as she lies then.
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

    /// Her trim and heel at a tick, in degrees, as her bake has them (LeansOf): her first piece's, which her pose at the tick has (Physical), read the same way but without the rest of the pose — what the HUD's phase banner asks each frame (#410).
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

    /// A piece's pose some weight of the way from a kept state to the next, so many seconds of physics after the hit (Physical): where the piece of her standing then that it is part of — or, once it has broken, the first it broke into — stands, with its rotation and sea, turned about its centre of mass, which keeps its place across the world, as high as the sea up it says; its own cells' water and air as the timeline has them.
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

    /// A piece's pose as PiecePose has it, but for its cells: where it stands.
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

    /// Her watertight doors on a pose, at a tick, so many seconds after the hit: those failed, jammed or open (Opened), and how far each the ship shuts is shut.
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

    /// Her pose at a tick as PoseAt has it but for what is in her — where she and each piece of her standing then stand, and her watertight doors — read off the timeline alone, never kept: the frames a ShapeWarmer foresees her pieces turning onto, asked off the main thread. Null without a physical sinking.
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

    /// The piece of her standing so many seconds after the hit that a piece is part of — itself, or a piece it broke from that had not broken by then — or, once it has broken by then, the first it broke into: whose place in the world it has.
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

    /// Her trim and heel in degrees — positive bow down and starboard down — under a turn, the world's axes of her ship's: the one reading of a physics attitude's leans, for a pose and for every label read off a timeline (OutcomeClassifier).
    pub fn leans_of(turn: Basis) -> Vec<f64> {
        let trim = SimMath::rad_to_deg(SimMath::atan2(-turn.x().y, turn.x().x));
        vec![
            trim,
            SimMath::rad_to_deg(SimMath::atan2(turn.y().z, turn.z().z)),
        ]
    }

    /// Every event of an authored scenario, and every collapse and railing failure a funnel's fall brings (PlaceFalls), that has happened by a tick, in its order.
    pub fn fired(&self, tick: i32) -> Vec<Scheduled> {
        self.events
            .iter()
            .filter(|scheduled| scheduled.at <= tick)
            .cloned()
            .collect()
    }

    /// What the sinking announces on a tick: the iceberg striking, then every telegraph that starts, then every event that happens, each in the scenario's order.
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

    /// The tick the sinking ends on: the bake's last kept second, or an authored fixture's last keyframe. What was the cap, before the physics (§5b.4).
    pub fn end_tick(&self) -> i32 {
        if let Some(baked) = &self.baked {
            return self.tick_of(baked.timeline.length());
        }

        match self.keyframe_ticks.last() {
            None => -1,
            Some(last) => self.start_tick + last,
        }
    }

    /// The tick she is wholly under the sea and going down, or -1 when she never is: an authored fixture, or an explicit hit she floats on.
    pub fn gone_tick(&self) -> i32 {
        self.gone_tick
    }

    /// The tick a piece of her (SinkTimeline.Spans) is wholly under the sea and going down, or -1 when it never is: what puts out whoever is still in it then — the whole ship's, GoneTick, without a physical sinking.
    /// C# `virtual`: answered by SinkScheduleHooks where a schedule has them.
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

    /// Her structure cut to a piece of her (PieceStructure): her own for the whole ship.
    pub fn structure_of(&self, piece: i32) -> Arc<ShipStructure> {
        Arc::clone(&self.structures[piece as usize])
    }

    /// How many pieces of her the timeline has (SinkTimeline.Spans): 1 while she does not break, or without a physical sinking.
    pub fn piece_count(&self) -> i32 {
        SimMath::max_i32(self.structures.len() as i32, 1)
    }

    /// Where a piece runs along her, and the piece it broke from (SinkTimeline.SpanOf, SinkTimeline.Parents).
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

    /// The tick the plunge begins — her main deck under the sea, or an authored fixture's Plunge — or -1 for never.
    pub fn plunge_tick(&self) -> i32 {
        self.plunge_tick
    }

    /// How the match's hit was chosen and baked, or null without a physical sinking.
    pub fn choice(&self) -> Option<Arc<must_sink::Choice>> {
        self.baked.as_ref().map(|baked| Arc::clone(&baked.choice))
    }

    /// The openings water can pass after the hit, as the physics has them (SinkStepper): those that start open or were left open, and the gash's — a door the ship shuts, while the pose has it open. Empty without a physical sinking.
    /// C# `virtual`: SinkScheduleHooks::passages.
    pub fn passages(&self) -> Vec<ShipOpening> {
        if let Some(answer) = self.hooks.as_ref().and_then(|hooks| hooks.passages(self)) {
            return answer;
        }

        self.passages.clone()
    }

    /// What is shut until it fails, with the failures stage on (SinkFailures.Shut): water passes it while the pose has it leaking or given way (ShipPose.Opened).
    pub fn failing(&self) -> &[ShipOpening] {
        &self.failing
    }

    /// Every event of an authored scenario, and every collapse and railing failure a funnel's fall brings (PlaceFalls), whenever it happens: what a scene builds for. (The Godot game's scheduled(): a class and a function cannot share a name here.)
    pub fn scheduled_events(&self) -> &[Scheduled] {
        &self.events
    }

    /// The bake, or null without a physical sinking.
    /// C# `virtual`: answered by SinkScheduleHooks where a schedule has them.
    pub fn timeline(&self) -> Option<Arc<SinkTimeline>> {
        if let Some(answer) = self.hooks.as_ref().and_then(|hooks| hooks.timeline(self)) {
            return answer;
        }

        self.baked.as_ref().map(|baked| Arc::clone(&baked.timeline))
    }

    /// The match's iceberg hit as drawn, or null for none.
    pub fn hit(&self) -> Option<Arc<IcebergHit>> {
        self.baked.as_ref().map(|baked| Arc::clone(&baked.hit))
    }

    /// What the hit does to the ship — its gash and the fittings it finds — or null for none.
    pub fn damage(&self) -> Option<Arc<HitDamage>> {
        self.baked.as_ref().map(|baked| Arc::clone(&baked.damage))
    }

    /// The tick the iceberg strikes, or -1 for none.
    pub fn hit_tick(&self) -> i32 {
        self.hit_tick
    }

    /// The name of the phase the sinking is in at a tick, or "" before it has one. The physics' is named from where she stands then (§5b.4): Holed until a cell takes water, then Flooding; Listing, By the head or By the stern once she leans past their marks; Capsizing past its list; Aground once she has touched the bottom; Afloat once the water has stopped. An authored fixture's is the last keyframe's by then that names one.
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

    /// The phase a tick has from how she leans — or else from her water.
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

    /// The keyframes' pose at a tick, before any event.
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

    /// Positive trim turns the bow (+x) down and positive heel turns starboard (+z) down, both about the scenario's pivot; then the ship drops by the sink.
    fn transform_of(&self, sink: f64, trim_deg: f64, heel_deg: f64) -> Transform3D {
        let tilt = Basis::from_axis_angle(Vec3::BACK, -SimMath::deg_to_rad(trim_deg))
            * Basis::from_axis_angle(Vec3::RIGHT, SimMath::deg_to_rad(heel_deg));

        // How far she has dropped is held as a Godot Vector3 holds it: a deck an authored
        // sinking puts a rule's depth under the sea (stand_depth, 0.4 m) stands that depth
        // under it as the 32-bit float has it, a hair over, and a swimmer over it swims on
        // where the double, a hair under, stood it up (test_swimming's submerged edge).
        let origin =
            Vec3::new(0.0, self.freeboard - sink, 0.0).held() + self.pivot - (tilt * self.pivot);
        Transform3D::new(tilt, origin)
    }
}

/// What makes a schedule of a tool's own (ForMatch, MatchConfig.ScheduleAs): its constructor, where the Godot game is handed its class.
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
