//! Her decks' floors read once for BotFloorWay's searches (ADR 0082): her layout never changes.

use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::surfaces::{ObstacleBody, Surfaces};
use crate::vec2::Vec2;
use crate::vec3::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct PlanBody {
    pub radius: f64,
    pub step: f64,
    pub body_height: f64,
    pub crawl_height: f64,
}

/// A square's middle is ((column + 0.5) * side, (row + 0.5) * side) over the ship plane.
pub struct FloorPlan {
    side: f64,
    column: i32,
    row: i32,
    width: i32,
    depth: i32,
    /// A bit per square, row after row: 1 where plain.
    plain: Vec<u64>,
}

impl FloorPlan {
    /// Metres: well over what rounding moves the layout's sums by, well under a square.
    pub const SLACK: f64 = 0.000001;

    /// A square's side must be a whole number of these parts of a metre (Lattice).
    pub const FINEST: f64 = 1024.0;

    /// Metres: under twice this, a whole number of FINEST's parts is a 32-bit float to the bit.
    pub const REACH: f64 = 4096.0;

    /// A deck or railing gone, a funnel down, only ever holds less: the plan stays true.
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
                // Stood on instead, unless a blocker's top no higher: Under() takes the deck then.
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

    /// Plain: a body's feet at its middle stand on the deck or a lid, held by nothing of hers.
    pub fn plain(&self, column: i32, row: i32) -> bool {
        let x = column - self.column;
        let z = row - self.row;
        if x < 0 || z < 0 || x >= self.width || z >= self.depth {
            return false;
        }

        let at = (z as usize * self.width as usize) + x as usize;
        (self.plain[at >> 6] >> (at & 63)) & 1 == 1
    }

    pub fn middle(at: i32, side: f64) -> f64 {
        (at as f64 + 0.5) * side
    }

    /// None unless every middle, in Godot's 32-bit vectors, is Middle's to the bit.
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

    /// A round blocker as its middle and its radius.
    fn shape(deck: &Surfaces, surface: i32) -> (Rect2, f64) {
        if surface >= deck.first_top {
            let blocker = deck.blocker_ref(surface);
            if blocker.shape != crate::ship_blocker::BlockerShape::Box {
                return (Rect2::new(blocker.centre, Vec2::ZERO), blocker.radius);
            }
        }

        (deck.areas[surface as usize], 0.0)
    }

    /// Whatever has come down: a stair between its ends, a funnel fallen down to its foot.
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

    /// Both counted in; the first past the last when no middle lies within.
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

    /// Squares within a reach of the rectangle, its corners rounded, become not plain.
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

    /// Both ends counted in.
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

/// Plans read when first asked, at Cell's side and Finer's; the decks last stood on tried first.
pub struct FloorPlans {
    body: PlanBody,
    plans: [Vec<Option<FloorPlan>>; 2],
    on: [i32; Self::DECKS],
    /// A leaf further out than its doorway (no sinking has one): leaves asked at every square.
    leaves_out: bool,
    crates: Vec<i32>,
}

impl FloorPlans {
    /// A deck is laid of several platforms side by side, and a search goes back and forth.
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

    pub fn begin(&mut self, deck: &Surfaces) {
        let doors = deck.doors.borrow();
        let out = |shut: &f64| shut.is_nan() || *shut > 1.0;
        self.leaves_out = doors.shut_all().iter().any(out);
    }

    /// As BotFloorWay's Stands tells it of Surfaces; None where Surfaces must be asked.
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

        // Held by nothing of hers that stays: only a crate, a fallen funnel or a leaf out may.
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

    pub fn stood_on(&mut self, deck: &Surfaces, surface: i32) {
        if surface >= 0 && surface < deck.platform_count() && !self.on.contains(&surface) {
            self.on.copy_within(0..Self::DECKS - 1, 1);
            self.on[0] = surface;
        }
    }

    /// At most one: a plain square's deck is the only surface of hers near its height there.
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

    fn plan(&mut self, deck: &Surfaces, platform: i32, fine: bool, side: f64) -> &FloorPlan {
        let plans = &mut self.plans[usize::from(fine)];
        if plans.len() <= platform as usize {
            plans.resize_with(deck.platform_count() as usize, || None);
        }

        let body = self.body;
        plans[platform as usize].get_or_insert_with(|| FloorPlan::new(deck, platform, side, &body))
    }
}
