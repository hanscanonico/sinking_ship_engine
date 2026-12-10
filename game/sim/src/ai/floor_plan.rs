//! Her decks' floors read once for BotFloorWay's searches (ADR 0082): per deck, the squares
//! where a snug body stands on that deck and nothing of her own is near enough to hold it. Read
//! off her layout, which never changes, so never read again; what moves is asked at each square.

use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::surfaces::{ObstacleBody, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// The body a plan is read for: a circle of a radius, stepping so high, so tall, ducking under
/// what stands so high over its feet.
#[derive(Clone, Copy, Debug)]
pub struct PlanBody {
    pub radius: f64,
    pub step: f64,
    pub body_height: f64,
    pub crawl_height: f64,
}

/// The plain squares of one deck, of one side; see the module. A square is known by its column
/// and row over the whole ship plane: its middle is ((column + 0.5) * side, (row + 0.5) * side).
pub struct FloorPlan {
    side: f64,
    /// The column and row of its first square, and how many squares wide and deep it is.
    column: i32,
    row: i32,
    width: i32,
    depth: i32,
    /// Per square, row after row, a bit: 1 where plain.
    plain: Vec<u64>,
}

impl FloorPlan {
    /// How far past what could hold a body a plan takes it to reach, in metres: well over what rounding moves a sum of the layout's numbers by, well under a square.
    pub const SLACK: f64 = 0.000001;

    /// The parts of a metre a square's side must be a whole number of for a grid's middles to be a plan's (Lattice).
    pub const FINEST: f64 = 1024.0;

    /// How far from the ship plane's origin a grid may reach for its squares to be read off a plan, in metres: a whole number of FINEST's parts under twice this is a 32-bit float, to the bit.
    pub const REACH: f64 = 4096.0;

    /// The plan of a deck of hers (a platform, by its surface number) over squares of a side, for
    /// a body: every square its area holds, less those anything else of hers may reach, whatever
    /// of her still stands — a deck or railing gone, a funnel down, only ever holds less.
    pub fn new(deck: &Surfaces, platform: i32, side: f64, body: &PlanBody) -> FloorPlan {
        let area = deck.areas[platform as usize];
        let end = area.end();
        let column = SimMath::floor_to_int(area.position.x / side) - 1;
        let row = SimMath::floor_to_int(area.position.y / side) - 1;
        let width = SimMath::floor_to_int(end.x / side) + 2 - column;
        let depth = SimMath::floor_to_int(end.y / side) + 2 - row;
        let mut plan = FloorPlan {
            side,
            column,
            row,
            width,
            depth,
            plain: vec![0; (width as usize * depth as usize).div_ceil(64)],
        };

        // Every square whose middle the deck's area holds, as Under() tells it.
        let columns = plan.within(column, width, area.position.x, end.x);
        let rows = plan.within(row, depth, area.position.y, end.y);
        for at in rows.0..=rows.1 {
            plan.fill(at, columns.0, columns.1, true);
        }

        let floor = deck.platforms[platform as usize].height;
        let reach_up = floor + body.step;
        let head = floor + body.body_height;
        let near = (body.step * 2.0) + Self::SLACK;
        let out = body.radius + Self::SLACK;
        let mut seen = vec![false; deck.first_lid as usize];
        seen[platform as usize] = true;
        let mut other = |surface: i32| {
            if std::mem::replace(&mut seen[surface as usize], true) {
                return false;
            }

            let (shape, round) = Self::shape(deck, surface);
            let (low, high) = Self::heights(deck, surface);
            let bottom = deck.bottoms[surface as usize];
            if reach_up < high + Self::SLACK && head > bottom - Self::SLACK {
                // It may hold a body its radius off: an edge too high, a blocker.
                plan.wipe(shape, round + out);
            } else if low <= floor + near
                && high >= floor - near
                && !(surface >= deck.first_top && high <= floor)
            {
                // A body over it may stand on it, not on the deck: but never on a blocker's top
                // no higher than the deck, which Under() takes first of the two.
                plan.wipe(shape, round + Self::SLACK);
            }

            false
        };
        deck.grid.any_near(
            area.grow(out + Self::SLACK),
            f64::NEG_INFINITY,
            f64::INFINITY,
            &mut other,
        );
        for &index in &deck.platform_rails[platform as usize] {
            let railing = &deck.railings[index as usize];
            plan.wipe(Rect2::new(railing.from, Vec2::ZERO).expand(railing.to), out);
        }

        // A door's leaf reaches a body no further than its doorway's line, on whatever deck.
        let doors = deck.doors.borrow();
        for door in 0..doors.count() {
            plan.wipe(doors.doorway(door), out);
        }

        plan
    }

    /// Whether the square at a column and row of the ship plane is plain: a body of the plan's
    /// with its feet at its middle, within a step of the deck, stands on the deck or a crate's
    /// lid over it, and no deck, blocker, railing or door's leaf of hers holds it back there.
    pub fn plain(&self, column: i32, row: i32) -> bool {
        let x = column - self.column;
        let z = row - self.row;
        if x < 0 || z < 0 || x >= self.width || z >= self.depth {
            return false;
        }

        let at = (z as usize * self.width as usize) + x as usize;
        (self.plain[at >> 6] >> (at & 63)) & 1 == 1
    }

    /// The middle of a column, or a row, of squares of a side.
    pub fn middle(at: i32, side: f64) -> f64 {
        (at as f64 + 0.5) * side
    }

    /// The column and row of the first square of a grid of squares of a side from an origin, so
    /// many wide and deep, when every middle of it as Godot's 32-bit vectors work it is Middle's
    /// to the bit; None when one may not be (`a_grid_on_the_lattice_has_its_middles_to_the_bit`).
    pub fn lattice(origin: Vec2, side: f64, width: i32, height: i32) -> Option<(i32, i32)> {
        let parts = side * Self::FINEST;
        let column = SimMath::floor(origin.x / side);
        let row = SimMath::floor(origin.y / side);
        if parts != SimMath::floor(parts) || column * side != origin.x || row * side != origin.y {
            return None;
        }

        let across = width as f64 * side;
        let down = height as f64 * side;
        let near = SimMath::abs(origin.x) < Self::REACH
            && SimMath::abs(origin.x + across) < Self::REACH
            && SimMath::abs(origin.y) < Self::REACH
            && SimMath::abs(origin.y + down) < Self::REACH;
        if !near {
            return None;
        }

        Some((column as i32, row as i32))
    }

    /// A surface of hers as a wipe takes it: a rectangle and how far round it reaches of itself — a round blocker its middle and its radius.
    fn shape(deck: &Surfaces, surface: i32) -> (Rect2, f64) {
        if surface >= deck.first_top {
            let blocker = deck.blocker_ref(surface);
            if blocker.shape != crate::ship_blocker::BlockerShape::Box {
                return (Rect2::new(blocker.centre, Vec2::ZERO), blocker.radius);
            }
        }

        (deck.areas[surface as usize], 0.0)
    }

    /// The lowest and the highest a surface of hers may stand under a body, whatever has come down: a deck at its height, a stair between its ends, a blocker's top between its bottom and its top (a funnel fallen stands to its foot).
    fn heights(deck: &Surfaces, surface: i32) -> (f64, f64) {
        if surface >= deck.first_top {
            let blocker = deck.blocker_ref(surface);
            return (blocker.bottom, blocker.top);
        }

        if surface >= deck.first_ramp {
            let ramp = &deck.ramps[(surface - deck.first_ramp) as usize];
            return (
                SimMath::min(ramp.start_height, ramp.end_height),
                SimMath::max(ramp.start_height, ramp.end_height),
            );
        }

        let height = deck.platforms[surface as usize].height;
        (height, height)
    }

    /// The first and last of so many columns (or rows) from a first whose middles lie from a low to a high, both counted in: none (the first past the last) when none does.
    fn within(&self, first: i32, count: i32, low: f64, high: f64) -> (i32, i32) {
        let side = self.side;
        let last = first + count - 1;
        let mut from = SimMath::floor_to_int(SimMath::clamp(
            (low / side) - 1.5,
            (first - 1) as f64,
            (last + 1) as f64,
        ));
        let mut to = SimMath::floor_to_int(SimMath::clamp(
            (high / side) + 0.5,
            (first - 1) as f64,
            (last + 1) as f64,
        ));
        from = SimMath::max_i32(from, first);
        to = SimMath::min_i32(to, last);
        while from <= to && Self::middle(from, side) < low {
            from += 1;
        }

        while to >= from && Self::middle(to, side) > high {
            to -= 1;
        }

        (from, to)
    }

    /// Takes every square whose middle lies within a reach of a rectangle as not plain: round its corners, a reach off them.
    fn wipe(&mut self, rect: Rect2, reach: f64) {
        let end = rect.end();
        let rows = self.within(self.row, self.depth, rect.position.y - reach, end.y + reach);
        for row in rows.0..=rows.1 {
            let z = Self::middle(row, self.side);
            let off = SimMath::max(SimMath::max(rect.position.y - z, z - end.y), 0.0);
            let across =
                SimMath::sqrt(SimMath::max((reach * reach) - (off * off), 0.0)) + Self::SLACK;
            let columns = self.within(
                self.column,
                self.width,
                rect.position.x - across,
                end.x + across,
            );
            self.fill(row, columns.0, columns.1, false);
        }
    }

    /// Marks a row's squares from a column to another, both counted in, plain or not.
    fn fill(&mut self, row: i32, from: i32, to: i32, plain: bool) {
        if from > to {
            return;
        }

        let start =
            ((row - self.row) as usize * self.width as usize) + (from - self.column) as usize;
        let end = start + (to - from) as usize;
        let (first, last) = (start >> 6, end >> 6);
        for (word, squares) in self.plain[first..=last].iter_mut().enumerate() {
            let low = if word == 0 { start & 63 } else { 0 };
            let high = if word == last - first { end & 63 } else { 63 };
            let bits = (u64::MAX >> (63 - high)) & (u64::MAX << low);
            if plain {
                *squares |= bits;
            } else {
                *squares &= !bits;
            }
        }
    }
}

/// A bot's plans of her decks, each read the first time a search asks a square of it, over the
/// squares of one side and of another (BotFloorWay's Cell and Finer); and the decks its last
/// squares stood on, where the next is looked for first.
pub struct FloorPlans {
    body: PlanBody,
    plans: [Vec<Option<FloorPlan>>; 2],
    on: [i32; Self::DECKS],
    /// Whether a door's leaf stands further out than its doorway, as no sinking has one: then her leaves are asked at every square (Begin).
    leaves_out: bool,
    /// The crates near the square asked of, kept for the room.
    crates: Vec<i32>,
}

impl FloorPlans {
    /// How many of her decks, the last its squares stood on, a square is looked for on the plans of before Surfaces is asked: a deck is laid of several platforms side by side, and a search goes from one to the next and back.
    pub const DECKS: usize = 8;

    pub fn new(body: PlanBody) -> Self {
        FloorPlans {
            body,
            plans: [Vec::new(), Vec::new()],
            on: [Surfaces::NONE; Self::DECKS],
            leaves_out: false,
            crates: Vec::new(),
        }
    }

    /// Before a search's squares are asked: how her doors stand, once for them all.
    pub fn begin(&mut self, deck: &Surfaces) {
        let doors = deck.doors.borrow();
        let out = |shut: &f64| shut.is_nan() || *shut > 1.0;
        self.leaves_out = doors.shut_all().iter().any(out);
    }

    /// Whether a body could stand with its feet at a height at the middle of a square — of a
    /// side, Finer's or not, at a column and row of the ship plane — as BotFloorWay's Stands
    /// tells it of Surfaces; None where no plan has the square plain, and Surfaces must be asked.
    pub fn stands(
        &mut self,
        deck: &Surfaces,
        fine: bool,
        side: f64,
        (column, row): (i32, i32),
        feet: f64,
    ) -> Option<bool> {
        let body = self.body;
        let on = self.deck_under(deck, fine, side, (column, row), feet);
        if on == Surfaces::NONE {
            return None;
        }

        // On that deck and no other of hers, held by nothing of hers that stays: only a crate
        // may stand under it or hold it, a funnel lying down, a leaf out of its doorway.
        let top = deck.tops[on as usize];
        let at = Vec3::new(
            FloorPlan::middle(column, side),
            top,
            FloorPlan::middle(row, side),
        );
        deck.stands
            .near_into(&mut self.crates, at.x, at.z, body.radius, Surfaces::NONE);
        if self.crates.is_empty() && !self.leaves_out {
            let point = Vec2::new(at.x, at.z);
            let held =
                deck.fallen
                    .holds(point, top + body.step, top + body.body_height, body.radius);
            return Some(!held);
        }

        let probe = Vec3::new(at.x, feet, at.z);
        if deck.or_lid(probe, body.step, Surfaces::NONE, on, top) != on {
            return None;
        }

        Some(!deck.any_moved_obstacle(&ObstacleBody {
            ship_point: at,
            radius: body.radius,
            body_height: body.body_height,
            step: body.step,
            except_prop: Surfaces::NONE,
            crawl_height: body.crawl_height,
            crawl_reach: -1.0,
            there: false,
        }))
    }

    /// A surface Surfaces said a square stands on: a deck of hers is where the next squares are looked for first.
    pub fn stood_on(&mut self, deck: &Surfaces, surface: i32) {
        if surface >= 0 && surface < deck.platform_count() && !self.on.contains(&surface) {
            self.on.copy_within(0..Self::DECKS - 1, 1);
            self.on[0] = surface;
        }
    }

    /// The deck of the last stood on that still stands, within a step of the feet, whose plan has the square plain, or None: at most one does, for a plain square's deck is the only surface of hers near its height there.
    fn deck_under(
        &mut self,
        deck: &Surfaces,
        fine: bool,
        side: f64,
        (column, row): (i32, i32),
        feet: f64,
    ) -> i32 {
        for place in 0..Self::DECKS {
            let on = self.on[place];
            if on == Surfaces::NONE {
                break;
            }

            if deck.gone[on as usize] == 1
                || SimMath::abs(deck.tops[on as usize] - feet) > self.body.step
                || !self.plan(deck, on, fine, side).plain(column, row)
            {
                continue;
            }

            self.on.copy_within(0..place, 1);
            self.on[0] = on;
            return on;
        }

        Surfaces::NONE
    }

    /// The plan of a deck of hers over squares of a side, read the first time it is asked for.
    fn plan(&mut self, deck: &Surfaces, platform: i32, fine: bool, side: f64) -> &FloorPlan {
        let plans = &mut self.plans[usize::from(fine)];
        if plans.len() <= platform as usize {
            plans.resize_with(deck.platform_count() as usize, || None);
        }

        let body = self.body;
        plans[platform as usize].get_or_insert_with(|| FloorPlan::new(deck, platform, side, &body))
    }
}
