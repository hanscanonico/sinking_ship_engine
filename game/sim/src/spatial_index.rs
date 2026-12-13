//! Near() answers in ascending item number, each once, so it decides as a scan of every item did.

use crate::floor_clearances::cs_compare;
use crate::rect2::Rect2;
use crate::ship_blocker::BlockerShape;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use indexmap::IndexMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A uniform grid in ship space (x, z), each cell cut again into height bands.
#[derive(Debug)]
pub struct SpatialIndex {
    origin: Vec2,
    side: f64,
    size: Vec2i,
    low: f64,
    band: f64,
    bands: i32,
    scan_over: f64,
    /// Shared by every grid `sharing` them, copied by the first written to.
    lists: Arc<Lists>,
    all: Arc<Vec<i32>>,
    /// Behind a lock so a query is `&self` (docs/sim-architecture.md, Caches).
    kept: Mutex<Kept>,
    last: i32,
}

#[derive(Clone, Debug, Default)]
struct Lists {
    /// Per plane cell; `cells` per band of each, empty with one band (`columns` read for it).
    columns: Vec<Arc<Vec<i32>>>,
    cells: Vec<Arc<Vec<i32>>>,
    /// So that Clear() empties only those.
    filled_columns: Vec<i32>,
    filled: Vec<i32>,
}

#[derive(Debug, Default)]
struct Kept {
    /// By corner cells and bands, until anything goes in or is cleared.
    blocks: IndexMap<(i32, i32, i32, i32), Arc<Vec<i32>>>,
}

/// Bands both 0 when it reads the plane's columns.
enum Reach<'a> {
    All,
    Cells {
        cells: &'a [Arc<Vec<i32>>],
        low: Vec2i,
        high: Vec2i,
        first: i32,
        last: i32,
        block: (i32, i32, i32, i32),
        /// The plane's columns: every band reached, or only one there.
        whole: bool,
    },
}

/// Its blocks kept as this one's are now.
impl Clone for SpatialIndex {
    fn clone(&self) -> Self {
        let mut made = self.sharing();
        made.kept = Mutex::new(Kept {
            blocks: self.kept().blocks.clone(),
        });
        made
    }
}

impl SpatialIndex {
    /// Sight lines, seldom asked twice, would pile up: past this many all are forgotten.
    pub const KEPT_BLOCKS: i32 = 1024;

    /// A caller's own sums of heights may round a hair past a query's ends.
    pub const ROUNDING: f64 = 0.000001;

    pub const STRETCH_CELLS: f64 = 2.0;

    /// Well past what rounding moves a point of the line by.
    pub const STRETCH_SLACK: f64 = 0.001;

    /// A query reaching more than `scan_over` cells gets every item.
    pub fn new(bounds: Rect2, side: f64, heights: Vec2, band: f64, scan_over: f64) -> Self {
        let size = Vec2i::new(
            SimMath::floor_to_int(bounds.size.x / side) + 1,
            SimMath::floor_to_int(bounds.size.y / side) + 1,
        );
        let bands = SimMath::floor_to_int((heights.y - heights.x) / band) + 1;
        let count = (size.x * size.y) as usize;
        let columns = (0..count).map(|_| Arc::new(Vec::new())).collect();
        let cells = if bands == 1 {
            Vec::new()
        } else {
            (0..count * bands as usize)
                .map(|_| Arc::new(Vec::new()))
                .collect()
        };
        SpatialIndex {
            origin: bounds.position,
            side,
            size,
            low: heights.x,
            band,
            bands,
            scan_over,
            lists: Arc::new(Lists {
                columns,
                cells,
                filled_columns: Vec::new(),
                filled: Vec::new(),
            }),
            all: Arc::new(Vec::new()),
            kept: Mutex::new(Kept::default()),
            last: -1,
        }
    }

    /// The same lists (a liner's run to 100,000s), its own Near() blocks, for a thread of its own.
    pub fn sharing(&self) -> SpatialIndex {
        SpatialIndex {
            origin: self.origin,
            side: self.side,
            size: self.size,
            low: self.low,
            band: self.band,
            bands: self.bands,
            scan_over: self.scan_over,
            lists: Arc::clone(&self.lists),
            all: Arc::clone(&self.all),
            kept: Mutex::new(Kept::default()),
            last: self.last,
        }
    }

    /// A cylinder by its square.
    pub fn bounds_of(layout: &ShipLayout) -> Rect2 {
        // Merged one by one, the first with itself, as a list of them all was, without the list.
        let mut bounds: Option<Rect2> = None;
        let mut reach = |area: Rect2| bounds = Some(bounds.unwrap_or(area).merge(area));
        for platform in &layout.platforms {
            reach(platform.area);
        }

        for ramp in &layout.ramps {
            reach(ramp.area);
        }

        for blocker in &layout.blockers {
            if blocker.shape == BlockerShape::Box {
                reach(blocker.area);
            } else {
                let corner = blocker.centre - Vec2::new(blocker.radius, blocker.radius);
                reach(Rect2::new(
                    corner,
                    Vec2::new(blocker.radius, blocker.radius) * 2.0,
                ));
            }
        }

        bounds.unwrap_or(Rect2::from_xywh(0.0, 0.0, 0.0, 0.0))
    }

    /// Lowest in x, highest in y.
    pub fn heights_of(layout: &ShipLayout) -> Vec2 {
        let mut heights = Vec::new();
        for platform in &layout.platforms {
            heights.push(platform.height);
        }

        for ramp in &layout.ramps {
            heights.push(ramp.start_height);
            heights.push(ramp.end_height);
        }

        for blocker in &layout.blockers {
            heights.push(blocker.bottom);
            heights.push(blocker.top);
        }

        if heights.is_empty() {
            return Vec2::ZERO;
        }

        heights.sort_by(cs_compare);
        Vec2::new(heights[0], heights[heights.len() - 1])
    }

    /// Numbered above every item already in; C#'s bottom and top default to ∓infinity.
    pub fn insert(&mut self, item: i32, area: Rect2, bottom: f64, top: f64) {
        assert!(item > self.last, "items go in in ascending number");
        self.last = item;
        Arc::make_mut(&mut self.all).push(item);
        self.kept().blocks.clear();
        let low = self.cell_of(area.position);
        let high = self.cell_of(area.end());
        let size = self.size;
        let banded = self.bands != 1;
        let (first_band, last_band) = (self.band_of(bottom), self.band_of(top));
        let lists = Arc::make_mut(&mut self.lists);
        for row in low.y..=high.y {
            for column in low.x..=high.x {
                let cell = (row * size.x) + column;
                let list = Arc::make_mut(&mut lists.columns[cell as usize]);
                if list.is_empty() {
                    lists.filled_columns.push(cell);
                }

                list.push(item);
            }
        }

        if !banded {
            return;
        }

        for band in first_band..=last_band {
            for row in low.y..=high.y {
                for column in low.x..=high.x {
                    let cell = (((band * size.y) + row) * size.x) + column;
                    let list = Arc::make_mut(&mut lists.cells[cell as usize]);
                    if list.is_empty() {
                        lists.filled.push(cell);
                    }

                    list.push(item);
                }
            }
        }
    }

    pub fn clear(&mut self) {
        let lists = Arc::make_mut(&mut self.lists);
        for &cell in &lists.filled_columns {
            Arc::make_mut(&mut lists.columns[cell as usize]).clear();
        }

        for &cell in &lists.filled {
            Arc::make_mut(&mut lists.cells[cell as usize]).clear();
        }

        lists.filled_columns.clear();
        lists.filled.clear();
        Arc::make_mut(&mut self.all).clear();
        self.kept().blocks.clear();
        self.last = -1;
    }

    pub fn near(&self, box_: Rect2, bottom: f64, top: f64) -> Vec<i32> {
        self.near_shared(box_, bottom, top).to_vec()
    }

    /// A cell's own list, a block kept or every item: never add to it.
    pub fn near_shared(&self, box_: Rect2, bottom: f64, top: f64) -> Arc<Vec<i32>> {
        let Reach::Cells {
            cells,
            low,
            high,
            first,
            last,
            block,
            ..
        } = self.reach(box_, bottom, top)
        else {
            return Arc::clone(&self.all);
        };
        if low == high && first == last {
            let cell = (((first * self.size.y) + low.y) * self.size.x) + low.x;
            return Arc::clone(&cells[cell as usize]);
        }

        // Busy, gather it rather than wait: a block is the same whoever gathers it.
        if let Some(kept) = self.kept_if_free() {
            if let Some(found) = kept.blocks.get(&block) {
                return Arc::clone(found);
            }
        }

        let mut gathered = Vec::new();
        for band in first..=last {
            for row in low.y..=high.y {
                for column in low.x..=high.x {
                    let cell = (((band * self.size.y) + row) * self.size.x) + column;
                    gathered.extend_from_slice(&cells[cell as usize]);
                }
            }
        }

        gathered.sort_unstable();
        gathered.dedup();
        let found = Arc::new(gathered);
        if let Some(mut kept) = self.kept_if_free() {
            if kept.blocks.len() >= Self::KEPT_BLOCKS as usize {
                kept.blocks.clear();
            }
            kept.blocks.insert(block, Arc::clone(&found));
        }
        found
    }

    fn reach(&self, box_: Rect2, bottom: f64, top: f64) -> Reach<'_> {
        let low = self.cell_of(box_.position);
        let high = self.cell_of(box_.end());
        let mut first = self.band_of(bottom - Self::ROUNDING);
        let mut last = self.band_of(top + Self::ROUNDING);
        let reached = (high.x - low.x + 1) * (high.y - low.y + 1) * (last - first + 1);
        if reached as f64 > self.scan_over {
            return Reach::All;
        }

        let block = (
            (low.y * self.size.x) + low.x,
            (high.y * self.size.x) + high.x,
            first,
            last,
        );
        let mut whole_columns = self.bands == 1;
        if last - first + 1 == self.bands {
            // Every band over a cell holds nothing its column does not.
            whole_columns = true;
            first = 0;
            last = 0;
        }

        let cells = if whole_columns {
            &self.lists.columns
        } else {
            &self.lists.cells
        };
        Reach::Cells {
            cells,
            low,
            high,
            first,
            last,
            block,
            whole: whole_columns,
        }
    }

    /// Column and last band (`i32::MAX`: the column's own list); with `first_band`, no gathering.
    pub fn column_up_to(&self, point: Vec2, top: f64) -> Option<(i32, i32)> {
        let Reach::Cells {
            low, last, whole, ..
        } = self.reach(Rect2::new(point, Vec2::ZERO), f64::NEG_INFINITY, top)
        else {
            return None;
        };
        let column = (low.y * self.size.x) + low.x;
        Some((column, if whole { i32::MAX } else { last }))
    }

    /// `i32::MAX` for one in no band, which only a column's own list holds.
    pub fn first_band(&self, bottom: f64, top: f64) -> i32 {
        let first = self.band_of(bottom);
        if first > self.band_of(top) {
            return i32::MAX;
        }

        first
    }

    /// Items may repeat, unordered: only for answers indifferent to both (ADR 0015).
    pub fn any_near(
        &self,
        box_: Rect2,
        bottom: f64,
        top: f64,
        item: &mut impl FnMut(i32) -> bool,
    ) -> bool {
        let Reach::Cells {
            cells,
            low,
            high,
            first,
            last,
            ..
        } = self.reach(box_, bottom, top)
        else {
            return self.all.iter().any(|&found| item(found));
        };
        for band in first..=last {
            for row in low.y..=high.y {
                for column in low.x..=high.x {
                    let cell = (((band * self.size.y) + row) * self.size.x) + column;
                    if cells[cell as usize].iter().any(|&found| item(found)) {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Along() without its lists, for a question any one item answers (a line of sight).
    pub fn any_along(
        &self,
        start: Vec2,
        end: Vec2,
        bottom: f64,
        top: f64,
        mut item: impl FnMut(i32) -> bool,
    ) -> bool {
        let stretches =
            SimMath::ceil_to_int(start.distance_to(end) / (self.side * Self::STRETCH_CELLS));
        if stretches <= 1 {
            return self.any_near(
                Rect2::new(start, Vec2::ZERO).expand(end),
                bottom,
                top,
                &mut item,
            );
        }

        for stretch in 0..stretches {
            let from = start.lerp(end, stretch as f64 / stretches as f64);
            let to = start.lerp(end, (stretch + 1) as f64 / stretches as f64);
            let box_ = Rect2::new(from, Vec2::ZERO)
                .expand(to)
                .grow(Self::STRETCH_SLACK);
            if self.any_near(box_, bottom, top, &mut item) {
                return true;
            }
        }

        false
    }

    fn kept_if_free(&self) -> Option<MutexGuard<'_, Kept>> {
        match self.kept.try_lock() {
            Ok(kept) => Some(kept),
            Err(std::sync::TryLockError::Poisoned(kept)) => Some(kept.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }

    /// Never held across another question.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Near() stretch by stretch, an item over two twice, so a long line never gets every item.
    pub fn along(&self, start: Vec2, end: Vec2, bottom: f64, top: f64) -> Vec<i32> {
        self.along_shared(start, end, bottom, top).to_vec()
    }

    /// `into` is never written to: every answer here is a list of its own.
    pub fn along_into(
        &self,
        start: Vec2,
        end: Vec2,
        bottom: f64,
        top: f64,
        _into: Option<&[i32]>,
    ) -> Vec<i32> {
        self.along(start, end, bottom, top)
    }

    pub fn along_shared(&self, start: Vec2, end: Vec2, bottom: f64, top: f64) -> Arc<Vec<i32>> {
        let stretches =
            SimMath::ceil_to_int(start.distance_to(end) / (self.side * Self::STRETCH_CELLS));
        if stretches <= 1 {
            return self.near_shared(Rect2::new(start, Vec2::ZERO).expand(end), bottom, top);
        }

        let mut found = Vec::new();
        for stretch in 0..stretches {
            let from = start.lerp(end, stretch as f64 / stretches as f64);
            let to = start.lerp(end, (stretch + 1) as f64 / stretches as f64);
            let near = self.near_shared(
                Rect2::new(from, Vec2::ZERO)
                    .expand(to)
                    .grow(Self::STRETCH_SLACK),
                bottom,
                top,
            );
            found.extend_from_slice(&near);
        }

        Arc::new(found)
    }

    /// Rows of the grid, each from its low-x end.
    pub fn cell_count(&self) -> i32 {
        self.lists.columns.len() as i32
    }

    pub fn cell_at(&self, point: Vec2) -> i32 {
        let at = self.cell_of(point);
        (at.y * self.size.x) + at.x
    }

    /// Every band's, in the order they went in.
    pub fn in_cell(&self, cell: i32) -> Vec<i32> {
        self.in_cell_list(cell).to_vec()
    }

    pub fn in_cell_list(&self, cell: i32) -> &[i32] {
        &self.lists.columns[cell as usize]
    }

    /// The nearest cell for a point off the grid.
    fn cell_of(&self, point: Vec2) -> Vec2i {
        let at = (point - self.origin) / self.side;
        Vec2i::new(
            Self::held(at.x, self.size.x - 1),
            Self::held(at.y, self.size.y - 1),
        )
    }

    /// Godot's clampi(floori()), clamped first so a value past 32 bits still gives `most`.
    fn held(value: f64, most: i32) -> i32 {
        if value.is_nan() || value <= 0.0 {
            return 0;
        }

        if value >= most as f64 {
            most
        } else {
            SimMath::floor_to_int(value)
        }
    }

    /// The nearest band for a height above or below them all.
    fn band_of(&self, height: f64) -> i32 {
        if self.bands == 1 {
            return 0;
        }

        SimMath::floor_to_int(SimMath::clamp(
            (height - self.low) / self.band,
            0.0,
            (self.bands - 1) as f64,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::SpatialIndex;
    use crate::rect2::Rect2;
    use crate::vec2::Vec2;
    use std::sync::Arc;

    /// Every bot's Surfaces copies a frame's grid, a liner's of 100,000 cells and more (ADR 0084).
    #[test]
    fn a_copy_shares_its_lists_until_one_is_written() {
        let all = Rect2::from_xywh(0.0, 0.0, 40.0, 20.0);
        let mut index = SpatialIndex::new(all, 2.0, Vec2::new(0.0, 12.0), 3.0, 1000.0);
        index.insert(0, Rect2::from_xywh(1.0, 1.0, 5.0, 5.0), 0.0, 2.0);
        index.insert(1, Rect2::from_xywh(20.0, 4.0, 3.0, 3.0), 3.0, 5.0);
        let near = |index: &SpatialIndex| {
            let mut found = index.near(all, 0.0, 12.0);
            found.sort_unstable();
            found
        };
        let mut copy = index.sharing();
        assert!(Arc::ptr_eq(&index.lists, &copy.lists), "one set of lists");
        assert_eq!(near(&copy), [0, 1]);

        copy.insert(2, Rect2::from_xywh(30.0, 10.0, 2.0, 2.0), 0.0, 2.0);
        assert!(
            !Arc::ptr_eq(&index.lists, &copy.lists),
            "its own once written"
        );
        assert_eq!(near(&copy), [0, 1, 2]);
        assert_eq!(near(&index), [0, 1], "the first as it was");
    }
}
