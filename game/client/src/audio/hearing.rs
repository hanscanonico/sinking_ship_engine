//! The match thread's half: what a step gives to hear.

use crate::match_loop::Seen;
use drawing::cue_planner::{CuePlanner, RunningWater, WindingLift};
use drawing::fx_pieces;
use drawing::sinking_fx::whole;
use drawing::sound_cue::SoundCue;
use sim::match_config::MatchConfig;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sound::readings::{self, Aboard};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// A minimised window drops the oldest rather than play a backlog.
pub(super) const MAX_PENDING: usize = 256;

/// What the match thread read off the newest step, for the frames until the next.
pub(super) struct Latest {
    pub(super) tick: i32,
    pub(super) snapshot: Arc<Snapshot>,
    pub(super) pose: Arc<ShipPose>,
    /// A second before `pose`: her pace.
    pub(super) before: Arc<ShipPose>,
    /// Each bonus on the piece of her it lies along.
    pub(super) hums: Vec<(Aboard, i32)>,
    /// The finder's bonus, its piece, and its distance from the listening seat's feet.
    pub(super) sought: Option<(Aboard, i32, f64)>,
    pub(super) running: Vec<RunningWater>,
    /// The tick she was struck at.
    pub(super) struck: Option<i32>,
    /// The tick she is to be, or was: the score's blow falls with it.
    pub(super) hit: Option<i32>,
    /// The fires nearest the listener that burn: where, on which piece, how well (0 to 1).
    pub(super) fires: Vec<(sim::Vec3, i32, f32)>,
    /// Her rooms straining: where, on which piece, how near each is to bursting (0 to 1).
    pub(super) straining: Vec<(sim::Vec3, i32, f32)>,
    pub(super) winding: Vec<WindingLift>,
}

/// The fires told of each tick.
const FIRES_HEARD: usize = 3;
/// A fire burning under this share has been reached by the water.
const QUENCHED: f64 = 0.5;

#[derive(Default)]
pub(super) struct Published {
    pub(super) cues: Vec<SoundCue>,
    pub(super) latest: Option<Arc<Latest>>,
}

pub(super) struct Shared {
    /// -1 for none (an observer, the free camera).
    pub(super) listener_seat: AtomicI32,
    published: Mutex<Published>,
}

impl Shared {
    pub(super) fn new(listener_seat: i32) -> Shared {
        Shared {
            listener_seat: AtomicI32::new(listener_seat),
            published: Mutex::default(),
        }
    }

    pub(super) fn published(&self) -> MutexGuard<'_, Published> {
        self.published.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The cues waiting, which are then gone, and the newest step.
    pub(super) fn taken(&self) -> (Vec<SoundCue>, Option<Arc<Latest>>) {
        let mut published = self.published();
        let cues = std::mem::take(&mut published.cues);
        (cues, published.latest.clone())
    }
}

/// Her poses of the last second: the schedule keeps fewer, and would make one anew each tick.
#[derive(Default)]
pub(super) struct Past(pub(super) VecDeque<(i32, Arc<ShipPose>)>);

impl Past {
    /// The schedule's pose a second before `tick`, whose own is `now`.
    pub(super) fn second_before(
        &mut self,
        tick: i32,
        now: &Arc<ShipPose>,
        schedule: &SinkSchedule,
    ) -> Arc<ShipPose> {
        let wanted = (tick - Ticks::RATE).max(0);
        self.0.retain(|(kept, _)| (wanted..tick).contains(kept));
        self.0.push_back((tick, Arc::clone(now)));
        match self.0.iter().find(|(kept, _)| *kept == wanted) {
            Some((_, pose)) => Arc::clone(pose),
            None => schedule.pose_at(wanted),
        }
    }
}

/// The match thread's half (CuePlanner works from one thread only).
pub struct Hearing {
    past: Past,
    config: Arc<MatchConfig>,
    local_seat: i32,
    /// Made at the first step: on the window thread, asking for her schedule would bake her.
    pub(super) planner: Option<CuePlanner>,
    /// Her furnaces' grates, and how each burned last tick; found at the first step.
    fires: Option<Vec<(sim::Vec3, f64)>>,
    shared: Arc<Shared>,
}

impl Hearing {
    pub(super) fn new(config: &Arc<MatchConfig>, local_seat: i32, shared: &Arc<Shared>) -> Hearing {
        Hearing {
            past: Past::default(),
            config: Arc::clone(config),
            local_seat,
            planner: None,
            fires: None,
            shared: Arc::clone(shared),
        }
    }

    /// The nearest fires that burn, and a cue for each the water has just reached.
    fn fires(
        &mut self,
        current: &Seen,
        schedule: &SinkSchedule,
        seat: i32,
        cues: &mut Vec<SoundCue>,
    ) -> Vec<(sim::Vec3, i32, f32)> {
        let layout = &self.config.ship;
        let fires = self.fires.get_or_insert_with(|| {
            let grates = drawing::furnaces::fires(layout);
            // Those out by the first step, at a cut or a seek, are not heard going out.
            grates.iter().map(|fire| (fire.grate, 0.0)).collect()
        });
        let pose = &current.pose;
        let ears = usize::try_from(seat)
            .ok()
            .and_then(|seat| current.seats.get(seat))
            .map_or(sim::Vec3::ZERO, |seat| seat.feet);
        let mut burning = Vec::new();
        for (grate, was) in fires.iter_mut() {
            let (on, piece) = if whole(pose) {
                (Arc::clone(pose), 0)
            } else {
                let piece = fx_pieces::along(&pose.standing, schedule, grate.x);
                (pose.of_piece(piece), piece)
            };
            let now = drawing::furnaces::burning(&on, *grate);
            if now < QUENCHED && *was >= QUENCHED {
                let mut quench = SoundCue::new(sound::CueKind::Quench, current.tick, -1);
                (quench.position, quench.positional, quench.piece) = (*grate, true, piece);
                cues.push(quench);
            }
            *was = now;
            if now > 0.0 {
                burning.push((*grate, piece, now as f32));
            }
        }
        burning.sort_by(|a, b| {
            let far = |at: &sim::Vec3| at.distance_squared_to(ears);
            far(&a.0).total_cmp(&far(&b.0))
        });
        burning.truncate(FIRES_HEARD);
        burning
    }

    /// `previous` and `current` are `MatchLoop::then` and `now`.
    pub fn on_tick(&mut self, previous: &Seen, current: &Seen, events: &[SimEvent]) {
        let schedule = self.config.schedule();
        let (config, local_seat) = (&self.config, self.local_seat);
        let planner = self.planner.get_or_insert_with(|| {
            CuePlanner::new(
                config,
                config.ship.platforms.len() as i32,
                Arc::clone(&schedule),
                local_seat,
            )
        });
        let seat = self.shared.listener_seat.load(Ordering::Relaxed);
        planner.listener_seat = seat;
        let mut cues = planner.plan(&previous.snapshot, &current.snapshot, events);
        let running = planner.running(&current.pose);
        let winding = planner.winding(&previous.pose, &current.pose);
        let fires = self.fires(current, &schedule, seat, &mut cues);
        let hit = schedule.hit_tick();

        let layout = &self.config.ship;
        let pose = &current.pose;
        let piece_of = |aboard: &Aboard| piece_along(&schedule, pose, aboard.at);
        let hums = readings::aboard(&current.snapshot, layout)
            .into_iter()
            .map(|aboard| (aboard, piece_of(&aboard)))
            .collect();
        let sought = readings::sought(&current.snapshot, layout, seat)
            .map(|(aboard, distance)| (aboard, piece_of(&aboard), distance));
        let before = self.past.second_before(current.tick, pose, &schedule);
        let latest = Latest {
            tick: current.tick,
            snapshot: Arc::clone(&current.snapshot),
            pose: Arc::clone(pose),
            before,
            hums,
            sought,
            running,
            struck: (hit >= 0 && current.tick >= hit).then_some(hit),
            hit: (hit >= 0).then_some(hit),
            fires,
            straining: straining(&schedule, pose, current.tick),
            winding,
        };

        let mut published = self.shared.published();
        published.cues.extend(cues);
        let over = published.cues.len().saturating_sub(MAX_PENDING);
        published.cues.drain(..over);
        published.latest = Some(Arc::new(latest));
    }
}

/// FxPieces.At.
fn piece_along(schedule: &SinkSchedule, pose: &ShipPose, at: sim::Vec3) -> i32 {
    if whole(pose) {
        0
    } else {
        fx_pieces::along(&pose.standing, schedule, at.x)
    }
}

fn straining(schedule: &SinkSchedule, pose: &ShipPose, tick: i32) -> Vec<(sim::Vec3, i32, f32)> {
    let strained = schedule.bursts().iter().filter(|burst| burst.strains(tick));
    strained
        .map(|burst| {
            let at = burst.opening.centre;
            let piece = piece_along(schedule, pose, at);
            let lasts = (burst.at - burst.warned_at).max(1) as f32;
            (at, piece, (tick - burst.warned_at) as f32 / lasts)
        })
        .collect()
}
