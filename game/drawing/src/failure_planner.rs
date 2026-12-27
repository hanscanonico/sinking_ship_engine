//! What things giving way show: openings bursting, funnels straining, falling and landing.

use crate::fx_cue::{FxCue, What};
use crate::fx_pieces;
use crate::sea_planner::LANDING_SPLINTERS;
use crate::sinking_fx::whole;
use sim::funnel_fall::FunnelFall;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::ShipOpening;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// Metres of white water thrown, at no head and at a head of `BURST_HEAD` or more.
pub const LEAST_RISE: f64 = 0.6;
pub const MOST_RISE: f64 = 1.8;
pub(crate) const BURST_HEAD: f64 = 2.0;
/// As the ticks of stagger a landing that hard costs.
pub(crate) const BURST_SPLINTERS: f64 = 16.0;
/// Metres.
pub const LANDING_DUST: f64 = 2.5;
pub(crate) const LANDING_DEBRIS: f64 = 4.0;
pub(crate) const LANDING_SPRAY: f64 = 3.0;

pub struct FailurePlanner {
    structure: Option<Arc<ShipStructure>>,
    schedule: Arc<SinkSchedule>,
    /// The schedule's failing openings and those shut at the hit.
    failing: HashMap<String, ShipOpening>,
    /// The funnel `MachineryPlanner` already has cough as it is torn loose.
    covered: Option<String>,
}

impl FailurePlanner {
    pub fn new(
        layout: &ShipLayout,
        schedule: Arc<SinkSchedule>,
        covered: Option<String>,
    ) -> FailurePlanner {
        let mut failing = HashMap::new();
        for opening in schedule.failing() {
            failing.insert(opening.name.clone(), opening.clone());
        }

        if let Some(structure) = &layout.structure {
            for opening in &structure.openings {
                if opening.shuts_at_hit {
                    failing.insert(opening.name.clone(), opening.clone());
                }
            }
        }

        FailurePlanner {
            structure: layout.structure.clone(),
            schedule,
            failing,
            covered,
        }
    }

    pub fn plan(&self, from_tick: i32, tick: i32, events: &[SimEvent], cues: &mut Vec<FxCue>) {
        let now = self.schedule.pose_at(tick);
        for told in events {
            if told.kind == EventKind::OpeningGaveWay {
                if let Some(opening) = self.failing.get(&told.cell) {
                    self.burst(opening, &now, tick, cues);
                }
            } else if told.kind == EventKind::FunnelStraining
                || told.kind == EventKind::FunnelFalling
            {
                for fall in &now.falls {
                    let coughed = told.kind == EventKind::FunnelFalling
                        && self.covered.as_deref() == Some(fall.fitting.name.as_str());
                    if fall.fitting.name == told.cell && !coughed {
                        let top = fall.fitting.base + Vec3::UP * fall.fitting.height;
                        let mut belch = FxCue::new(What::Belch, tick, top);
                        belch.strength = if told.kind == EventKind::FunnelStraining {
                            0.5
                        } else {
                            0.8
                        };
                        cues.push(belch);
                    }
                }
            }
        }

        for fall in &now.falls {
            if fall.lands_at > from_tick && fall.lands_at <= tick {
                self.landing(fall, &now, tick, cues);
            }
        }
    }

    /// White water thrown into the side whose water stands lower, higher the more head across.
    fn burst(&self, opening: &ShipOpening, pose: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        if opening.joins.len() < 2 {
            return;
        }

        // Once parted, its sides are named in its own piece's cells.
        let mut pose = Arc::clone(pose);
        let mut structure = self.structure.clone();
        if !whole(&pose) {
            let piece = fx_pieces::along(&pose.standing, &self.schedule, opening.centre.x);
            pose = pose.of_piece(piece);
            if piece != 0 {
                structure = Some(self.schedule.structure_of(piece));
            }
        }

        let mut levels = [0.0; 2];
        let mut middles: [Option<Vec3>; 2] = [None, None];
        for side in 0..2 {
            let cell = structure
                .as_ref()
                .map_or(-1, |s| s.cell_named(&opening.joins[side]));
            levels[side] = if cell == -1 || cell as usize >= pose.levels.len() {
                0.0
            } else {
                pose.levels[cell as usize]
            };
            middles[side] = (cell != -1).then(|| {
                let flood = &structure.as_ref().unwrap().cells[cell as usize];
                (flood.low + flood.high) * 0.5
            });
        }

        let mut splinters = FxCue::new(What::Splinters, tick, opening.centre);
        splinters.strength = BURST_SPLINTERS;
        cues.push(splinters);

        // With no water over its foot, trapped air alone burst it.
        let foot = opening.centre - Vec3::UP * (opening.size.y * 0.5);
        if levels[0].max(levels[1]) <= pose.world_height(foot) {
            return;
        }

        let into = if levels[0] >= levels[1] { 1 } else { 0 };
        let axis = opening.facing() as usize;
        let sign = match (middles[into], middles[1 - into]) {
            (Some(room), _) => SimMath::sign(room[axis] - opening.centre[axis]),
            (None, Some(other)) => SimMath::sign(opening.centre[axis] - other[axis]),
            _ => 1.0,
        };
        let toward = if axis == 1 {
            if into == 0 {
                Vec3::DOWN
            } else {
                Vec3::UP
            }
        } else if axis == 0 {
            Vec3::new(sign, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 0.0, sign)
        };

        let half = opening.size * 0.5;
        let half = Vec3::new(
            if axis == 0 { 0.0 } else { half.x },
            if axis == 1 { 0.0 } else { half.y },
            if axis == 2 { 0.0 } else { half.z },
        );
        let along = if axis != 0 {
            Vec3::new(1.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 0.0, 1.0)
        };
        let reach = half.dot(along);
        let head = (levels[0] - levels[1]).abs();
        let rise = LEAST_RISE + (MOST_RISE - LEAST_RISE) * (head / BURST_HEAD).clamp(0.0, 1.0);
        let mut spray = FxCue::new(What::Spray { rise }, tick, foot - along * reach);
        spray.end = foot + along * reach;
        spray.toward = (toward + Vec3::UP * 0.3).normalized();
        spray.strength = 1.0;
        spray.inside = middles[into].is_some();
        cues.push(spray);
    }

    /// The sea is thrown up only where its top goes over her side.
    fn landing(&self, fall: &FunnelFall, pose: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        let foot = fall.fitting.base;
        let way = Vec3::new(fall.along.x, 0.0, fall.along.y);
        let middle = foot + way * (fall.fitting.height * 0.5);
        let mut cloud = FxCue::new(What::Cloud, tick, middle);
        cloud.radius = LANDING_DUST;
        cues.push(cloud);
        let mut debris = FxCue::new(What::Debris, tick, middle);
        debris.radius = LANDING_DEBRIS;
        cues.push(debris);
        let mut splinters = FxCue::new(What::Splinters, tick, middle);
        splinters.strength = LANDING_SPLINTERS;
        cues.push(splinters);
        let top = foot + way * fall.fitting.height;
        let pose = fx_pieces::at(&self.schedule, pose, top);
        if pose.cell_at(top) == CellMap::NONE && pose.world_height(top) < LANDING_SPRAY {
            let rise = LANDING_SPRAY;
            let mut spray = FxCue::new(What::Spray { rise }, tick, top);
            spray.on_sea = true;
            spray.toward = Vec3::UP;
            cues.push(spray);
            let (seat, rise) = (-1, LANDING_SPRAY * 0.6);
            let mut splash = FxCue::new(What::Splash { seat, rise }, tick, top);
            splash.on_sea = true;
            cues.push(splash);
        }
    }
}
