//! What the sinking shows, each tick turned into cues by its planners; nothing reaches the sim.

use crate::burst_planner::BurstPlanner;
use crate::collapse_planner::CollapsePlanner;
use crate::failure_planner::FailurePlanner;
use crate::fx_cue::{FxCue, MachineryCues};
use crate::gash_planner::GashPlanner;
use crate::sea_planner::{tick_of, SeaPlanner};
use sim::ship_layout::ShipLayout;
use sim::sim_event::{EventKind, SimEvent};
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use std::sync::Arc;

/// Seconds: a tick's cue, and a little over.
pub const RAIN_HOLD: f32 = 0.25;
/// Metres over the sea: all the spray rains on an eye under RAIN_LOW, none over RAIN_HIGH.
pub const RAIN_LOW: f32 = 6.0;
pub const RAIN_HIGH: f32 = 18.0;

pub fn rain_reach(over_sea: f32) -> f32 {
    let t = ((RAIN_HIGH - over_sea) / (RAIN_HIGH - RAIN_LOW)).clamp(0.0, 1.0);
    crate::maths::ease(t)
}
/// Metres.
pub const RAIN_SEEN: f32 = 30.0;
pub const ON_DECK: f64 = 0.6;
/// Metres; a shorter run of water streams down no deck.
pub const RUNNEL_LEAST: f64 = 1.0;
pub const RUNNEL_HOLD: f32 = crate::collapse_planner::SLIDE_TICKS as f32 / Ticks::RATE as f32;
pub const RUNNEL_LIFT: f64 = 0.015;

pub struct SinkingFx {
    pub gash: GashPlanner,
    pub sea: SeaPlanner,
    pub machinery: Option<Box<dyn MachineryCues + Send + Sync>>,
    pub failures: FailurePlanner,
    pub bursts: BurstPlanner,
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
            bursts: BurstPlanner::new(Arc::clone(&schedule), &layout, atmosphere),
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
        self.bursts.plan(from, tick, &mut self.cues);
        let machinery = self.machinery.as_deref().map(|m| m as &dyn MachineryCues);
        self.collapses
            .plan(from, tick, events, machinery, &mut self.cues);
        &self.cues
    }
}
