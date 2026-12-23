//! The strip of a cell's box outside its walls; caches as it goes, so one sorting's own.

use crate::cover;
use crate::hull_shape::HullShape;
use crate::plan_grid::PlanGrid;
use crate::room_space::RoomSpace;
use crate::room_walls;
use crate::room_walls::plan_of;
use crate::stair_steps::is_deck;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// Metres between a wall and its cell's side for what lies between to be under the eaves.
pub const REACH: f64 = 0.5;

/// As REACH, before a promenade open to the sea, whose open side is looked for PROMENADE_OUT out.
pub(crate) const PROMENADE_REACH: f64 = 1.0;
pub(crate) const PROMENADE_OUT: f64 = 6.0;
/// How deep between her sides a recess may run in from the open deck before it.
const ALCOVE_REACH: f64 = 7.5;
pub const STEP: f64 = 0.25;

pub(crate) const PAST: f64 = 0.02;

/// How far the open air past a cell's side reaches for it to be the open air, not a sliver.
pub const CLEAR: f64 = 0.1;

const EDGE: f64 = 0.001;

/// Metres.
const SQUARE: f64 = 2.0;

/// Where a way out from under her roofs comes out.
enum Out {
    Sea,
    Deck,
    No,
}

pub struct Eaves {
    layout: Arc<ShipLayout>,
    cells: Arc<CellMap>,
    shell: Arc<HullShape>,
    rooms: Option<Arc<RoomSpace>>,
    round: HashMap<i32, Arc<Round>>,
    blockers: Option<PlanGrid<usize>>,
    decks: Option<PlanGrid<usize>>,
    /// Her decks that climb: a level way out from under one comes up against it.
    climbing: Vec<ShipRamp>,
}

impl Eaves {
    pub fn new(
        layout: Arc<ShipLayout>,
        cells: Arc<CellMap>,
        shell: Arc<HullShape>,
        rooms: Option<Arc<RoomSpace>>,
    ) -> Eaves {
        let climbing = layout.ramps.iter().filter(|ramp| is_deck(ramp));
        Eaves {
            climbing: climbing.cloned().collect(),
            layout,
            cells,
            shell,
            rooms,
            round: HashMap::new(),
            blockers: None,
            decks: None,
        }
    }

    pub(crate) fn under_in(&mut self, point: Vec3, cell: i32) -> bool {
        if cell == CellMap::NONE {
            return false;
        }
        let structure = self.cells.structure();
        let bx = &structure.cells[cell as usize];
        let (low, high) = (bx.low, bx.high);
        self.open(cell, point, Vec3::new(-1.0, 0.0, 0.0), point.x - low.x)
            || self.open(cell, point, Vec3::new(1.0, 0.0, 0.0), high.x - point.x)
            || self.open(cell, point, Vec3::new(0.0, 0.0, -1.0), point.z - low.z)
            || self.open(cell, point, Vec3::new(0.0, 0.0, 1.0), high.z - point.z)
    }

    fn open(&mut self, cell: i32, point: Vec3, way: Vec3, far: f64) -> bool {
        // Cheap questions first: walking across to the side (`roomless`) is dearer.
        let past = point + way * (far + PAST);
        if !open_air(&self.cells, &self.shell, past) {
            return false;
        }
        let beyond = past + way * CLEAR;
        if !open_air(&self.cells, &self.shell, beyond) {
            return false;
        }

        if far > PROMENADE_REACH && !alcove(way, far) && !over_sheer(&self.shell, point) {
            return false;
        }

        let round = self.round_of(cell);
        let across = if way.x != 0.0 {
            round.across_z(point.z)
        } else {
            round.across_x(point.x)
        };
        if far > REACH && walled(&round, across, point, past) {
            return false;
        }
        if self.climbing.iter().any(|deck| meets(deck, point, past)) {
            return false;
        }
        if far > PROMENADE_REACH && !self.roomless(point, way, far) {
            return false;
        }

        // Past REACH, or roofed past the side: a promenade, or an alcove no room holds, off a deck.
        let mut promenade: Option<bool> = None;
        let mut opens = |eaves: &mut Eaves| -> bool {
            *promenade.get_or_insert_with(|| match eaves.promenade(point, way, far) {
                Out::Sea => true,
                Out::Deck => eaves.roomless(point, way, far),
                Out::No => false,
            })
        };
        if far > REACH && !opens(self) {
            return false;
        }

        let side = point + way * (far + EDGE);
        let back = if far > PROMENADE_REACH {
            CLEAR
        } else {
            (if far > REACH { PROMENADE_REACH } else { REACH }) - far
        };
        let behind = point - way * back;
        let mut backed = false;
        for &index in across {
            let wall = round.boxes[index];
            // A roof past the side is no open sky, unless a promenade's deckhead.
            if wall.crosses(side, beyond) && wall.high.y > point.y && !opens(self) {
                return false;
            }
            if wall.deck || wall.low.y > point.y || wall.high.y <= point.y {
                continue;
            }
            if wall.crosses(point, past) {
                return false;
            }
            backed |= wall.crosses(behind, point);
        }

        // A promenade's deck and deckhead look out at the sea as its walls do: no wall needed.
        backed || far > PROMENADE_REACH || self.roomless(point, way, far)
    }

    /// Open deck inside a cell's box, as her promenade forward of her lounge is, or an alcove.
    fn roomless(&mut self, point: Vec3, way: Vec3, far: f64) -> bool {
        let within = alcove(way, far);
        if !within && !over_sheer(&self.shell, point) {
            return false;
        }
        let rooms = self
            .rooms
            .get_or_insert_with(|| Arc::new(RoomSpace::new(Arc::clone(&self.layout))));
        let mut onward = PAST;
        while onward < far + STEP {
            let at = point + way * onward.min(far);
            if (!within && !over_sheer(&self.shell, at)) || rooms.holds(at) {
                return false;
            }
            onward += STEP;
        }
        true
    }

    /// Stepping out through one screen at most, it leaves every roof: over her side, or a deck.
    fn promenade(&mut self, point: Vec3, way: Vec3, far: f64) -> Out {
        let layout = Arc::clone(&self.layout);
        let mut screen: Option<usize> = None;
        let mut onward = far + PAST;
        while onward <= far + PROMENADE_OUT {
            let at = point + way * onward;
            if !open_air(&self.cells, &self.shell, at) {
                return Out::No;
            }
            let mut over = false;
            let mut under = false;
            let mut screened = false;
            for &index in self.near(at) {
                let blocker = &layout.blockers[index];
                if !holds(blocker, at) || stands_low(&layout, blocker) {
                    continue;
                }
                // A screen along her side, as her A deck's forward of her lounge, windowed.
                if blocker.bottom <= point.y && blocker.top > point.y {
                    if screen.is_some_and(|s| s != index) || !room_walls::is_wall(blocker) {
                        return Out::No;
                    }
                    screen = Some(index);
                    screened = true;
                    continue;
                }
                over |= blocker.bottom > point.y;
                under |= blocker.top <= point.y;
            }
            for &index in self.decks_near(at) {
                let platform = &layout.platforms[index];
                if platform.contains(at.x, at.z) {
                    over |= platform.height > point.y;
                    under |= platform.height <= point.y;
                }
            }
            if !over && !screened {
                return if under { Out::Deck } else { Out::Sea };
            }
            onward += STEP;
        }
        Out::No
    }

    /// Filed by square: walking all a Titanic's blockers at every step was most of her load.
    fn near(&mut self, at: Vec3) -> &[usize] {
        let layout = &self.layout;
        let filed = self.blockers.get_or_insert_with(|| {
            let mut squares = PlanGrid::new(SQUARE);
            for (index, blocker) in layout.blockers.iter().enumerate() {
                squares.file(plan_of(blocker), index);
            }
            squares
        });
        filed.at(at.x, at.z)
    }

    fn decks_near(&mut self, at: Vec3) -> &[usize] {
        let layout = &self.layout;
        let filed = self.decks.get_or_insert_with(|| {
            let mut squares = PlanGrid::new(SQUARE);
            for (index, platform) in layout.platforms.iter().enumerate() {
                squares.file(platform.area, index);
            }
            squares
        });
        filed.at(at.x, at.z)
    }

    fn round_of(&mut self, cell: i32) -> Arc<Round> {
        if let Some(kept) = self.round.get(&cell) {
            return Arc::clone(kept);
        }
        let structure = self.cells.structure();
        let bx = &structure.cells[cell as usize];
        let reach = REACH + PAST + CLEAR + 0.01;
        let from_x = bx.low.x - reach;
        let to_x = bx.high.x + reach;
        let from_z = bx.low.z - reach;
        let to_z = bx.high.z + reach;
        let mut round = Vec::new();
        for blocker in &self.layout.blockers {
            let (low, high) = plan(blocker);
            if low.x < to_x
                && high.x > from_x
                && low.y < to_z
                && high.y > from_z
                && blocker.top > bx.low.y
                && !stands_low(&self.layout, blocker)
            {
                round.push(Box {
                    low: Vec3::new(low.x, blocker.bottom, low.y),
                    high: Vec3::new(high.x, blocker.top, high.y),
                    deck: false,
                });
            }
        }
        for platform in &self.layout.platforms {
            let low = platform.area.position;
            let high = platform.area.end();
            if low.x < to_x
                && high.x > from_x
                && low.y < to_z
                && high.y > from_z
                && platform.height > bx.low.y
            {
                round.push(Box {
                    low: Vec3::new(low.x, platform.height, low.y),
                    high: Vec3::new(high.x, platform.height, high.y),
                    deck: true,
                });
            }
        }
        let kept = Arc::new(Round::new(round));
        self.round.insert(cell, Arc::clone(&kept));
        kept
    }
}

/// Fore or aft out of the mouth of a recess between her sides, as under her poop's front.
fn alcove(way: Vec3, far: f64) -> bool {
    way.x != 0.0 && far <= ALCOVE_REACH
}

/// In no cell and clear of her shell, so not the sliver between a cell and her side.
pub fn open_air(cells: &CellMap, shell: &HullShape, point: Vec3) -> bool {
    // The shell first, the cheaper question.
    if !shell.over_keel_clear(point.x, point.y, if point.z >= 0.0 { 1 } else { -1 }) {
        return false;
    }
    !cover::covered(Some(cells), point)
}

pub fn over_sheer(shell: &HullShape, at: Vec3) -> bool {
    let x =
        at.x.min(shell.stations[shell.stations.len() - 1])
            .max(shell.stations[0]);
    !shell.reaches(x, at.y, if at.z >= 0.0 { 1 } else { -1 })
}

/// Whether a level way passes through a climbing deck, where the deck is at its height.
fn meets(deck: &ShipRamp, from: Vec3, to: Vec3) -> bool {
    let (start, end) = (deck.start_height, deck.end_height);
    let share = (from.y - start) / (end - start);
    if !(0.0..=1.0).contains(&share) {
        return false;
    }
    let (low, high) = (deck.area.position, deck.area.end());
    let (at, a, b, aside, near, far) = match deck.axis {
        RampAxis::X => (
            low.x + (high.x - low.x) * share,
            from.x,
            to.x,
            from.z,
            low.y,
            high.y,
        ),
        RampAxis::Z => (
            low.y + (high.y - low.y) * share,
            from.z,
            to.z,
            from.x,
            low.x,
            high.x,
        ),
    };
    aside > near && aside < far && (a - at) * (b - at) < 0.0
}

/// Only the boxes across the way's line are asked: no other can stand on the way.
fn walled(round: &Round, across: &[usize], point: Vec3, past: Vec3) -> bool {
    across.iter().any(|&index| {
        let wall = round.boxes[index];
        !(wall.deck || wall.low.y > point.y || wall.high.y <= point.y) && wall.crosses(point, past)
    })
}

/// A locker, a bench, a coaming: what stands low on a deck walls nothing in (ADR 0195).
fn stands_low(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    crate::ship_drawing::gear(layout, blocker, blocker.bottom as f32, blocker.top as f32)
}

fn plan(blocker: &ShipBlocker) -> (Vec2, Vec2) {
    let plan = crate::room_walls::plan_of(blocker);
    (plan.position, plan.end())
}

fn holds(blocker: &ShipBlocker, at: Vec3) -> bool {
    if blocker.shape == BlockerShape::Box {
        at.x >= blocker.area.position.x
            && at.x <= blocker.area.end().x
            && at.z >= blocker.area.position.y
            && at.z <= blocker.area.end().y
    } else {
        Vec2::new(at.x, at.z).distance_to(blocker.centre) <= blocker.radius
    }
}

/// Metres.
const BAND: f64 = 1.0;
const MOST_BANDS: usize = 4096;

/// Boxes filed by band: a level line at a z (or x) can only cross those filed in its band.
struct Round {
    boxes: Vec<Box>,
    by_z: Vec<Vec<usize>>,
    from_z: f64,
    by_x: Vec<Vec<usize>>,
    from_x: f64,
}

impl Round {
    fn new(boxes: Vec<Box>) -> Round {
        let (by_z, from_z) = banded(&boxes, false);
        let (by_x, from_x) = banded(&boxes, true);
        Round {
            boxes,
            by_z,
            from_z,
            by_x,
            from_x,
        }
    }

    fn across_z(&self, z: f64) -> &[usize] {
        &self.by_z[band_of(z, self.from_z, self.by_z.len())]
    }

    fn across_x(&self, x: f64) -> &[usize] {
        &self.by_x[band_of(x, self.from_x, self.by_x.len())]
    }
}

fn banded(boxes: &[Box], by_x: bool) -> (Vec<Vec<usize>>, f64) {
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for b in boxes {
        low = low.min(if by_x { b.low.x } else { b.low.z });
        high = high.max(if by_x { b.high.x } else { b.high.z });
    }
    let from = if boxes.is_empty() { 0.0 } else { low };
    let count = if boxes.is_empty() {
        1
    } else {
        (((high - low) / BAND).floor() as i64 + 1).clamp(1, MOST_BANDS as i64) as usize
    };
    let mut bands = vec![Vec::new(); count];
    for (index, b) in boxes.iter().enumerate() {
        let last = band_of(if by_x { b.high.x } else { b.high.z }, from, count);
        for band in band_of(if by_x { b.low.x } else { b.low.z }, from, count)..=last {
            bands[band].push(index);
        }
    }
    (bands, from)
}

fn band_of(at: f64, from: f64, count: usize) -> usize {
    let band = ((at - from) / BAND).floor();
    if band.is_nan() || band <= 0.0 {
        return 0;
    }
    if band >= (count - 1) as f64 {
        count - 1
    } else {
        band as usize
    }
}

#[derive(Clone, Copy, Debug)]
struct Box {
    low: Vec3,
    high: Vec3,
    /// A deck's sheet: a roof to what is under it, never a wall.
    deck: bool,
}

impl Box {
    /// In plan only.
    fn crosses(&self, from: Vec3, to: Vec3) -> bool {
        from.x.min(to.x) < self.high.x
            && from.x.max(to.x) > self.low.x
            && from.z.min(to.z) < self.high.z
            && from.z.max(to.z) > self.low.z
    }
}
