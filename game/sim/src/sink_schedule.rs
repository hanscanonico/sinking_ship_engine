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
//! Ported from the C# `SinkSchedule.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::basis::Basis;
use crate::funnel_fall::FunnelFall;
use crate::index_rules::IndexRules;
use crate::match_config::MatchConfig;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use crate::sim_rng::SimRng;
use crate::sink_event::SinkEvent;
use crate::sink_keyframe::SinkKeyframe;
use crate::sink_scenario::SinkScenario;
use crate::sinking::cell_map::CellMap;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::must_sink;
use crate::sinking::paced_clock::PacedClock;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::sinking::water_fronts::WaterFronts;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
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
        todo!()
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
    hit: Option<Arc<IcebergHit>>,
    damage: Option<Arc<HitDamage>>,
    hit_tick: i32,
    /// The physics' sinking: how the hit was chosen, the bake, her cells, and the doors the ship shuts with the seconds each takes.
    choice: Option<Arc<must_sink::Choice>>,
    timeline: Option<Arc<SinkTimeline>>,
    cells: Option<Arc<CellMap>>,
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
    /// The sea's constants it was baked under (WaterFronts).
    sea: Option<Arc<SeaPhysics>>,
    /// What asking for poses keeps between asks — never match state, no snapshot or digest
    /// holds it. Behind a `Mutex` so a pose is asked with `&self` of the `Arc<SinkSchedule>`
    /// every reader shares; only the sim's thread asks (bots read the pose they are handed).
    cache: Mutex<PoseCache>,
}

/// What a schedule keeps between asks for poses (PoseAt, Physical, WaterFronts): the C#
/// schedule's own mutable fields, gathered behind its one lock.
#[derive(Default)]
struct PoseCache {
    /// The poses last asked for and their ticks, the latest first (PoseAt): the ticks a frame asks about — the host's and the client's, the tick shown and the one before it, the sound's a second back, the contact watch's ahead — each built once.
    kept_ticks: Vec<i32>,
    kept_poses: Vec<Arc<ShipPose>>,
    /// Where each cell's first water has run to (WaterFronts), made from the timeline as it has come, and how many rows of it then; `None` for none.
    fronts: Option<Arc<WaterFronts>>,
    fronts_of: i32,
    /// What the poses Physical made last hold that the next share while it is the same to the bit, a pose being a value nobody changes (PoseAt): the last SharedRows rows their flows were read from, with those flows, the slot the next row made takes; how many failures the last pose had opened and that Opened; and each door's share shut and that DoorsShut, with a second set of shares to work the next tick's into.
    shared_rows: Vec<i32>,
    shared_flows: Vec<Arc<Vec<f64>>>,
    next_row: i32,
    shared_failures: i32,
    shared_opened: Arc<IndexMap<String, i32>>,
    shared_shut: Option<Arc<IndexMap<String, f64>>>,
    shared_shares: Vec<f64>,
    shares: Vec<f64>,
}

/// A schedule of a tool's or a test's own (C#: a subclass of SinkSchedule overriding its
/// virtual methods; HeldPose, the tests' fixed and scripted schedules). Each method answers
/// in place of the base's, or `None` to leave it to the base. Made through a Maker
/// (MatchConfig.ScheduleAs) or `SinkSchedule::with_hooks`.
pub trait SinkScheduleHooks: Send + Sync {
    /// Posed: her pose at a tick, built afresh.
    fn posed(&self, schedule: &SinkSchedule, tick: i32) -> Option<ShipPose> {
        None
    }

    /// PhysicsTick: the match tick so many seconds of physics after the hit.
    fn physics_tick(&self, schedule: &SinkSchedule, seconds: f64) -> Option<i32> {
        None
    }

    /// PieceGoneTick: the tick a piece of her is wholly under and going down.
    fn piece_gone_tick(&self, schedule: &SinkSchedule, piece: i32) -> Option<i32> {
        None
    }

    /// Passages: the openings water can pass after the hit.
    fn passages(&self, schedule: &SinkSchedule) -> Option<Vec<ShipOpening>> {
        None
    }

    /// Timeline: the bake, `Some(None)` for none.
    fn timeline(&self, schedule: &SinkSchedule) -> Option<Option<Arc<SinkTimeline>>> {
        None
    }
}

impl SinkSchedule {
    /// The phases the physics names, from where she stands (§5b.4) — Breaking while a hinge forms in her (SH33) — past these many degrees of list she is capsizing, past these listing; past these of trim she is by the head or the stern — whichever lean is the more of its own mark (est.).
    pub const CAPSIZING_DEG: f64 = 30.0;

    pub const LISTING_DEG: f64 = 5.0;

    pub const TRIMMED_DEG: f64 = 2.0;

    /// How many ticks' poses are kept to be handed out again (PoseAt).
    pub const KEPT_POSES: i32 = 8;

    /// How many rows of flows Physical keeps to hand on (_sharedRows).
    const SHARED_ROWS: i32 = 4;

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
        todo!()
    }

    /// The schedule of a config's match: its scenario on its ship, its sinking as the config has it baked or received (MatchConfig.Sinking), its funnels' falls placed on her decks (PlaceFalls). Built as madeAs, a SinkSchedule of a tool's own (MatchConfig.ScheduleAs), when one is given — the same schedule, its class another. Its sea and its pacing are the config's Data folder's.
    /// C# defaults: madeAs = null.
    pub fn for_match(config: &MatchConfig, made_as: Option<Maker>) -> SinkSchedule {
        todo!()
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
        todo!()
    }

    /// The match tick so many seconds of physics after the hit, or -1 without a physical sinking: where a tool jumps to a moment of the sinking (MatchJump), and by which a page of the timeline is due at a client (TimelineStream).
    /// C# `virtual`: answered by SinkScheduleHooks where a schedule has them.
    pub fn physics_tick(&self, seconds: f64) -> i32 {
        todo!()
    }

    /// The physics second after the hit a match tick stands at, or 0 without a physical sinking: what a transcript tells of how far the sinking had come.
    pub fn physics_at(&self, tick: i32) -> f64 {
        todo!()
    }

    /// Her pose at a tick: built the first time it is asked for and handed out again to everyone who asks for that tick while it is kept — a value nobody changes (ShipPose), the same answer a fresh schedule builds (D7).
    pub fn pose_at(&self, tick: i32) -> Arc<ShipPose> {
        todo!()
    }

    /// Her pose at a tick, built afresh: the one place a pose is made (PoseAt), and what a schedule of a tool's or a test's own overrides to make its poses (SinkScheduleHooks::posed).
    pub fn posed(&self, tick: i32) -> ShipPose {
        todo!()
    }

    /// Where each cell's first water has run to (WaterFronts, #642): a pure function of the timeline, made once — again as more of a timeline still coming comes — `None` without a physical sinking or with no cell spreading. Her whole ship's cells: a piece she breaks into keeps its water as before.
    pub fn water_fronts(&self) -> Option<Arc<WaterFronts>> {
        todo!()
    }

    /// Her trim and heel at a tick, in degrees, as her bake has them (LeansOf): her first piece's, which her pose at the tick has (Physical), read the same way but without the rest of the pose — what the HUD's phase banner asks each frame (#410).
    pub fn leans_at(&self, tick: i32) -> Vec<f64> {
        todo!()
    }

    /// Her pose at a tick as PoseAt has it but for what is in her — where she and each piece of her standing then stand, and her watertight doors — read off the timeline alone, never kept: the frames a ShapeWarmer foresees her pieces turning onto, asked off the main thread. Null without a physical sinking.
    pub fn placed_at(&self, tick: i32) -> Option<Arc<ShipPose>> {
        todo!()
    }

    /// Her trim and heel in degrees — positive bow down and starboard down — under a turn, the world's axes of her ship's: the one reading of a physics attitude's leans, for a pose and for every label read off a timeline (OutcomeClassifier).
    pub fn leans_of(turn: Basis) -> Vec<f64> {
        todo!()
    }

    /// Every event of an authored scenario, and every collapse and railing failure a funnel's fall brings (PlaceFalls), that has happened by a tick, in its order.
    pub fn fired(&self, tick: i32) -> Vec<Scheduled> {
        todo!()
    }

    /// What the sinking announces on a tick: the iceberg striking, then every telegraph that starts, then every event that happens, each in the scenario's order.
    pub fn events_at(&self, tick: i32) -> Vec<SimEvent> {
        todo!()
    }

    /// The tick the sinking ends on: the bake's last kept second, or an authored fixture's last keyframe. What was the cap, before the physics (§5b.4).
    pub fn end_tick(&self) -> i32 {
        todo!()
    }

    /// The tick she is wholly under the sea and going down, or -1 when she never is: an authored fixture, or an explicit hit she floats on.
    pub fn gone_tick(&self) -> i32 {
        todo!()
    }

    /// The tick a piece of her (SinkTimeline.Spans) is wholly under the sea and going down, or -1 when it never is: what puts out whoever is still in it then — the whole ship's, GoneTick, without a physical sinking.
    /// C# `virtual`: answered by SinkScheduleHooks where a schedule has them.
    pub fn piece_gone_tick(&self, piece: i32) -> i32 {
        todo!()
    }

    /// Her structure cut to a piece of her (PieceStructure): her own for the whole ship.
    pub fn structure_of(&self, piece: i32) -> Arc<ShipStructure> {
        todo!()
    }

    /// How many pieces of her the timeline has (SinkTimeline.Spans): 1 while she does not break, or without a physical sinking.
    pub fn piece_count(&self) -> i32 {
        todo!()
    }

    /// Where a piece runs along her, and the piece it broke from (SinkTimeline.SpanOf, SinkTimeline.Parents).
    pub fn span_of(&self, piece: i32) -> Vec2 {
        todo!()
    }

    pub fn parent_of(&self, piece: i32) -> i32 {
        todo!()
    }

    /// The tick the plunge begins — her main deck under the sea, or an authored fixture's Plunge — or -1 for never.
    pub fn plunge_tick(&self) -> i32 {
        todo!()
    }

    /// How the match's hit was chosen and baked, or null without a physical sinking.
    pub fn choice(&self) -> Option<Arc<must_sink::Choice>> {
        todo!()
    }

    /// The openings water can pass after the hit, as the physics has them (SinkStepper): those that start open or were left open, and the gash's — a door the ship shuts, while the pose has it open. Empty without a physical sinking.
    /// C# `virtual`: SinkScheduleHooks::passages.
    pub fn passages(&self) -> Vec<ShipOpening> {
        todo!()
    }

    /// What is shut until it fails, with the failures stage on (SinkFailures.Shut): water passes it while the pose has it leaking or given way (ShipPose.Opened).
    pub fn failing(&self) -> &[ShipOpening] {
        todo!()
    }

    /// Every event of an authored scenario, and every collapse and railing failure a funnel's fall brings (PlaceFalls), whenever it happens: what a scene builds for. (The Godot game's scheduled(): a class and a function cannot share a name here.)
    pub fn scheduled_events(&self) -> &[Scheduled] {
        todo!()
    }

    /// The bake, or null without a physical sinking.
    /// C# `virtual`: answered by SinkScheduleHooks where a schedule has them.
    pub fn timeline(&self) -> Option<Arc<SinkTimeline>> {
        todo!()
    }

    /// The match's iceberg hit as drawn, or null for none.
    pub fn hit(&self) -> Option<Arc<IcebergHit>> {
        todo!()
    }

    /// What the hit does to the ship — its gash and the fittings it finds — or null for none.
    pub fn damage(&self) -> Option<Arc<HitDamage>> {
        todo!()
    }

    /// The tick the iceberg strikes, or -1 for none.
    pub fn hit_tick(&self) -> i32 {
        todo!()
    }

    /// The name of the phase the sinking is in at a tick, or "" before it has one. The physics' is named from where she stands then (§5b.4): Holed until a cell takes water, then Flooding; Listing, By the head or By the stern once she leans past their marks; Capsizing past its list; Aground once she has touched the bottom; Afloat once the water has stopped. An authored fixture's is the last keyframe's by then that names one.
    pub fn phase_at(&self, tick: i32) -> String {
        todo!()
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
