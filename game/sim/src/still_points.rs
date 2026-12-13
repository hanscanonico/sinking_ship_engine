//! Points still in her: cells found once per CellMap, world heights at once per pose.

use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::vec3::Vec3;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Per point, its cell and the point straight down on that cell's floor.
type Located = (Arc<Vec<i32>>, Arc<Vec<Vec3>>);

/// Per point, where its cells under start in the chain; the cells; their floors' points.
type Chained = (Arc<Vec<i32>>, Arc<Vec<i32>>, Arc<Vec<Vec3>>);

/// The lists themselves, never copied.
#[derive(Clone)]
pub struct Chain(Chained);

/// Found by the first copy to ask, read by every copy: it reads the points and the map alone.
struct Found {
    map: Arc<CellMap>,
    finds: Arc<Finds>,
}

#[derive(Default)]
struct Finds {
    located: OnceLock<Located>,
    chained: OnceLock<Chained>,
}

/// A liner's dry cells, her flooding's and her pieces', with room to spare.
const FOUND_KEPT: usize = 8;

pub struct StillPoints {
    /// One list for these and every copy (Unread).
    points: Arc<Vec<Vec3>>,
    map: Option<Arc<CellMap>>,
    located: bool,
    chained: bool,
    /// The floor point is the point itself outside her.
    cells: Arc<Vec<i32>>,
    own_floors: Arc<Vec<Vec3>>,
    /// Point p's links run chain_from[p]..chain_from[p + 1].
    chain_from: Arc<Vec<i32>>,
    chain_cells: Arc<Vec<i32>>,
    chain_array: Arc<Vec<Vec3>>,
    /// Shared with every copy, or each of a crowd's bots finds the cells again (ADR 0015).
    found: Arc<Mutex<Vec<Found>>>,
    /// Arrays reused pose after pose, or a liner's points would be most of her bots' garbage.
    pose: Option<Arc<ShipPose>>,
    world: Vec<Vec3>,
    world_set: bool,
    world_floors: Vec<Vec3>,
    floors_set: bool,
    /// `world`'s y alone, set by the first WetAll of a pose whose `world` is not set.
    heights: Vec<f64>,
    heights_set: bool,
    /// The reading each was set under: a bot asking of a few corners never sets all (ADR 0015).
    world_at: Vec<u32>,
    floors_at: Vec<u32>,
    reading: u32,
    wet: Vec<u8>,
}

impl StillPoints {
    pub fn new(points: &[Vec3]) -> Self {
        Self::of(Arc::new(points.to_vec()))
    }

    fn of(points: Arc<Vec<Vec3>>) -> Self {
        StillPoints {
            points,
            map: None,
            located: false,
            chained: false,
            cells: Arc::default(),
            own_floors: Arc::default(),
            chain_from: Arc::default(),
            chain_cells: Arc::default(),
            chain_array: Arc::default(),
            found: Arc::default(),
            pose: None,
            world: Vec::new(),
            world_set: false,
            world_floors: Vec::new(),
            floors_set: false,
            heights: Vec::new(),
            heights_set: false,
            world_at: Vec::new(),
            floors_at: Vec::new(),
            reading: 1,
            wet: Vec::new(),
        }
    }

    /// Nothing read yet, but sharing what CellMaps make of them (Found).
    pub fn unread(&self) -> Self {
        StillPoints {
            found: Arc::clone(&self.found),
            ..StillPoints::of(Arc::clone(&self.points))
        }
    }

    fn found_for_map(&self) -> Option<Arc<Finds>> {
        self.map.as_ref().map(|map| self.finds_of(map))
    }

    /// A map like one met (CellMap::same) shares its finds.
    fn finds_of(&self, map: &Arc<CellMap>) -> Arc<Finds> {
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = found.iter().find(|kept| CellMap::same(&kept.map, map)) {
            return Arc::clone(&kept.finds);
        }

        if found.len() >= FOUND_KEPT {
            found.remove(0);
        }

        let finds = Arc::new(Finds::default());
        found.push(Found {
            map: Arc::clone(map),
            finds: Arc::clone(&finds),
        });
        finds
    }

    /// A ShapeWarmer's, ahead of any reader.
    pub fn locate_ahead(&self, map: &Arc<CellMap>) {
        self.finds_of(map)
            .located
            .get_or_init(|| Self::locate_in(&self.points, Some(map)));
    }

    /// Ahead of any reader: a liner's frame has hundreds of thousands of corners.
    pub fn chain_ahead(&self, map: &Arc<CellMap>) {
        self.finds_of(map)
            .chained
            .get_or_init(|| Self::chain_in(&self.points, Some(map)));
    }

    pub fn chained_in(&self, map: &Arc<CellMap>) -> bool {
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found
            .iter()
            .any(|kept| CellMap::same(&kept.map, map) && kept.finds.chained.get().is_some())
    }

    pub fn size(&self) -> i32 {
        self.points.len() as i32
    }

    pub fn point(&self, index: i32) -> Vec3 {
        self.points[index as usize]
    }

    /// A pose is a value, so the same one keeps its answers.
    pub fn read(&mut self, pose: &Arc<ShipPose>) {
        if self
            .pose
            .as_ref()
            .is_some_and(|known| Arc::ptr_eq(known, pose))
        {
            return;
        }

        self.pose = Some(Arc::clone(pose));
        self.reading = self.reading.wrapping_add(1).max(1);
        self.world_set = false;
        self.floors_set = false;
        self.heights_set = false;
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

    pub fn world_height(&mut self, index: i32) -> f64 {
        if self.heights_set {
            return self.heights[index as usize];
        }

        self.world_one(index as usize).y
    }

    pub fn cell(&mut self, index: i32) -> i32 {
        if !self.located {
            self.locate();
        }

        self.cells[index as usize]
    }

    pub fn cells(&mut self) -> &[i32] {
        if !self.located {
            self.locate();
        }

        &self.cells
    }

    /// Read them before another pose is read: the same array then holds that one's.
    pub fn world_points(&mut self) -> &[Vec3] {
        self.world()
    }

    pub fn wet(&mut self, index: i32) -> bool {
        if !self.located {
            self.locate();
        }

        let height = self.world_height(index);
        let at = index as usize;
        self.pose().wet_at(self.points[at], height, self.cells[at])
    }

    /// Points over every water skip their cells; the rest judged as ShipPose.WetAt does.
    pub fn wet_all(&mut self) -> Vec<u8> {
        if !self.located {
            self.locate();
        }

        let pose = Arc::clone(self.pose.as_ref().expect("a pose read"));
        self.set_heights(&pose);
        let highest = pose.highest_water();
        let levels = &pose.levels;

        // A pose that keeps no cells has her inside the sea's water, as CellAt says.
        let keeps = !levels.is_empty();
        if self.wet.len() != self.points.len() {
            self.wet = vec![0; self.points.len()];
        } else {
            self.wet.fill(0);
        }

        for index in 0..self.points.len() {
            let height = self.heights[index];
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

            // Its cell's floor under it is set in the world only for a point under the level.
            let level = levels[cell as usize];
            if height < level
                && level > pose.transform.height_of(self.own_floors[index]) + CellMap::DRY
            {
                self.wet[index] = 1;
            }
        }

        self.unreached(&pose);
        self.wet.clone()
    }

    /// Heights alone: WetAll reads no more of a liner's tens of thousands of points.
    fn set_heights(&mut self, pose: &ShipPose) {
        if self.heights_set {
            return;
        }

        let count = self.points.len();
        if self.heights.len() != count {
            self.heights = vec![0.0; count];
        }

        if self.world_set {
            for (height, world) in self.heights.iter_mut().zip(&self.world) {
                *height = world.y;
            }
        } else {
            let transform = pose.transform;
            for (height, &point) in self.heights.iter_mut().zip(self.points.iter()) {
                *height = transform.height_of(point);
            }
        }

        self.heights_set = true;
    }

    /// Dries every point its cell's water has not yet run to (ShipPose.Reached).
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

    pub fn above_water(&mut self, index: i32) -> f64 {
        if !self.chained {
            self.chain();
        }

        let at = index as usize;
        let (from, to) = (self.chain_from[at], self.chain_from[at + 1]);
        self.floors_one_by_one(from as usize, to as usize);
        let height = self.world_height(index);
        self.pose()
            .above_water_seen(height, &self.chain_cells, &self.world_floors, from, to)
    }

    /// None for a pose that keeps no water of her own: a point then reads the sea.
    pub fn chain_under(&self, pose: &ShipPose) -> Option<Chain> {
        if pose.levels.is_empty() {
            return None;
        }

        let map = pose.cells.as_ref()?;
        let chained = self
            .finds_of(map)
            .chained
            .get_or_init(|| Self::chain_in(&self.points, Some(map)))
            .clone();
        Some(Chain(chained))
    }

    /// `above_water` to the bit under any pose, nothing kept: the pose read is not forgotten.
    pub fn above_water_under(&self, index: i32, pose: &ShipPose, chain: Option<&Chain>) -> f64 {
        let at = index as usize;
        let height = pose.transform.height_of(self.points[at]);
        let Some(Chain((from, cells, floors))) = chain else {
            return height;
        };
        for link in from[at] as usize..from[at + 1] as usize {
            let level = pose.levels[cells[link] as usize];
            if level > pose.transform.height_of(floors[link]) + CellMap::DRY {
                return height - level;
            }
        }

        height
    }

    /// Group g is `groups[g]..groups[g + 1]`; infinity for none.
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

    pub fn world_all(&mut self) -> &[Vec3] {
        self.world()
    }

    fn world(&mut self) -> &[Vec3] {
        if !self.world_set {
            let pose = Arc::clone(self.pose.as_ref().expect("a pose read"));
            Self::set(&pose, &self.points, &mut self.world);
            self.world_set = true;
        }

        &self.world
    }

    /// The whole array's once set; else that point alone, once a reading.
    fn world_one(&mut self, index: usize) -> Vec3 {
        if self.world_set {
            return self.world[index];
        }

        let count = self.points.len();
        if self.world.len() != count {
            self.world = vec![Vec3::ZERO; count];
        }

        if self.world_at.len() != count {
            self.world_at = vec![0; count];
        }

        if self.world_at[index] != self.reading {
            let transform = self.pose().transform;
            self.world[index] = transform * self.points[index];
            self.world_at[index] = self.reading;
        }

        self.world[index]
    }

    fn floors_one_by_one(&mut self, from: usize, to: usize) {
        if self.floors_set {
            return;
        }

        let count = self.chain_array.len();
        if self.world_floors.len() != count {
            self.world_floors = vec![Vec3::ZERO; count];
        }

        if self.floors_at.len() != count {
            self.floors_at = vec![0; count];
        }

        let transform = self.pose().transform;
        for at in from..to {
            if self.floors_at[at] != self.reading {
                self.world_floors[at] = transform * self.chain_array[at];
                self.floors_at[at] = self.reading;
            }
        }
    }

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

    /// Each as one alone is set.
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
        let (cells, own_floors) = match self.found_for_map() {
            Some(finds) => finds
                .located
                .get_or_init(|| Self::locate_in(&self.points, self.map.as_ref()))
                .clone(),
            None => Self::locate_in(&self.points, None),
        };
        self.cells = cells;
        self.own_floors = own_floors;
        self.located = true;
    }

    fn locate_in(points: &[Vec3], map: Option<&Arc<CellMap>>) -> Located {
        let count = points.len();
        let mut cells = vec![0; count];
        let mut own_floors = vec![Vec3::ZERO; count];
        for index in 0..count {
            let at = points[index];
            // Godot's 32-bit point: on a cell's floor as a double it can fall a hair under it.
            let cell = match map {
                None => CellMap::NONE,
                Some(map) => map.cell_at(at.held()),
            };
            cells[index] = cell;
            own_floors[index] = match map {
                Some(map) if cell != CellMap::NONE => Vec3::new(at.x, map.floor_of(cell), at.z),
                _ => at,
            };
        }

        (Arc::new(cells), Arc::new(own_floors))
    }

    fn chain(&mut self) {
        let (from, cells, array) = match self.found_for_map() {
            Some(finds) => finds
                .chained
                .get_or_init(|| Self::chain_in(&self.points, self.map.as_ref()))
                .clone(),
            None => Self::chain_in(&self.points, None),
        };
        self.chain_from = from;
        self.chain_cells = cells;
        self.chain_array = array;
        self.chained = true;
        self.floors_set = false;
        self.reading = self.reading.wrapping_add(1).max(1);
    }

    fn chain_in(points: &[Vec3], map: Option<&Arc<CellMap>>) -> Chained {
        let mut chain_from = Vec::with_capacity(points.len() + 1);
        let mut chain_cells = Vec::new();
        let mut chain_points = Vec::new();

        // Straight into one list: a liner's frame has hundreds of thousands of corners (ADR 0084).
        let mut column = Vec::new();
        for &at in points {
            let first = chain_cells.len();
            chain_from.push(first as i32);
            let Some(map) = map else {
                continue;
            };

            map.cells_under_into(at, &mut column, &mut chain_cells);
            for &cell in &chain_cells[first..] {
                chain_points.push(Vec3::new(at.x, map.floor_of(cell), at.z));
            }
        }

        chain_from.push(chain_cells.len() as i32);
        (
            Arc::new(chain_from),
            Arc::new(chain_cells),
            Arc::new(chain_points),
        )
    }
}
