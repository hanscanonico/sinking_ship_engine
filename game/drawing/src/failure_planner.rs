//! What things giving way show (Unity's `FailurePlanner`; the Godot game's FailureFx, SH31): a
//! door, a hatch, a window, a porthole or a wall's panel bursting — white water thrown through
//! it into the side it gives way into, splinters off it; a funnel straining at its stays and
//! falling — soot coughed from its top — and landing: dust and soot billowing up along it,
//! wreckage raining round, and where its top goes over the side, the sea thrown up there. The
//! pour that follows is `InnerPours`', the funnel's fall `StructureView`'s. Presentation only.
//! Once her hull has parted, each as the piece of her it is on stands (`fx_pieces`), an
//! opening's two sides read from that piece's own cells.
//!
//! **Client glue.** None of its own: `SinkingFx::step` runs it.

use crate::fx_cue::{FxCue, What};
use crate::fx_pieces;
use crate::sea_planner::{sign, LANDING_SPLINTERS};
use crate::sinking_fx::whole;
use sim::funnel_fall::FunnelFall;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::ShipOpening;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// How high a burst through an opening throws its white water, in metres, at the least and at
/// a head of `BURST_HEAD` or more across it; how hard its splinters fly, as the ticks of
/// stagger a landing that hard costs.
pub const LEAST_RISE: f64 = 0.6;
pub const MOST_RISE: f64 = 1.8;
pub(crate) const BURST_HEAD: f64 = 2.0;
pub(crate) const BURST_SPLINTERS: f64 = 16.0;
/// How far a funnel landing's dust spreads and its wreckage rains round, and how high it
/// throws the sea up over the side, in metres.
pub const LANDING_DUST: f64 = 2.5;
pub(crate) const LANDING_DEBRIS: f64 = 4.0;
pub(crate) const LANDING_SPRAY: f64 = 3.0;

pub struct FailurePlanner {
    structure: Option<Arc<ShipStructure>>,
    schedule: Arc<SinkSchedule>,
    /// Every opening that can give way, by name: the schedule's failing ones and those shut at
    /// the hit.
    failing: HashMap<String, ShipOpening>,
    /// The funnel `MachineryPlanner` already has cough as it is torn loose, by name; none for none.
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

    /// The cues of the step from one tick to another, whose events that step raised.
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

    /// An opening bursting under a pose: white water thrown out of it into the side whose
    /// water stands lower — the higher the more head across it — and splinters off it.
    fn burst(&self, opening: &ShipOpening, pose: &Arc<ShipPose>, tick: i32, cues: &mut Vec<FxCue>) {
        if opening.joins.len() < 2 {
            return;
        }

        // Its two sides as the piece it is on has them: that piece's own cells, by name.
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

        let into = if levels[0] >= levels[1] { 1 } else { 0 };
        let axis = opening.facing() as usize;
        let sign = match (middles[into], middles[1 - into]) {
            (Some(room), _) => sign(room[axis] - opening.centre[axis]),
            (None, Some(other)) => sign(opening.centre[axis] - other[axis]),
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
        let foot = opening.centre - Vec3::UP * half.y;
        let head = (levels[0] - levels[1]).abs();
        let rise = LEAST_RISE + (MOST_RISE - LEAST_RISE) * (head / BURST_HEAD).clamp(0.0, 1.0);
        let mut spray = FxCue::new(What::Spray { rise }, tick, foot - along * reach);
        spray.end = foot + along * reach;
        spray.toward = (toward + Vec3::UP * 0.3).normalized();
        spray.strength = 1.0;
        spray.inside = middles[into].is_some();
        cues.push(spray);
        let mut splinters = FxCue::new(What::Splinters, tick, opening.centre);
        splinters.strength = BURST_SPLINTERS;
        cues.push(splinters);
    }

    /// A funnel coming down under a pose: dust and soot billowing up along it, wreckage raining
    /// round where it lands, and — where its top goes over her side, no water of hers or deck
    /// under it — the sea thrown up there.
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
