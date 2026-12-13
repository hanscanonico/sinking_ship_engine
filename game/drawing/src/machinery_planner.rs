//! Steam and soot from her machinery and funnel as she sinks. Presentation only.

use crate::cover;
use crate::furnace_fires::Fire;
use crate::furnaces;
use crate::fx_cue::{FxCue, What};
use crate::fx_pieces;
use crate::sinking_fx::{whole, MachineryCues};
use sim::fallen_funnels::FallenFunnels;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::ship_room::ShipRoom;
use sim::sim_event::{EventKind, SimEvent};
use sim::sink_schedule::SinkSchedule;
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::ship_fitting::{FittingKind, ShipFitting};
use sim::still_points::StillPoints;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Seconds at full: as the sea first reaches a room's floor, and as it drowns the machine.
pub(crate) const STEAM_FIRST: f64 = 4.0;
pub(crate) const STEAM_DROWNED: f64 = 6.0;

/// Metres over the sea of the funnel's top when it belches.
pub(crate) const FUNNEL_DIP: f64 = 6.0;

pub(crate) const VENTS: usize = 2;

/// Seconds of steam as a boiler's fire goes out.
pub const FIRE_OUT: f64 = 2.5;
pub(crate) const FIRE_OUT_STRENGTH: f64 = 0.5;

/// Metres over the floor, where no box of her data stands in the room.
pub(crate) const MACHINE_HEIGHT: f64 = 1.5;

pub struct MachineryPlanner {
    schedule: Arc<SinkSchedule>,

    /// The last funnel's top, ship space.
    funnel: Option<Vec3>,
    funnel_fitting: Option<ShipFitting>,

    /// Four floor corners then the machine's top, a room.
    points: Option<StillPoints>,

    /// A piece's pose numbers its cells its own way, so each piece reads its own points.
    middles: Vec<f64>,
    pieces: BTreeMap<i32, StillPoints>,

    vents: Vec<Vec<Vec3>>,

    /// Under the pose at `tick`; -1 before any.
    wet: Vec<u8>,
    tick: i32,

    fires: Vec<Fire>,
}

impl MachineryPlanner {
    pub fn new(layout: &ShipLayout, schedule: Arc<SinkSchedule>) -> MachineryPlanner {
        let structure = layout.structure.as_ref();
        let cells = structure.map(|structure| CellMap::new(Arc::clone(structure)));
        let mut funnel = None;
        let mut funnel_fitting = None;
        if let Some(structure) = structure {
            for fitting in &structure.fittings {
                if fitting.kind != FittingKind::Funnel {
                    continue;
                }

                for blocker in &layout.blockers {
                    if FallenFunnels::stands_on(fitting, blocker) {
                        funnel = Some(Vec3::new(blocker.centre.x, blocker.top, blocker.centre.y));
                        funnel_fitting = Some(fitting.clone());
                        break;
                    }
                }
            }
        }

        let mut machinery = BTreeSet::new();
        if let Some(structure) = structure {
            for cell in &structure.cells {
                if cell.kind == CellKind::Machinery {
                    machinery.extend(cell.rooms.iter().cloned());
                }
            }
        }

        let mut points = Vec::new();
        let mut vents = Vec::new();
        let mut middles = Vec::new();
        for room in &layout.rooms {
            if !machinery.contains(&room.name) {
                continue;
            }

            let area = room.area;
            let mut found = Vec::new();
            for share in 0..VENTS {
                let at = Vec2::new(
                    area.position.x + (area.size.x * (share as f64 + 1.0) / (VENTS as f64 + 1.0)),
                    area.get_center().y,
                );
                let deck = deck_over(layout, at, room.floor_height);
                let vent = Vec3::new(at.x, deck, at.y);
                if !deck.is_nan()
                    && !cover::covered(cells.as_ref(), vent + Vec3::new(0.0, 0.5, 0.0))
                {
                    found.push(vent);
                }
            }

            vents.push(found);
            middles.push(area.get_center().x);
            points.push(Vec3::new(
                area.position.x,
                room.floor_height,
                area.position.y,
            ));
            points.push(Vec3::new(
                area.position.x + area.size.x,
                room.floor_height,
                area.position.y,
            ));
            points.push(Vec3::new(
                area.position.x + area.size.x,
                room.floor_height,
                area.position.y + area.size.y,
            ));
            points.push(Vec3::new(
                area.position.x,
                room.floor_height,
                area.position.y + area.size.y,
            ));
            points.push(machine(layout, room));
        }

        MachineryPlanner {
            schedule,
            funnel,
            funnel_fitting,
            points: if points.is_empty() {
                None
            } else {
                Some(StillPoints::new(&points))
            },
            middles,
            pieces: BTreeMap::new(),
            vents,
            wet: Vec::new(),
            tick: -1,
            fires: furnaces::fires(layout),
        }
    }

    pub fn fires(&self) -> usize {
        self.fires.len()
    }

    pub fn rooms(&self) -> usize {
        self.vents.len()
    }

    pub fn vents_of(&self, room: usize) -> &[Vec3] {
        &self.vents[room]
    }

    pub fn funnel(&self) -> Option<Vec3> {
        self.funnel
    }

    /// It coughs as it is torn loose, so FailurePlanner leaves it be then.
    pub fn funnel_fitting(&self) -> Option<&ShipFitting> {
        self.funnel_fitting.as_ref()
    }

    fn is_funnel(&self, fitting: &ShipFitting) -> bool {
        self.funnel_fitting
            .as_ref()
            .is_some_and(|funnel| funnel.kind == fitting.kind && funnel.name == fitting.name)
    }

    pub fn plan(&mut self, from_tick: i32, tick: i32, events: &[SimEvent], cues: &mut Vec<FxCue>) {
        let now = self.schedule.pose_at(tick);
        let then = self.schedule.pose_at(from_tick);
        let standing = self.standing(&now, tick);
        for told in events {
            if told.kind == EventKind::PlungeBegan && standing {
                let mut cue = FxCue::new(What::Belch, tick, self.funnel.expect("a funnel"));
                cue.strength = 1.0;
                cues.push(cue);
            }
        }

        // Torn loose, her funnel coughs out the soot in it as it goes.
        for fall in &now.falls {
            if self.is_funnel(&fall.fitting) && fall.falls_at > from_tick && fall.falls_at <= tick {
                let mut cue = FxCue::new(What::Belch, tick, self.funnel.expect("a funnel"));
                cue.strength = 0.8;
                cues.push(cue);
            }
        }

        self.machinery(&then, &now, from_tick, tick, standing, cues);
        self.fires_out(&then, &now, tick, cues);
        if standing {
            self.funnel_going(&then, &now, tick, cues);
        }
    }

    pub fn standing(&self, pose: &ShipPose, tick: i32) -> bool {
        if self.funnel.is_none() {
            return false;
        }

        !pose
            .falls
            .iter()
            .any(|fall| self.is_funnel(&fall.fitting) && tick >= fall.falls_at)
    }

    fn machinery(
        &mut self,
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        from_tick: i32,
        tick: i32,
        standing: bool,
        cues: &mut Vec<FxCue>,
    ) {
        if self.points.is_none() {
            return;
        }

        let before = if self.tick >= 0 && self.tick == from_tick {
            std::mem::take(&mut self.wet)
        } else {
            self.read(then)
        };
        let after = self.read(now);
        for slot in 0..self.vents.len() {
            let first = slot * 5;
            let reached = after[first] + after[first + 1] + after[first + 2] + after[first + 3] > 0;
            let was = before[first] + before[first + 1] + before[first + 2] + before[first + 3] > 0;
            if reached && !was {
                steam(&self.vents[slot], STEAM_FIRST, 0.6, tick, cues);
            }

            if after[first + 4] == 1 && before[first + 4] == 0 {
                steam(&self.vents[slot], STEAM_DROWNED, 1.0, tick, cues);
                if standing {
                    steam(
                        &[self.funnel.expect("a funnel")],
                        STEAM_DROWNED,
                        1.0,
                        tick,
                        cues,
                    );
                }
            }
        }

        self.wet = after;
        self.tick = tick;
    }

    /// Once she has parted, each room's as the piece its middle lies on stands.
    fn read(&mut self, pose: &Arc<ShipPose>) -> Vec<u8> {
        let points = self.points.as_mut().expect("her machinery's points");
        if whole(pose) {
            points.read(pose);
            return points.wet_all();
        }

        let size = points.size();
        let mut wet = vec![0u8; size as usize];
        for &piece in &pose.standing {
            let mine = self.pieces.entry(piece).or_insert_with(|| {
                let all: Vec<Vec3> = (0..size).map(|index| points.point(index)).collect();
                StillPoints::new(&all)
            });
            mine.read(&pose.of_piece(piece));
            let read = mine.wet_all();
            for slot in 0..self.middles.len() {
                if fx_pieces::along(&pose.standing, &self.schedule, self.middles[slot]) == piece {
                    wet[slot * 5..slot * 5 + 5].copy_from_slice(&read[slot * 5..slot * 5 + 5]);
                }
            }
        }

        wet
    }

    fn fires_out(
        &self,
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        tick: i32,
        cues: &mut Vec<FxCue>,
    ) {
        for fire in &self.fires {
            if furnaces::burning(&fx_pieces::at(&self.schedule, now, fire.grate), fire.grate) <= 0.0
                && furnaces::burning(&fx_pieces::at(&self.schedule, then, fire.grate), fire.grate)
                    > 0.0
            {
                let mut cue = FxCue::new(What::Steam { seconds: FIRE_OUT }, tick, fire.mouth);
                cue.inside = true;
                cue.strength = FIRE_OUT_STRENGTH;
                cues.push(cue);
            }
        }
    }

    fn funnel_going(
        &self,
        then: &Arc<ShipPose>,
        now: &Arc<ShipPose>,
        tick: i32,
        cues: &mut Vec<FxCue>,
    ) {
        let top = self.funnel.expect("a funnel");
        let was = fx_pieces::at(&self.schedule, then, top).world_height(top);
        let is = fx_pieces::at(&self.schedule, now, top).world_height(top);
        if is < FUNNEL_DIP && was >= FUNNEL_DIP {
            let mut cue = FxCue::new(What::Belch, tick, top);
            cue.strength = 1.0;
            cues.push(cue);
        }

        if is < 0.0 && was >= 0.0 {
            let mut cue = FxCue::new(
                What::Steam {
                    seconds: STEAM_FIRST,
                },
                tick,
                top,
            );
            cue.on_sea = true;
            cue.strength = 1.0;
            cues.push(cue);
        }
    }
}

impl MachineryCues for MachineryPlanner {
    fn funnel(&self) -> Option<Vec3> {
        MachineryPlanner::funnel(self)
    }

    fn funnel_fitting(&self) -> Option<&ShipFitting> {
        MachineryPlanner::funnel_fitting(self)
    }

    fn standing(&self, pose: &ShipPose, tick: i32) -> bool {
        MachineryPlanner::standing(self, pose, tick)
    }

    fn plan(&mut self, from_tick: i32, tick: i32, events: &[SimEvent], cues: &mut Vec<FxCue>) {
        MachineryPlanner::plan(self, from_tick, tick, events, cues);
    }
}

fn steam(vents: &[Vec3], seconds: f64, strength: f64, tick: i32, cues: &mut Vec<FxCue>) {
    for &vent in vents {
        let mut cue = FxCue::new(What::Steam { seconds }, tick, vent);
        cue.strength = strength;
        cues.push(cue);
    }
}

/// The tallest box of her data on the room's floor, else MACHINE_HEIGHT over it.
fn machine(layout: &ShipLayout, room: &ShipRoom) -> Vec3 {
    let middle = room.area.get_center();
    let mut machine = Vec3::new(middle.x, room.floor_height + MACHINE_HEIGHT, middle.y);
    let mut tallest = f64::NEG_INFINITY;
    for blocker in &layout.blockers {
        if blocker.shape != BlockerShape::Box
            || !room.area.has_point(blocker.centre)
            || blocker.bottom > room.floor_height + 0.3
            || blocker.bottom < room.floor_height - 0.3
        {
            continue;
        }

        // A wall runs the room's length or breadth; a machine stands in it.
        if blocker.area.size.x >= room.area.size.x * 0.9
            || blocker.area.size.y >= room.area.size.y * 0.9
        {
            continue;
        }

        if blocker.top > tallest {
            tallest = blocker.top;
            machine = Vec3::new(blocker.centre.x, blocker.top, blocker.centre.y);
        }
    }

    machine
}

/// NaN for none.
fn deck_over(layout: &ShipLayout, at: Vec2, above: f64) -> f64 {
    let mut deck = f64::NAN;
    for platform in &layout.platforms {
        if platform.height > above
            && platform.area.has_point(at)
            && (deck.is_nan() || platform.height > deck)
        {
            deck = platform.height;
        }
    }

    deck
}
