//! The air of her pockets in the water inside her (Unity's `PocketPlan`; SH29, the Godot
//! game's InnerWaterPockets): bubbles popping on the water over each pocket that leaks its air
//! (`SinkAir`) through its top, a burst on the water at the opening each goes out by as it goes
//! free with air to blow out (`AirVents::way_out`), and the light the sea gives up through the
//! water into the pocket an eye is in. Frame by frame it walks only the cells holding air in
//! the pose drawn or in the last. Presentation only (D5), in her ship space.
//!
//! **Client glue.** Each frame `InnerWater` calls `find` with the levels it draws; the client
//! plays each `Bubbles` as bubbles kept in its room, each `Burst` as a burst on its cell's
//! water, and hangs a dim sea-green light at `lit`'s point while the eye is in a pocket.

use crate::pour_plan::{self, Burst, ANYWHERE, FROTH_LIFT};
use sim::aabb::Aabb;
use sim::air_vents::AirVents;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::ShipOpening;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A pocket leaking its air: bubbles popping on the water over its cell's top, this wide; so
/// many pockets at once at most; how hard they boil.
pub(crate) const LEAK: f64 = 1.2;
pub const LEAKS: usize = 6;
pub(crate) const LEAK_STRENGTH: f64 = 0.45;
/// A pocket gone with at least `VENTS` metres of air over its water went free — blown out, a
/// burst `VENT_BURST` wide — rather than leaking or being squeezed away.
pub(crate) const VENTS: f64 = 0.1;
pub const VENT_BURST: f64 = 2.4;
/// The light cast up into a pocket round an eye there: its reach as a share of the cell's
/// longer side, at least and at most.
pub(crate) const SPAN: f64 = 0.8;
pub const REACH_LEAST: f64 = 3.0;
pub const REACH_MOST: f64 = 8.0;

/// Bubbles over a leaking pocket: the pocket's cell, the point of hers they break the water at,
/// the room they are kept in, and whether they lie on the open sea.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bubbles {
    pub cell: i32,
    pub at: Vec3,
    pub room: Aabb,
    pub outdoor: bool,
}

pub struct PocketPlan {
    structure: Arc<ShipStructure>,
    vents: AirVents,
    ways: Vec<ShipOpening>,
    /// Per cell, how much air stood over its water when last drawn, -1 for none.
    airs: Vec<f64>,
    held_of: Option<Arc<ShipPose>>,
    held: Vec<i32>,
    walk: Vec<i32>,
    last_held: Vec<i32>,
}

impl PocketPlan {
    /// The pockets of a structure, which go out by the ways `AirVents` has through the passages
    /// and, once given way, those shut until they fail.
    pub fn new(
        structure: Arc<ShipStructure>,
        passages: Vec<ShipOpening>,
        failing: Vec<ShipOpening>,
    ) -> PocketPlan {
        let vents = AirVents::new(Arc::clone(&structure), passages, failing);
        let ways = vents.openings().to_vec();
        PocketPlan {
            airs: vec![-1.0; structure.cells.len()],
            structure,
            vents,
            ways,
            held_of: None,
            held: Vec::new(),
            walk: Vec::new(),
            last_held: Vec::new(),
        }
    }

    /// The cells holding a pocket's air in the pose last found for, ascending.
    pub fn held(&self) -> &[i32] {
        &self.held
    }

    /// The pockets of a pose drawn — its cells' water at the world heights `levels` has, on the
    /// ship as drawn, the world's up in her axes and her origin's world height —: bubbles over
    /// each that leaks into water standing over the middle of its top, at most `LEAKS`, into
    /// leaks; and a burst at the way out of each gone free since last drawn, into vents.
    pub fn find(
        &mut self,
        pose: &Arc<ShipPose>,
        levels: &[f64],
        up: Vec3,
        rise: f64,
        leaks: &mut Vec<Bubbles>,
        vents: &mut Vec<Burst>,
    ) {
        if !self
            .held_of
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, pose))
        {
            self.held_of = Some(Arc::clone(pose));
            self.held.clear();
            for cell in 0..pose.pockets.len().min(self.airs.len()) {
                if pose.pockets[cell] > 0.0 {
                    self.held.push(cell as i32);
                }
            }
        }

        walk(&self.held, &self.last_held, &mut self.walk);
        for at in 0..self.walk.len() {
            let cell = self.walk[at] as usize;
            let flood = &self.structure.cells[cell];
            let aabb = Aabb::new(flood.low, flood.high - flood.low);
            let held = cell < pose.pockets.len() && pose.pockets[cell] > 0.0;
            if !held {
                if self.airs[cell] >= VENTS {
                    self.vent(cell, levels, pose, vents);
                }

                self.airs[cell] = -1.0;
                continue;
            }

            let level = levels.get(cell).copied().unwrap_or(f64::NEG_INFINITY);
            self.airs[cell] = pour_plan::reach(aabb, up, rise).y - level;
            let end = aabb.end();
            let top = Vec3::new(
                aabb.position.x + aabb.size.x * 0.5,
                end.y,
                aabb.position.z + aabb.size.z * 0.5,
            );
            let over = top + Vec3::UP * CellMap::DRY;
            let above = pose.water_level(over);
            if leaks.len() >= LEAKS || flood.leak_area <= 0.0 || above <= up.dot(top) + rise {
                continue;
            }

            let outside = pose.cell_at(over);
            let room = if outside == CellMap::NONE {
                ANYWHERE
            } else {
                let cell = &self.structure.cells[outside as usize];
                Aabb::new(cell.low, cell.high - cell.low)
            };
            let on = top + up * (above + FROTH_LIFT - (up.dot(top) + rise));
            leaks.push(Bubbles {
                cell: cell as i32,
                at: on,
                room,
                outdoor: outside == CellMap::NONE,
            });
        }

        self.last_held.clone_from(&self.held);
    }

    /// The light cast up into the pocket a point of hers is in, under a pose: where it hangs, on
    /// the water amid the cell's floor, and how far it reaches; none where the point is in no
    /// pocket's cell.
    pub fn lit(
        &self,
        pose: &ShipPose,
        levels: &[f64],
        up: Vec3,
        rise: f64,
        eye: Vec3,
    ) -> Option<(Vec3, f64)> {
        let cell = pose.cell_at(eye);
        if cell == CellMap::NONE
            || cell as usize >= pose.pockets.len()
            || pose.pockets[cell as usize] <= 0.0
            || cell as usize >= levels.len()
        {
            return None;
        }

        let flood = &self.structure.cells[cell as usize];
        let middle = Vec3::new(
            (flood.low.x + flood.high.x) * 0.5,
            flood.low.y,
            (flood.low.z + flood.high.z) * 0.5,
        );
        let at = middle + up * (levels[cell as usize] + FROTH_LIFT - (up.dot(middle) + rise));
        let longer = (flood.high.x - flood.low.x).max(flood.high.z - flood.low.z) * SPAN;
        Some((at, longer.clamp(REACH_LEAST, REACH_MOST)))
    }

    /// Bursts a cell's pocket's air out as it goes free: on the water at the top of the opening
    /// it goes out by, over whichever side's water stands higher there, clear of the wall or the
    /// shell the opening is in.
    fn vent(&self, cell: usize, levels: &[f64], pose: &Arc<ShipPose>, vents: &mut Vec<Burst>) {
        let best = self.vents.way_out(cell as i32, pose);
        if best == -1 || cell >= levels.len() {
            return;
        }

        let opening = &self.ways[best as usize];
        let beyond = self.vents.beyond(best, cell as i32);
        let beyond_level = if beyond == -1 || beyond as usize >= levels.len() {
            0.0
        } else {
            levels[beyond as usize]
        };
        let under = if levels[cell] >= beyond_level {
            cell as i32
        } else {
            beyond
        };
        let level = levels[cell].max(beyond_level);
        let mut at = opening.centre;
        let axis = opening.facing() as usize;
        if axis == 0 || axis == 2 {
            let flood = &self.structure.cells[cell];
            let middle = (flood.low[axis] + flood.high[axis]) * 0.5;
            let way = crate::sea_planner::sign(middle - at[axis])
                * if under == cell as i32 { 1.0 } else { -1.0 };
            at = if axis == 0 {
                Vec3::new(at.x + way * VENT_BURST * 0.4, at.y, at.z)
            } else {
                Vec3::new(at.x, at.y, at.z + way * VENT_BURST * 0.4)
            };
        }

        let into = if under == -1 { pour_plan::SEA } else { under };
        vents.push(Burst::new(into, at, level, VENT_BURST));
    }
}

/// The cells a frame walks, ascending, into walk: those held in the pose it draws and those
/// held in the last, each ascending (the Godot game's pocket_walk).
pub fn walk(held: &[i32], last_held: &[i32], walk: &mut Vec<i32>) {
    walk.clear();
    let (mut at, mut last) = (0, 0);
    while at < held.len() || last < last_held.len() {
        let now = held.get(at).copied().unwrap_or(i32::MAX);
        let was = last_held.get(last).copied().unwrap_or(i32::MAX);
        walk.push(now.min(was));
        at += (now <= was) as usize;
        last += (was <= now) as usize;
    }
}
