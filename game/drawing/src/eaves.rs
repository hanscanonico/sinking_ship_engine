//! The strip of a cell's box that lies outside its walls (Unity's `Eaves`).
//!
//! What it gathers when first asked (the boxes round each cell, her blockers filed by square)
//! it keeps, so `under` is `&mut self`: one sorting's own, on one thread. A round's bands are
//! filed when the round is gathered, not when first asked, which answers the same.

use crate::cover;
use crate::hull_shape::HullShape;
use crate::room_space::RoomSpace;
use crate::room_walls;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

/// The furthest a wall and the side of its cell's box stand apart for what lies between to
/// be under the eaves, in metres.
pub const REACH: f64 = 0.5;

/// The furthest a wall stands in from its cell's side for what lies between to look out
/// over a promenade open to the sea (Promenade), and how far out past the side its open
/// side is looked for, in steps of Step, in metres.
pub const PROMENADE_REACH: f64 = 1.0;
pub const PROMENADE_OUT: f64 = 6.0;
pub const STEP: f64 = 0.25;

/// How far past a cell's side the point asked whether it is open air lies.
pub const PAST: f64 = 0.02;

/// How far the open air past a cell's side reaches for it to be the open air, not a sliver.
pub const CLEAR: f64 = 0.1;

/// How far past a cell's side what stands over the open air past it is looked for from, a
/// hair past the side.
const EDGE: f64 = 0.001;

/// The side of a square of her plan her blockers and decks are filed by, for Promenade, in metres.
const SQUARE: f64 = 2.0;

/// The strip of a cell's box that lies outside its walls: a cell's box reaches as far as its
/// roof, and a deckhouse's roof stands out past its walls, so the hand's breadth between the
/// outside of a wall and the edge of the box is in the cell but under the open sky — what
/// looks at it looks out of her, not in (#153). A point is under the eaves when it stands
/// between a wall of hers and a side of its cell no further apart than Reach, nothing of hers
/// between it and the side, and past the side the open air (OpenAir) with nothing over it
/// — or a promenade under a deck, open at its side to the sea (Promenade), the wall then as
/// much as PromenadeReach in from the side: the Titanic's A deck under her boat deck (#187),
/// screened forward of her lounge (#228).
/// The inside of a room has no wall that near behind what it looks out at, even by a doorway.
pub struct Eaves {
    layout: Arc<ShipLayout>,
    cells: Arc<CellMap>,
    shell: Arc<HullShape>,
    rooms: Option<Arc<RoomSpace>>,
    /// Per cell, the boxes of her blockers and decks round it, gathered when first asked for.
    round: HashMap<i32, Arc<Round>>,
    /// Per square of her plan, her blockers and her decks (by index) whose plans reach into
    /// it, in her layout's order; filed when first asked for.
    blockers: Option<HashMap<(i32, i32), Vec<usize>>>,
    decks: Option<HashMap<(i32, i32), Vec<usize>>>,
}

impl Eaves {
    /// Her eaves over her cells and her drawn shell; her rooms' space given, or made when
    /// first wanted.
    pub fn new(
        layout: Arc<ShipLayout>,
        cells: Arc<CellMap>,
        shell: Arc<HullShape>,
        rooms: Option<Arc<RoomSpace>>,
    ) -> Eaves {
        Eaves {
            layout,
            cells,
            shell,
            rooms,
            round: HashMap::new(),
            blockers: None,
            decks: None,
        }
    }

    /// Whether a ship point in one of her cells is outside its walls, under the eaves of its roof.
    pub fn under(&mut self, point: Vec3) -> bool {
        let cell = self.cells.cell_at(point);
        self.under_in(point, cell)
    }

    /// Whether a ship point in one of her cells is outside its walls, under the eaves of its
    /// roof: the cell it is in (CellMap.CellAt) given.
    pub fn under_in(&mut self, point: Vec3, cell: i32) -> bool {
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

    /// Whether a point looks out of its cell's side one way, that side so far off.
    fn open(&mut self, cell: i32, point: Vec3, way: Vec3, far: f64) -> bool {
        // Past the side the open air first: most points of her look out of their cell's side
        // into another cell, and walking across to the side (Roomless) is the dearer question,
        // most of a Titanic's load when it was asked first (#298). Each point on the way out
        // worked out as it is first wanted: most are never wanted (#312).
        let past = point + way * (far + PAST);
        if !open_air(&self.cells, &self.shell, past) {
            return false;
        }
        let beyond = past + way * CLEAR;
        if !open_air(&self.cells, &self.shell, beyond) {
            return false;
        }

        // Further in than PromenadeReach, only across what no room of hers holds (#204); and
        // further in than Reach, only through no wall at its height on the way to the side,
        // as the walls round it are asked below. That asked before the walks out (Roomless,
        // Promenade), the cheaper question: most points along her A deck's houses look down
        // her promenade at a wall short of its end, and the walks were most of her load (#312).
        if far > PROMENADE_REACH && !over_sheer(&self.shell, point) {
            return false;
        }

        // The boxes round the cell that stand across the line the way out runs along, in
        // order: no other is crossed by it (Round).
        let round = self.round_of(cell);
        let across = if way.x != 0.0 {
            round.across_z(point.z)
        } else {
            round.across_x(point.x)
        };
        if far > REACH && walled(&round, across, point, past) {
            return false;
        }
        if far > PROMENADE_REACH && !self.roomless(point, way, far) {
            return false;
        }

        // Past Reach, or under a deck or a roof over what is past the side, only a promenade
        // open to the sea is out of doors; asked once, when first wanted.
        let mut promenade: Option<bool> = None;
        let mut opens = |eaves: &mut Eaves| -> bool {
            *promenade.get_or_insert_with(|| eaves.promenade(point, way, far))
        };
        if far > REACH && !opens(self) {
            return false;
        }

        // The wall it stands before, no further from the side than Reach (or PromenadeReach,
        // or, across what no room holds, just behind it).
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
            // A deck or a roof over what is past the side: not the open sky, but a
            // promenade's deckhead.
            if wall.crosses(side, beyond) && wall.high.y > point.y && !opens(self) {
                return false;
            }
            if wall.deck || wall.low.y > point.y || wall.high.y <= point.y {
                continue;
            }
            // A wall between the point and the side: it looks at the wall, not out.
            if wall.crosses(point, past) {
                return false;
            }
            backed |= wall.crosses(behind, point);
        }

        // Across what no room holds, it need stand before no wall: the deck and the deckhead
        // over a promenade look out at the sea as its walls do.
        backed || far > PROMENADE_REACH || self.roomless(point, way, far)
    }

    /// Whether all a point looks across to its cell's side, so far off, is held by no room of
    /// hers (RoomSpace), over her sheer where no plating of hers walls it in: open deck
    /// inside a cell's box, as her promenade forward of her lounge is inside her A deck's —
    /// which the Godot game, sorting by her rooms and not her cells, draws in the open air
    /// (#204).
    fn roomless(&mut self, point: Vec3, way: Vec3, far: f64) -> bool {
        if !over_sheer(&self.shell, point) {
            return false;
        }
        let rooms = self
            .rooms
            .get_or_insert_with(|| Arc::new(RoomSpace::new(Arc::clone(&self.layout))));
        let mut onward = PAST;
        while onward < far + STEP {
            let at = point + way * onward.min(far);
            if !over_sheer(&self.shell, at) || rooms.holds(at) {
                return false;
            }
            onward += STEP;
        }
        true
    }

    /// Whether what a point looks out at past its cell's side is a promenade open to the sea
    /// (#187): going on out the same way a Step at a time, in the open air (OpenAir) and
    /// through no blocker of hers standing at the point's height, it comes out from under
    /// every deck and roof of hers within PromenadeOut — and there no deck of hers lies under
    /// it, so it has come out over her side, to the sea. It may go through one wall on the
    /// way, a screen along her side (#228). A recess roofed over that opens onto an open deck
    /// of hers, as under her B deck's overhang aft over her after well deck, is not one.
    fn promenade(&mut self, point: Vec3, way: Vec3, far: f64) -> bool {
        let layout = Arc::clone(&self.layout);
        let mut screen: Option<usize> = None;
        let mut onward = far + PAST;
        while onward <= far + PROMENADE_OUT {
            let at = point + way * onward;
            if !open_air(&self.cells, &self.shell, at) {
                return false;
            }
            let mut over = false;
            let mut under = false;
            let mut screened = false;
            for &index in self.near(at) {
                let blocker = &layout.blockers[index];
                if !holds(blocker, at) {
                    continue;
                }
                // One wall at the point's height it goes through: a screen along her side, as
                // her A deck's forward of her lounge, windowed to the sea (#228) — so long as
                // past it, it comes out over the sea.
                if blocker.bottom <= point.y && blocker.top > point.y {
                    if screen.is_some_and(|s| s != index) || !room_walls::is_wall(blocker) {
                        return false;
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
                return !under;
            }
            onward += STEP;
        }
        false
    }

    /// Her blockers whose plan may hold a point's, in her layout's order: Promenade asks it
    /// at every step out from every point near a cell's side, and went through all of a
    /// Titanic's blockers each time, most of her load (#298).
    fn near(&mut self, at: Vec3) -> &[usize] {
        let layout = &self.layout;
        let filed = self.blockers.get_or_insert_with(|| {
            let mut squares = HashMap::new();
            for (index, blocker) in layout.blockers.iter().enumerate() {
                let (low, high) = plan(blocker);
                file(&mut squares, low, high, index);
            }
            squares
        });
        filed
            .get(&(key(at.x), key(at.z)))
            .map_or(&[][..], Vec::as_slice)
    }

    /// Her decks whose plan may hold a point's, in her layout's order.
    fn decks_near(&mut self, at: Vec3) -> &[usize] {
        let layout = &self.layout;
        let filed = self.decks.get_or_insert_with(|| {
            let mut squares = HashMap::new();
            for (index, platform) in layout.platforms.iter().enumerate() {
                file(
                    &mut squares,
                    platform.area.position,
                    platform.area.end(),
                    index,
                );
            }
            squares
        });
        filed
            .get(&(key(at.x), key(at.z)))
            .map_or(&[][..], Vec::as_slice)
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

/// Whether a ship point is in the open air as her cells and her shell have it: in none of
/// her cells, and over her sheer — where no plating of hers stands between it and her
/// inside (HullShape), so not the sliver between a cell and her side. Her shell is asked
/// first, the cheaper question: two of three points her eaves ask of stand under her
/// sheer, and finding the cell a point is in was most of the asking (#312).
pub fn open_air(cells: &CellMap, shell: &HullShape, point: Vec3) -> bool {
    // Over her keel and clear of her sides (HullShape.OverKeelClear: Keel and Breadth, her
    // stations searched once and no line of hers walked).
    if !shell.over_keel_clear(point.x, point.y, if point.z >= 0.0 { 1 } else { -1 }) {
        return false;
    }
    !cover::covered(Some(cells), point)
}

/// Whether a ship point stands over a drawn shell's sheer, where no plating walls it in.
pub fn over_sheer(shell: &HullShape, at: Vec3) -> bool {
    let x =
        at.x.min(shell.stations[shell.stations.len() - 1])
            .max(shell.stations[0]);
    !shell.reaches(x, at.y, if at.z >= 0.0 { 1 } else { -1 })
}

/// Whether a wall round a cell — a blocker's box (RoundOf), not a deck — stands at a
/// point's height between it and a point past its cell's side (Open). Only the boxes of
/// the round that stand across the line the way runs along are asked (Round): no other
/// can stand on the way. Going through every box round a cell, thousands of a Titanic's,
/// was most of her eaves, and then the squares of her plan the way runs through (#312).
fn walled(round: &Round, across: &[usize], point: Vec3, past: Vec3) -> bool {
    across.iter().any(|&index| {
        let wall = round.boxes[index];
        !(wall.deck || wall.low.y > point.y || wall.high.y <= point.y) && wall.crosses(point, past)
    })
}

/// A blocker's plan, low corner and high: a box's area, a cylinder's square round it.
fn plan(blocker: &ShipBlocker) -> (Vec2, Vec2) {
    if blocker.shape == BlockerShape::Box {
        (blocker.area.position, blocker.area.end())
    } else {
        let radius = Vec2::new(blocker.radius, blocker.radius);
        (blocker.centre - radius, blocker.centre + radius)
    }
}

fn key(along: f64) -> i32 {
    (along / SQUARE).floor() as i32
}

/// Files a thing under every square its plan, from its low corner to its high one, reaches
/// into, edges and all.
fn file(squares: &mut HashMap<(i32, i32), Vec<usize>>, low: Vec2, high: Vec2, thing: usize) {
    for x in key(low.x)..=key(high.x) {
        for z in key(low.y)..=key(high.y) {
            squares.entry((x, z)).or_default().push(thing);
        }
    }
}

/// Whether a blocker's plan holds a point's.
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

/// How wide a band of her is, in metres; and the most bands a round is filed in.
const BAND: f64 = 1.0;
const MOST_BANDS: usize = 4096;

/// The boxes round a cell (RoundOf), in their order, and filed by the stretch of her each
/// stands over across her and along her: a level line along her at a z crosses no box
/// whose own z-span does not hold z, and one across her at an x none whose x-span does not
/// hold x (Box.Crosses), so the boxes filed in the band of her that z, or x, falls in are
/// every box such a line can cross, and more, in their order. A cell of a Titanic's has
/// hundreds round it, and every point looking out of it went through them all (#312).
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

    /// The numbers of the boxes, in order, that a level line along her at a z may cross:
    /// every one whose z-span holds z.
    fn across_z(&self, z: f64) -> &[usize] {
        &self.by_z[band_of(z, self.from_z, self.by_z.len())]
    }

    /// The numbers of the boxes, in order, that a level line across her at an x may cross:
    /// every one whose x-span holds x.
    fn across_x(&self, x: f64) -> &[usize] {
        &self.by_x[band_of(x, self.from_x, self.by_x.len())]
    }
}

/// Each band's boxes, filed by their x-spans or their z-spans, from the lowest of them.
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

/// The band a coordinate falls in, held to the bands there are: never fewer for a lower one.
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

/// A blocker's box, or a deck's sheet (Deck): a roof to what is under it, never a wall.
#[derive(Clone, Copy, Debug)]
struct Box {
    low: Vec3,
    high: Vec3,
    deck: bool,
}

impl Box {
    /// Whether the plan of a level run from one point to another, along her or across her,
    /// passes through the box's.
    fn crosses(&self, from: Vec3, to: Vec3) -> bool {
        from.x.min(to.x) < self.high.x
            && from.x.max(to.x) > self.low.x
            && from.z.min(to.z) < self.high.z
            && from.z.max(to.z) > self.low.z
    }
}
