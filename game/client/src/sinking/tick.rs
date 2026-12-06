//! The match thread's half of her sinking (ADR 0007, as `audio::Hearing`): her plan read off her
//! schedule at the first step, and each step's cues (`SinkingFx`, her machinery's among them)
//! each put on the piece of her it plays on (`fx_pieces::of`), with how her furnaces burn —
//! everything that asks her `SinkSchedule`, which answers one thread at a time. Published under
//! a mutex held only to append and swap.

use super::plan::{Bergs, SinkingPlan};
use super::{Played, Shared, Step};
use crate::match_loop::Seen;
use drawing::fx_pieces;
use drawing::machinery_planner::MachineryPlanner;
use drawing::sinking_fx::{MachineryCues, SinkingFx};
use sim::match_config::MatchConfig;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::sync::Arc;

/// The atmosphere's pressure as metres of sea (Unity's 10), for the gash's planner.
pub const ATMOSPHERE: f64 = 10.0;

/// Steps kept for the window at most: one that stops taking them (minimised) drops the oldest.
pub const MAX_STEPS: usize = 90;

/// The match thread's half: plans each step's cues.
pub struct SinkingTick {
    pub(super) config: Arc<MatchConfig>,
    pub(super) shared: Arc<Shared>,
    pub(super) bergs: Option<Arc<Bergs>>,
    pub(super) fx: Option<SinkingFx>,
    pub(super) plan: Option<Arc<SinkingPlan>>,
}

impl SinkingTick {
    /// After each step of the match, on its thread: the snapshots either side of the step
    /// (`MatchLoop::then` and `now`) and the events it raised.
    pub fn on_tick(&mut self, previous: &Seen, current: &Seen, events: &[SimEvent]) {
        let schedule = self.config.schedule();
        let config = &self.config;
        let plan = match &self.plan {
            Some(plan) => Arc::clone(plan),
            None => {
                let made = Arc::new(SinkingPlan::of(config, &schedule, self.bergs.as_deref()));
                self.shared.published().plan = Some(Arc::clone(&made));
                self.plan = Some(Arc::clone(&made));
                made
            }
        };
        let fx = self.fx.get_or_insert_with(|| {
            let machinery: Box<dyn MachineryCues + Send + Sync> =
                Box::new(MachineryPlanner::new(&config.ship, Arc::clone(&schedule)));
            SinkingFx::new(
                Arc::clone(&schedule),
                Arc::clone(&config.ship),
                ATMOSPHERE,
                Some(machinery),
            )
        });
        let cues = fx.step(&previous.snapshot, &current.snapshot, events);
        let pose = &current.pose;
        let seats = seats_of(&current.snapshot);
        let played = cues
            .iter()
            .map(|cue| Played {
                piece: piece_of(cue, pose, &schedule, seats.as_deref().map(|s| s.as_slice())),
                cue: cue.clone(),
            })
            .collect();
        let burning = plan
            .fires
            .iter()
            .map(|fire| {
                let on = if pose.pieces.is_empty() {
                    Arc::clone(pose)
                } else {
                    fx_pieces::at(&schedule, pose, fire.grate)
                };
                drawing::furnaces::burning(&on, fire.grate)
            })
            .collect();
        let step = Step {
            tick: current.tick,
            cues: played,
            collapsed: pose.collapsed.clone(),
            burning: Arc::new(burning),
        };
        let mut published = self.shared.published();
        published.steps.push_back(step);
        while published.steps.len() > MAX_STEPS {
            published.steps.pop_front();
        }
    }

    #[allow(dead_code)]
    /// The plan read off her schedule, once the first step has been told.
    pub fn plan(&self) -> Option<&Arc<SinkingPlan>> {
        self.plan.as_ref()
    }
}

/// The piece a cue plays on under a pose (`fx_pieces::of`): her whole ship's for a hull that
/// never parts.
fn piece_of(
    cue: &drawing::fx_cue::FxCue,
    pose: &ShipPose,
    schedule: &SinkSchedule,
    seats: Option<&[Arc<Snapshot>]>,
) -> i32 {
    if pose.pieces.is_empty() || pose.standing.is_empty() {
        return 0;
    }
    fx_pieces::of(cue, pose, schedule, seats)
}

/// A snapshot's seats' entries.
fn seats_of(snapshot: &Snapshot) -> Option<Arc<Vec<Arc<Snapshot>>>> {
    match snapshot.get("seats") {
        Some(SnapValue::Records(records)) => Some(Arc::clone(records)),
        _ => None,
    }
}
