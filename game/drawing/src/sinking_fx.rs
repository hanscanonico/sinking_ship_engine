//! What the sinking shows, step by step (Unity's `SinkingFx`, its planning half): each tick the
//! loop steps turned into cues by its planners — the iceberg's strike and the sea coming in
//! through the gash (`GashPlanner`), the sea round her as she sinks (`SeaPlanner`), her
//! machinery (C2's `MachineryPlanner`, through `MachineryCues`), things giving way
//! (`FailurePlanner`), and on her decks a deck giving way and loose gear sliding as she lurches
//! (`CollapsePlanner`). Once her hull has parted, every cue is played on the piece of her it is
//! on (`fx_pieces::of`). Nothing here reaches the sim.
//!
//! **Client glue** (what `SinkingFx.Step` and `GashFx` did with Unity objects): each step, call
//! `SinkingFx::step(previous, current, events)` with the snapshots either side of it and the
//! events it raised, then for each of `cues()`:
//! - find its piece with `fx_pieces::of(cue, pose, schedule, seats)` and play it on that
//!   piece's node (the whole ship's for piece 0 while she is whole);
//! - skip a cue whose `seat` is the eye's own (nobody sees their own splash);
//! - `Rent`: lay it in `GashRents`; `Flotsam`: `Flotsam::throw` from `position` (lifted to the
//!   sea if under it) to `end`, drifting `toward`;
//! - `Planks`, `Chunks`, `Slide`: hand to that piece's `DeckDebris` (rain before the eye only
//!   within `RAIN_SEEN`; a slide only where the eye's feet are within `ON_DECK` of the deck),
//!   and stream runnels down the run a slide returns (`RUNNEL_*`);
//! - `Rain`: rain spray before an eye out on deck for `RAIN_HOLD` seconds;
//! - anything else: particles as `GashFx` played them (see `fx_cue`).
//!
//! Between steps, `advance`-style time keeping is the client's: a seek back by more than half
//! a tick clears what is going and calls `SinkingFx::clear`.

use crate::collapse_planner::CollapsePlanner;
use crate::failure_planner::FailurePlanner;
use crate::fx_cue::FxCue;
use crate::gash_planner::GashPlanner;
use crate::sea_planner::{tick_of, SeaPlanner};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sink_schedule::SinkSchedule;
use sim::sinking::ship_fitting::ShipFitting;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How long the spray goes on raining once told, in seconds: a tick's cue, and a little over.
pub const RAIN_HOLD: f32 = 0.25;
/// A collapse rains planks before the eye only when it is this near, in metres.
pub const RAIN_SEEN: f32 = 30.0;
/// The eye stands on a deck a Slide cue names when its feet are this near the deck's height.
pub const ON_DECK: f64 = 0.6;
/// A run of water shorter than this, in metres, streams down no deck; it streams on for a
/// slide's beat, and lies this far over the planks.
pub const RUNNEL_LEAST: f64 = 1.0;
pub const RUNNEL_HOLD: f32 = crate::collapse_planner::SLIDE_TICKS as f32 / Ticks::RATE as f32;
pub const RUNNEL_LIFT: f64 = 0.015;

/// What the sinking's planners need of her machinery (Unity's `MachineryPlanner`, C2's): her
/// funnel's top and whether it stands, the funnel it already coughs for, and its own cues.
pub trait MachineryCues {
    /// Her funnel's top, ship space; none for no funnel.
    fn funnel(&self) -> Option<Vec3>;
    /// The funnel whose falling it coughs for already; none for none.
    fn funnel_fitting(&self) -> Option<&ShipFitting>;
    /// Whether her funnel still stands under a pose at a tick.
    fn standing(&self, pose: &ShipPose, tick: i32) -> bool;
    /// Its cues of the step from one tick to another.
    fn plan(&mut self, from_tick: i32, tick: i32, events: &[SimEvent], cues: &mut Vec<FxCue>);
}

/// Whether a pose has her whole (the Godot game's PieceViews.whole): a hull that never breaks
/// has no pieces, and one that can stands as its first piece alone till it parts.
pub fn whole(pose: &ShipPose) -> bool {
    pose.pieces.is_empty() || (pose.standing.len() == 1 && pose.standing[0] == 0)
}

pub struct SinkingFx {
    pub gash: GashPlanner,
    pub sea: SeaPlanner,
    pub machinery: Option<Box<dyn MachineryCues + Send + Sync>>,
    pub failures: FailurePlanner,
    pub collapses: CollapsePlanner,
    schedule: Arc<SinkSchedule>,
    cues: Vec<FxCue>,
}

impl SinkingFx {
    /// Her planners, for a layout sinking on a schedule; `atmosphere` is the atmosphere's
    /// pressure as metres of sea (10 in Unity); `machinery` C2's planner, none for none.
    pub fn new(
        schedule: Arc<SinkSchedule>,
        layout: Arc<ShipLayout>,
        atmosphere: f64,
        machinery: Option<Box<dyn MachineryCues + Send + Sync>>,
    ) -> SinkingFx {
        let covered = machinery
            .as_ref()
            .and_then(|m| m.funnel_fitting().map(|f| f.name.clone()));
        SinkingFx {
            gash: GashPlanner::new(
                Arc::clone(&schedule),
                layout.structure.clone(),
                Some(&layout),
                atmosphere,
            ),
            sea: SeaPlanner::new(Arc::clone(&layout), Arc::clone(&schedule)),
            failures: FailurePlanner::new(&layout, Arc::clone(&schedule), covered),
            collapses: CollapsePlanner::new(Arc::clone(&layout), Arc::clone(&schedule)),
            machinery,
            schedule,
            cues: Vec::new(),
        }
    }

    /// Plans a step's cues from its events: the step from one snapshot to the next.
    pub fn step(
        &mut self,
        previous: &Snapshot,
        current: &Snapshot,
        events: &[SimEvent],
    ) -> &[FxCue] {
        self.cues.clear();
        let tick = tick_of(current);
        let from = tick_of(previous);
        for told in events {
            if told.kind == EventKind::Holed {
                self.gash.strike(tick, &mut self.cues);
            }
        }

        self.gash.bursts(tick, &mut self.cues);
        let pose = self.schedule.pose_at(tick);
        self.gash.breach(from, tick, &pose, &mut self.cues);
        self.sea.plan(previous, current, events, &mut self.cues);
        if let Some(machinery) = self.machinery.as_mut() {
            machinery.plan(from, tick, events, &mut self.cues);
        }

        self.failures.plan(from, tick, events, &mut self.cues);
        let machinery = self.machinery.as_deref().map(|m| m as &dyn MachineryCues);
        self.collapses
            .plan(from, tick, events, machinery, &mut self.cues);
        &self.cues
    }

    /// The cues of the last step.
    pub fn cues(&self) -> &[FxCue] {
        &self.cues
    }

    /// Forgets what is going: a replay sought. The client clears its particles, flotsam,
    /// debris, wetness, rents and marks with it.
    pub fn clear(&mut self) {
        self.gash.reset();
    }
}
