//! What the sinking shows, each tick turned into cues by its planners; nothing reaches the sim.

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

/// Seconds: a tick's cue, and a little over.
pub const RAIN_HOLD: f32 = 0.25;
/// Metres over the sea: all the spray rains on an eye under RAIN_LOW, none over RAIN_HIGH.
pub const RAIN_LOW: f32 = 6.0;
pub const RAIN_HIGH: f32 = 18.0;

pub fn rain_reach(over_sea: f32) -> f32 {
    let t = ((RAIN_HIGH - over_sea) / (RAIN_HIGH - RAIN_LOW)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Metres.
pub const RAIN_SEEN: f32 = 30.0;
pub const ON_DECK: f64 = 0.6;
/// Metres; a shorter run of water streams down no deck.
pub const RUNNEL_LEAST: f64 = 1.0;
pub const RUNNEL_HOLD: f32 = crate::collapse_planner::SLIDE_TICKS as f32 / Ticks::RATE as f32;
pub const RUNNEL_LIFT: f64 = 0.015;

/// Unity's `MachineryPlanner` (C2).
pub trait MachineryCues {
    /// Her funnel's top, ship space.
    fn funnel(&self) -> Option<Vec3>;
    /// The funnel whose falling it coughs for already.
    fn funnel_fitting(&self) -> Option<&ShipFitting>;
    fn standing(&self, pose: &ShipPose, tick: i32) -> bool;
    fn plan(&mut self, from_tick: i32, tick: i32, events: &[SimEvent], cues: &mut Vec<FxCue>);
}

/// The Godot game's PieceViews.whole: one that can break stands as its first piece till it parts.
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
    /// `atmosphere` is the atmosphere's pressure as metres of sea (10 in Unity).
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

    pub fn cues(&self) -> &[FxCue] {
        &self.cues
    }

    /// A replay sought; the client clears its particles, flotsam, wetness and marks with it.
    pub fn clear(&mut self) {
        self.gash.reset();
    }
}
