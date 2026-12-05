//! Points of her that never move in her (D6) — a doorway's ends, a room's middle, a floor's
//! corners — asked about the water of pose after pose, as a walk graph asks it of every tick's
//! (D7): the cell of a pose's CellMap each lies in, and the cells under it down to the sea
//! (CellMap.CellsUnder), found once for that CellMap; and all their heights in the world under
//! a pose worked out at once, the pose's transform taking every one together — the same
//! arithmetic as one at a time. The answers are those ShipPose.WorldHeight, Surfaces.Wet and
//! ShipPose.AboveWater give for each point, without looking for a cell or a height again. The
//! Godot game hands the loops over every point to its extension where that is loaded; here they
//! run as written, the only path.
//!
//! Ported from the C# `StillPoints.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ship_pose::ShipPose;
use crate::sinking::cell_map::CellMap;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Points of her that never move in her (D6) — a doorway's ends, a room's middle, a floor's corners — asked about the water of pose after pose, as a walk graph asks it of every tick's (D7): the cell of a pose's CellMap each lies in, and the cells under it down to the sea (CellMap.CellsUnder), found once for that CellMap; and all their heights in the world under a pose worked out at once, the pose's transform taking every one together — the same arithmetic as one at a time. The answers are those ShipPose.WorldHeight, Surfaces.Wet and ShipPose.AboveWater give for each point, without looking for a cell or a height again. The Godot game hands the loops over every point to its extension where that is loaded; here they run as written, the only path.
pub struct StillPoints {
    points: Vec<Vec3>,
    /// The CellMap the cells below were found in, and whether they have been yet.
    map: Option<Arc<CellMap>>,
    located: bool,
    chained: bool,
    /// Per point, its cell (CellMap.None outside her, or for a pose that keeps no cells), and the point straight down on that cell's floor (the point itself outside her).
    cells: Vec<i32>,
    own_floors: Vec<Vec3>,
    /// Per point, from _chainFrom[point] to _chainFrom[point + 1], the cells under it and the points of their floors under it; those points again as one array, for a pose to set in the world at once.
    chain_from: Vec<i32>,
    chain_cells: Vec<i32>,
    chain_points: Vec<Vec3>,
    chain_array: Vec<Vec3>,
    /// The pose read, and the points and their floors as it sets them in the world, each set the first time a height of them is asked under it. Each is worked out into the same array pose after pose: a liner's tens of thousands of points every tick would otherwise be most of the garbage her bots leave.
    pose: Option<Arc<ShipPose>>,
    world: Vec<Vec3>,
    world_set: bool,
    world_floors: Vec<Vec3>,
    floors_set: bool,
    world_own_floors: Vec<Vec3>,
    own_floors_set: bool,
    /// What WetAll found last: the same array, filled again at every call.
    wet: Vec<u8>,
}

impl StillPoints {
    pub fn new(points: &[Vec3]) -> Self {
        todo!()
    }

    pub fn size(&self) -> i32 {
        todo!()
    }

    /// A point, ship-local.
    pub fn point(&self, index: i32) -> Vec3 {
        todo!()
    }

    /// Answers for a pose from now on: a pose is a value, so the same one keeps its answers.
    pub fn read(&mut self, pose: &Arc<ShipPose>) {
        todo!()
    }

    /// How high a point stands in the world under the pose read (ShipPose.WorldHeight).
    pub fn world_height(&mut self, index: i32) -> f64 {
        todo!()
    }

    /// The cell a point lies in by the cell map of the pose read (CellMap.CellAt).
    pub fn cell(&mut self, index: i32) -> i32 {
        todo!()
    }

    /// Every point's cell by the cell map of the pose read, as Cell() has them one by one: for a caller that asks of them all.
    pub fn cells(&mut self) -> Vec<i32> {
        todo!()
    }

    /// Every point as the pose read sets it in the world, whose y WorldHeight reads: for a caller that asks of them all, and reads them before another pose is read — the same array then holds that one's.
    pub fn world_points(&mut self) -> Vec<Vec3> {
        todo!()
    }

    /// Whether a point is under the water of the pose read (Surfaces.Wet).
    pub fn wet(&mut self, index: i32) -> bool {
        todo!()
    }

    /// Per point, 1 where it is under the water of the pose read (Wet): every point at once, for a caller that asks of them all — those over every water there is passed over without asking their cells, the rest judged as ShipPose.WetAt judges them, their floors' heights worked out together. The same array at every call, filled again: a caller that keeps what it says copies it.
    pub fn wet_all(&mut self) -> Vec<u8> {
        todo!()
    }

    /// How far a point stands above the water under it under the pose read (ShipPose.AboveWater).
    pub fn above_water(&mut self, index: i32) -> f64 {
        todo!()
    }

    /// Per group of points — from groups[group] to groups[group + 1] — the least of their AboveWater, infinity for none.
    pub fn lowest_of(&mut self, groups: &[i32]) -> Vec<f64> {
        todo!()
    }

    /// Every point set in the world under the pose read: as WorldPoints, the same array pose after pose.
    pub fn world_all(&mut self) -> Vec<Vec3> {
        todo!()
    }
}
