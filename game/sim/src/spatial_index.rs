//! A uniform grid in ship space (D6, SH18): a rectangle of the ship plane (x, z) cut into
//! square cells of a side the data gives (IndexRules), each listing, in the order they went in,
//! the items whose areas reach into it; and each cell cut again into bands of a height the data
//! gives, each listing those of them whose heights reach into it. A point off the grid is in
//! the nearest cell on its edge, and a height above or below every band in the nearest band, so
//! nothing is ever off it. Items go in in ascending number, and Near() answers in ascending
//! number, each once: the order a scan of every item meets them in (D4), so a caller asking it
//! in place of the whole list meets the same candidates in the same order and decides as it
//! did. A side of infinity is one cell, a band of infinity one band, and Near() that scan; and
//! a query reaching more cells than the data's scan_over is handed every item — that scan
//! itself, cheaper than gathering them.
//!
//! Ported from the C# `SpatialIndex.cs`. Each list it holds is an `Arc`, so what C# hands out
//! as the list itself (a cell's own, a block kept) is handed out here as that `Arc`
//! (`near_shared`, `along_shared`); `near` and `along` hand a copy.

use crate::floor_clearances::cs_compare;
use crate::rect2::Rect2;
use crate::ship_blocker::BlockerShape;
use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use indexmap::IndexMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A uniform grid in ship space (D6, SH18): a rectangle of the ship plane (x, z) cut into square cells of a side the data gives (IndexRules), each listing, in the order they went in, the items whose areas reach into it; and each cell cut again into bands of a height the data gives, each listing those of them whose heights reach into it. A point off the grid is in the nearest cell on its edge, and a height above or below every band in the nearest band, so nothing is ever off it. Items go in in ascending number, and Near() answers in ascending number, each once: the order a scan of every item meets them in (D4), so a caller asking it in place of the whole list meets the same candidates in the same order and decides as it did. A side of infinity is one cell, a band of infinity one band, and Near() that scan; and a query reaching more cells than the data's scan_over is handed every item — that scan itself, cheaper than gathering them.
#[derive(Debug)]
pub struct SpatialIndex {
    origin: Vec2,
    side: f64,
    size: Vec2i,
    /// The height the lowest band starts at, a band's height, and how many there are.
    low: f64,
    band: f64,
    bands: i32,
    scan_over: f64,
    /// Per cell of the plane, every item over it; and per band of each, band after band, the items reaching into it — with one band, the plane's cells themselves (`cells` is then empty, and `columns` read for it).
    columns: Vec<Arc<Vec<i32>>>,
    cells: Vec<Arc<Vec<i32>>>,
    /// The cells of each holding anything, so that Clear() empties only those.
    filled_columns: Vec<i32>,
    filled: Vec<i32>,
    /// Every item in, in ascending number.
    all: Arc<Vec<i32>>,
    /// What Near() keeps from one question to the next: a cache, so behind a lock, which lets
    /// a query be `&self` as C#'s is a plain call (docs/sim-architecture.md, Caches).
    kept: Mutex<Kept>,
    last: i32,
}

/// What Near() keeps from one question to the next.
#[derive(Debug, Default)]
struct Kept {
    /// The items of each block of cells Near() has gathered, by its corner cells and its bands, until anything goes in or is cleared.
    blocks: IndexMap<(i32, i32, i32, i32), Arc<Vec<i32>>>,
}

/// What a Near() question reaches: every item, or a block of cells — its corner cells, its
/// bands (both 0 when it reads the plane's columns) and its key among the kept blocks.
enum Reach<'a> {
    All,
    Cells {
        cells: &'a [Arc<Vec<i32>>],
        low: Vec2i,
        high: Vec2i,
        first: i32,
        last: i32,
        block: (i32, i32, i32, i32),
    },
}

/// A grid of the same cells as this one, with its blocks kept as this one's are now.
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
    /// The most blocks Near() keeps once gathered: a body's reach or a swimmer's search asked again finds its block kept, but sight lines, seldom asked twice, would pile up without end — past this many it forgets them all and starts again.
    pub const KEPT_BLOCKS: i32 = 1024;

    /// How far past its ends Near() takes a query's heights: a caller's own sums of heights may round a hair past them.
    pub const ROUNDING: f64 = 0.000001;

    /// How many cells long the stretches of a line Along() asks Near() of are at most, and how far each stretch's box reaches past it: well past what rounding moves a point of the line by.
    pub const STRETCH_CELLS: f64 = 2.0;

    pub const STRETCH_SLACK: f64 = 0.001;

    /// A grid over bounds (x/z) of cells so many metres square, cut into bands so many metres high from the heights' low (x) to its high (y), that hands a query reaching more than scanOver cells every item.
    /// C# defaults: heights = default, band = double.PositiveInfinity, scanOver = double.PositiveInfinity.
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
            columns,
            cells,
            filled_columns: Vec::new(),
            filled: Vec::new(),
            all: Arc::new(Vec::new()),
            kept: Mutex::new(Kept::default()),
            last: -1,
        }
    }

    /// A grid holding what this one holds, its cells the same ones — nothing goes into either again — with its own Near() blocks, so each may be asked on a thread of its own (ShapeStock).
    pub fn sharing(&self) -> SpatialIndex {
        SpatialIndex {
            origin: self.origin,
            side: self.side,
            size: self.size,
            low: self.low,
            band: self.band,
            bands: self.bands,
            scan_over: self.scan_over,
            columns: self.columns.clone(),
            cells: self.cells.clone(),
            filled_columns: self.filled_columns.clone(),
            filled: self.filled.clone(),
            all: Arc::clone(&self.all),
            kept: Mutex::new(Kept::default()),
            last: self.last,
        }
    }

    /// The rectangle (x/z) every platform, ramp and blocker of a layout stands in — a cylinder by its square.
    pub fn bounds_of(layout: &ShipLayout) -> Rect2 {
        let mut areas = Vec::new();
        for platform in &layout.platforms {
            areas.push(platform.area);
        }

        for ramp in &layout.ramps {
            areas.push(ramp.area);
        }

        for blocker in &layout.blockers {
            if blocker.shape == BlockerShape::Box {
                areas.push(blocker.area);
            } else {
                let corner = blocker.centre - Vec2::new(blocker.radius, blocker.radius);
                areas.push(Rect2::new(
                    corner,
                    Vec2::new(blocker.radius, blocker.radius) * 2.0,
                ));
            }
        }

        if areas.is_empty() {
            return Rect2::from_xywh(0.0, 0.0, 0.0, 0.0);
        }

        let mut bounds = areas[0];
        for area in &areas {
            bounds = bounds.merge(*area);
        }

        bounds
    }

    /// The lowest (x) and highest (y) any platform, ramp end or blocker of a layout stands.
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

    /// Puts an item, numbered above every item already in, into every cell its area (x/z) reaches, in every band from a bottom up to a top.
    /// C# defaults: bottom = double.NegativeInfinity, top = double.PositiveInfinity.
    pub fn insert(&mut self, item: i32, area: Rect2, bottom: f64, top: f64) {
        assert!(item > self.last, "items go in in ascending number");
        self.last = item;
        Arc::make_mut(&mut self.all).push(item);
        self.kept().blocks.clear();
        let low = self.cell_of(area.position);
        let high = self.cell_of(area.end());
        for row in low.y..=high.y {
            for column in low.x..=high.x {
                let cell = (row * self.size.x) + column;
                let list = Arc::make_mut(&mut self.columns[cell as usize]);
                if list.is_empty() {
                    self.filled_columns.push(cell);
                }

                list.push(item);
            }
        }

        if self.bands == 1 {
            return;
        }

        let last_band = self.band_of(top);
        for band in self.band_of(bottom)..=last_band {
            for row in low.y..=high.y {
                for column in low.x..=high.x {
                    let cell = (((band * self.size.y) + row) * self.size.x) + column;
                    let list = Arc::make_mut(&mut self.cells[cell as usize]);
                    if list.is_empty() {
                        self.filled.push(cell);
                    }

                    list.push(item);
                }
            }
        }
    }

    /// Takes every item out.
    pub fn clear(&mut self) {
        for &cell in &self.filled_columns {
            Arc::make_mut(&mut self.columns[cell as usize]).clear();
        }

        for &cell in &self.filled {
            Arc::make_mut(&mut self.cells[cell as usize]).clear();
        }

        self.filled_columns.clear();
        self.filled.clear();
        Arc::make_mut(&mut self.all).clear();
        self.kept().blocks.clear();
        self.last = -1;
    }

    /// The items whose areas reach the cells a box (x/z) touches, in the bands from a bottom up to a top, in ascending number, each once: every item whose area meets the box and whose heights meet those is among them. What it hands back may be a cell's own list: never added to.
    /// C# defaults: bottom = double.NegativeInfinity, top = double.PositiveInfinity.
    pub fn near(&self, box_: Rect2, bottom: f64, top: f64) -> Vec<i32> {
        self.near_shared(box_, bottom, top).to_vec()
    }

    /// Near(), the list itself: a cell's own, a block kept or every item.
    pub fn near_shared(&self, box_: Rect2, bottom: f64, top: f64) -> Arc<Vec<i32>> {
        let Reach::Cells {
            cells,
            low,
            high,
            first,
            last,
            block,
        } = self.reach(box_, bottom, top)
        else {
            return Arc::clone(&self.all);
        };
        if low == high && first == last {
            let cell = (((first * self.size.y) + low.y) * self.size.x) + low.x;
            return Arc::clone(&cells[cell as usize]);
        }

        // The kept blocks are a cache, shared by whoever reads her decks (a bot's walk graph
        // asks of them side by side with the others'): a question finding it busy gathers its
        // block itself rather than wait, and the lock is never held while a block is gathered.
        // What a block holds is the same whoever gathers it, so nothing depends on who won.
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

    /// The cells and bands a box (x/z) from a bottom up to a top reaches, as Near() reads them:
    /// every item, past scan_over cells; else a block of cells, of the plane's columns where
    /// every band is reached.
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
            &self.columns
        } else {
            &self.cells
        };
        Reach::Cells {
            cells,
            low,
            high,
            first,
            last,
            block,
        }
    }

    /// Whether any item Near() would hand for a box answers yes: each item of each cell the
    /// box reaches asked straight from the cell's list — an item over several cells asked once
    /// for each — with nothing gathered, sorted or kept. The same items as Near()'s, so a
    /// question whose answer is the same whatever order its items are met in, and however
    /// often, answers as it would over Near()'s list (ADR 0015).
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

    /// Along(), asked as AnyNear() is: whether any item that may reach the line answers yes,
    /// stretch by stretch as Along() gathers them, the first yes the answer. For a question
    /// any one item answers (a line of sight), it is Along()'s answer without its lists.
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

    /// What Near() keeps, if no other thread is reading it now.
    fn kept_if_free(&self) -> Option<MutexGuard<'_, Kept>> {
        match self.kept.try_lock() {
            Ok(kept) => Some(kept),
            Err(std::sync::TryLockError::Poisoned(kept)) => Some(kept.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }

    /// What Near() keeps, locked for one question: a lock never held across another.
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The items whose areas may reach the straight line from a start to an end (x/z), in the bands from a bottom up to a top: Near() of the line's box for a line no longer than StretchCells cells, else of the box of each stretch of it that long, a hair over, one after the other — an item over two stretches is there twice, and the order is theirs. Every item whose area meets the line is among them: for a question any one of them answers, so a line the length of her is never handed every item she has, nor a box of cells mostly off the line.
    /// C# defaults: bottom = double.NegativeInfinity, top = double.PositiveInfinity.
    pub fn along(&self, start: Vec2, end: Vec2, bottom: f64, top: f64) -> Vec<i32> {
        self.along_shared(start, end, bottom, top).to_vec()
    }

    /// Along(), a line of more than one stretch gathered into a list of the caller's, emptied first, rather than a new one (none, a new one): what it hands back is that list or one of Near()'s, to be read — never added to — before that list is handed in again.
    ///
    /// Here every answer is a list of its own; `into` is not written to.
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

    /// Along(), the list itself where it is one of Near()'s.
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

    /// How many cells there are in the plane: rows of the grid, each from its low-x end.
    pub fn cell_count(&self) -> i32 {
        self.columns.len() as i32
    }

    /// The cell of the plane holding a point (x/z), by number.
    pub fn cell_at(&self, point: Vec2) -> i32 {
        let at = self.cell_of(point);
        (at.y * self.size.x) + at.x
    }

    /// The items over a cell of the plane, every band's, in the order they went in. Never added to.
    pub fn in_cell(&self, cell: i32) -> Vec<i32> {
        self.in_cell_list(cell).to_vec()
    }

    /// InCell(), the cell's own list.
    pub fn in_cell_list(&self, cell: i32) -> &[i32] {
        &self.columns[cell as usize]
    }

    /// The column and row of the cell holding a point (x/z), the nearest one for a point off the grid.
    fn cell_of(&self, point: Vec2) -> Vec2i {
        let at = (point - self.origin) / self.side;
        Vec2i::new(
            Self::held(at.x, self.size.x - 1),
            Self::held(at.y, self.size.y - 1),
        )
    }

    /// A number's whole part held from 0 to a most: Godot's clampi(floori()), held before it is made a whole number so that one too great for 32 bits is the most all the same.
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

    /// The band holding a height, the nearest one for a height above or below them all.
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
