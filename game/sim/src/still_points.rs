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
//! Ported from the C# `StillPoints.cs` (in P5, as the walk graph's). `cells`, `world_points`
//! and `world_all` lend the arrays the C# hands out; `wet_all` hands a copy, as the C# tells a
//! caller that keeps it to make.

use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::vec3::Vec3;
use std::collections::HashMap;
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
        StillPoints {
            points: points.to_vec(),
            map: None,
            located: false,
            chained: false,
            cells: Vec::new(),
            own_floors: Vec::new(),
            chain_from: Vec::new(),
            chain_cells: Vec::new(),
            chain_points: Vec::new(),
            chain_array: Vec::new(),
            pose: None,
            world: Vec::new(),
            world_set: false,
            world_floors: Vec::new(),
            floors_set: false,
            world_own_floors: Vec::new(),
            own_floors_set: false,
            wet: Vec::new(),
        }
    }

    /// The same points with nothing yet found or read of them: what `new` makes of them.
    pub fn unread(&self) -> Self {
        StillPoints::new(&self.points)
    }

    pub fn size(&self) -> i32 {
        self.points.len() as i32
    }

    /// A point, ship-local.
    pub fn point(&self, index: i32) -> Vec3 {
        self.points[index as usize]
    }

    /// Answers for a pose from now on: a pose is a value, so the same one keeps its answers.
    pub fn read(&mut self, pose: &Arc<ShipPose>) {
        if self
            .pose
            .as_ref()
            .is_some_and(|known| Arc::ptr_eq(known, pose))
        {
            return;
        }

        self.pose = Some(Arc::clone(pose));
        self.world_set = false;
        self.floors_set = false;
        self.own_floors_set = false;
        let same_map = match (&pose.cells, &self.map) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same_map {
            self.map = pose.cells.clone();
            self.located = false;
            self.chained = false;
        }
    }

    fn pose(&self) -> &ShipPose {
        self.pose.as_deref().expect("a pose read")
    }

    /// How high a point stands in the world under the pose read (ShipPose.WorldHeight).
    pub fn world_height(&mut self, index: i32) -> f64 {
        self.world()[index as usize].y
    }

    /// The cell a point lies in by the cell map of the pose read (CellMap.CellAt).
    pub fn cell(&mut self, index: i32) -> i32 {
        if !self.located {
            self.locate();
        }

        self.cells[index as usize]
    }

    /// Every point's cell by the cell map of the pose read, as Cell() has them one by one: for a caller that asks of them all.
    pub fn cells(&mut self) -> &[i32] {
        if !self.located {
            self.locate();
        }

        &self.cells
    }

    /// Every point as the pose read sets it in the world, whose y WorldHeight reads: for a caller that asks of them all, and reads them before another pose is read — the same array then holds that one's.
    pub fn world_points(&mut self) -> &[Vec3] {
        self.world()
    }

    /// Whether a point is under the water of the pose read (Surfaces.Wet).
    pub fn wet(&mut self, index: i32) -> bool {
        if !self.located {
            self.locate();
        }

        let height = self.world_height(index);
        let at = index as usize;
        self.pose().wet_at(self.points[at], height, self.cells[at])
    }

    /// Per point, 1 where it is under the water of the pose read (Wet): every point at once, for a caller that asks of them all — those over every water there is passed over without asking their cells, the rest judged as ShipPose.WetAt judges them, their floors' heights worked out together. Filled again at every call, and handed out as a copy.
    pub fn wet_all(&mut self) -> Vec<u8> {
        if !self.located {
            self.locate();
        }

        self.world();
        let pose = Arc::clone(self.pose.as_ref().expect("a pose read"));
        let highest = pose.highest_water();
        let levels = &pose.levels;

        // A pose that keeps no cells has her inside the sea's water, as CellAt says.
        let keeps = !levels.is_empty();
        if keeps && !self.own_floors_set {
            Self::set(&pose, &self.own_floors, &mut self.world_own_floors);
            self.own_floors_set = true;
        }

        if self.wet.len() != self.points.len() {
            self.wet = vec![0; self.points.len()];
        } else {
            self.wet.fill(0);
        }

        for index in 0..self.points.len() {
            let height = self.world[index].y;
            if height >= highest {
                continue;
            }

            let cell = if keeps {
                self.cells[index]
            } else {
                CellMap::NONE
            };
            if cell == CellMap::NONE {
                self.wet[index] = if height < 0.0 { 1 } else { 0 };
                continue;
            }

            let level = levels[cell as usize];
            if height < level && level > self.world_own_floors[index].y + CellMap::DRY {
                self.wet[index] = 1;
            }
        }

        self.unreached(&pose);
        self.wet.clone()
    }

    /// _wet (WetAll) with every point its cell's water has not yet run to dry (ShipPose.Reached): as found, while no cell is spreading.
    fn unreached(&mut self, pose: &ShipPose) {
        if pose.spreading.is_empty() {
            return;
        }

        for index in 0..self.wet.len() {
            if self.wet[index] == 1
                && self.cells[index] != CellMap::NONE
                && !pose.reached(self.cells[index], self.points[index])
            {
                self.wet[index] = 0;
            }
        }
    }

    /// How far a point stands above the water under it under the pose read (ShipPose.AboveWater).
    pub fn above_water(&mut self, index: i32) -> f64 {
        self.world_floors();
        let height = self.world_height(index);
        let at = index as usize;
        self.pose().above_water_seen(
            height,
            &self.chain_cells,
            &self.world_floors,
            self.chain_from[at],
            self.chain_from[at + 1],
        )
    }

    /// Per group of points — from groups[group] to groups[group + 1] — the least of their AboveWater, infinity for none.
    pub fn lowest_of(&mut self, groups: &[i32]) -> Vec<f64> {
        self.world_floors();
        self.world();
        let mut lowest = vec![f64::INFINITY; SimMath::max_i32(groups.len() as i32 - 1, 0) as usize];
        for (group, least) in lowest.iter_mut().enumerate() {
            for index in groups[group]..groups[group + 1] {
                *least = SimMath::min(*least, self.above_water(index));
            }
        }

        lowest
    }

    /// Every point set in the world under the pose read: as WorldPoints, the same array pose after pose.
    pub fn world_all(&mut self) -> &[Vec3] {
        self.world()
    }

    /// Every point set in the world under the pose read, set the first time it is asked.
    fn world(&mut self) -> &[Vec3] {
        if !self.world_set {
            let pose = Arc::clone(self.pose.as_ref().expect("a pose read"));
            Self::set(&pose, &self.points, &mut self.world);
            self.world_set = true;
        }

        &self.world
    }

    /// The points of the floors under every point (Chain) set in the world under the pose read, set the first time they are asked.
    fn world_floors(&mut self) {
        if !self.chained {
            self.chain();
        }

        if !self.floors_set {
            let pose = Arc::clone(self.pose.as_ref().expect("a pose read"));
            Self::set(&pose, &self.chain_array, &mut self.world_floors);
            self.floors_set = true;
        }
    }

    /// Some points as the pose read sets them in the world, each as one alone is set: into the array given, made their size.
    fn set(pose: &ShipPose, points: &[Vec3], into: &mut Vec<Vec3>) {
        if into.len() != points.len() {
            *into = vec![Vec3::ZERO; points.len()];
        }

        let transform = pose.transform;
        for (world, &point) in into.iter_mut().zip(points) {
            *world = transform * point;
        }
    }

    fn locate(&mut self) {
        let count = self.points.len();
        self.cells = vec![0; count];
        self.own_floors = vec![Vec3::ZERO; count];
        for index in 0..count {
            let at = self.points[index];
            // The cell the Godot game's 32-bit point lies in: a room's middle on its floor, at
            // the very height her cell's floor is drawn at, stands a hair inside that cell
            // there and in the one under it as a double (test_walk_graph's crawl space).
            let cell = match &self.map {
                None => CellMap::NONE,
                Some(map) => map.cell_at(at.held()),
            };
            self.cells[index] = cell;
            self.own_floors[index] = match &self.map {
                Some(map) if cell != CellMap::NONE => Vec3::new(at.x, map.floor_of(cell), at.z),
                _ => at,
            };
        }

        self.located = true;
        self.own_floors_set = false;
    }

    fn chain(&mut self) {
        self.chain_from.clear();
        self.chain_cells.clear();
        self.chain_points.clear();

        // A point met again — a corner rooms share — has the cells found for it first. Only
        // looked up: a point's cells are its own whatever order the points come in.
        let mut found: HashMap<[u64; 3], Vec<i32>> = HashMap::new();
        for &at in &self.points {
            self.chain_from.push(self.chain_cells.len() as i32);
            let Some(map) = &self.map else {
                continue;
            };

            let key = [
                (at.x + 0.0).to_bits(),
                (at.y + 0.0).to_bits(),
                (at.z + 0.0).to_bits(),
            ];
            let under = found.entry(key).or_insert_with(|| map.cells_under(at));
            for &cell in under.iter() {
                self.chain_cells.push(cell);
                self.chain_points
                    .push(Vec3::new(at.x, map.floor_of(cell), at.z));
            }
        }

        self.chain_from.push(self.chain_cells.len() as i32);
        self.chain_array = self.chain_points.clone();
        self.chained = true;
        self.floors_set = false;
    }
}
