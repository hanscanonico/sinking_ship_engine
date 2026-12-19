//! A bot's way over the floor: straight while Look holds, else over a grid of Cell squares.

use crate::ai::floor_plan::{FloorPlan, FloorPlans, PlanBody};
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::surfaces::ObstacleBody;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::f64::consts::FRAC_1_SQRT_2;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Look<'a> {
    deck: &'a Surfaces,
    from: Vec3,
    surface: i32,
    leg: Option<&'a walk_graph::Portal>,
    to: Vec3,
    heads: Vec3,
    keep: &'a [i32],
}

/// Beyond Narrow a search walks to the settled square nearest the end, then looks again.
pub struct BotFloorWay {
    walk_graph: Shared<WalkGraph>,
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
    snug: f64,
    lean: f64,
    every: i32,
    /// Ticks to its next look; Vec3.Inf walks at the point its route gives.
    wait: i32,
    aim: Vec3,
    /// The way round found last; its leg is None for the target in its own zone.
    way: Vec<Vec3>,
    way_leg: Option<walk_graph::Portal>,
    finds: i32,
    way_to: Vec3,
    short: bool,
    /// RoundAbout since its last search: it looks for a way though a walk straight holds.
    asked: bool,
    /// Cell's found none from beyond Narrow: it looks again only within Narrow (#567).
    beyond: bool,
    /// In a lane no square fits (ADR 0225): it makes for the nearest that a body stands on.
    pinched: bool,
    settled: i32,
    /// Kept across searches so none allocates; a square's data counts only under its mark (Fresh).
    marks: Vec<i32>,
    stands: Vec<u8>,
    cost: Vec<f64>,
    came: Vec<i32>,
    done: Vec<u8>,
    off: Vec<f64>,
    search: i32,
    open: Open,
    /// Asked of a square first (ADR 0082).
    plans: FloorPlans,
}

/// Keys are a weight's bits over its square: a weight is never negative, so its bits order as it.
#[derive(Default)]
struct Open {
    heap: Vec<u128>,
}

impl Open {
    fn is_empty(&self) -> bool {
        self.heap.is_empty()
    }

    fn clear(&mut self) {
        self.heap.clear();
    }

    fn push(&mut self, weight: f64, square: i32) {
        debug_assert!(weight.is_sign_positive() && !weight.is_nan() && square >= 0);
        let key = (u128::from(weight.to_bits()) << 32) | square as u128;
        let mut at = self.heap.len();
        self.heap.push(key);
        while at > 0 {
            let parent = (at - 1) >> 1;
            if self.heap[parent] < key {
                break;
            }

            self.heap[at] = self.heap[parent];
            at = parent;
        }

        self.heap[at] = key;
    }

    fn pop(&mut self) -> i32 {
        let top = self.heap[0] as u32 as i32;
        let moved = self.heap.pop().expect("a search pops only what it pushed");
        let last = self.heap.len();
        if last == 0 {
            return top;
        }

        let heap = &mut self.heap;
        let mut at = 0;
        loop {
            let mut child = (at * 2) + 1;
            if child >= last {
                break;
            }

            if child + 1 < last {
                child += usize::from(heap[child + 1] < heap[child]);
            }

            if moved < heap[child] {
                break;
            }

            heap[at] = heap[child];
            at = child;
        }

        heap[at] = moved;
        top
    }
}

/// Its plan column and row are set where its squares are the plans' (FloorPlan.Lattice).
#[derive(Clone, Copy)]
struct Grid {
    origin: Vec2,
    width: i32,
    height: i32,
    side: f64,
    fine: bool,
    lattice: Option<(i32, i32)>,
}

impl Grid {
    /// As Godot's 32-bit vectors hold it; on the lattice, the plan's own, to the bit.
    fn middle(&self, cell: i32) -> Vec2 {
        let x = cell % self.width;
        let z = cell / self.width;
        if let Some((column, row)) = self.lattice {
            return Vec2::new(
                FloorPlan::middle(column + x, self.side),
                FloorPlan::middle(row + z, self.side),
            );
        }

        self.held_middle(x, z)
    }

    /// Each sum and product rounded to a 32-bit float, as Godot works it.
    fn held_middle(&self, x: i32, z: i32) -> Vec2 {
        let at = Vec2::new(x as f64, z as f64);
        (self.origin + ((at + Vec2::new(0.5, 0.5)) * self.side).held()).held()
    }

    fn cell_of(&self, point: Vec2) -> i32 {
        let at = ((point - self.origin).held() / self.side).held().floor();
        (at.y as i32 * self.width) + at.x as i32
    }
}

impl BotFloorWay {
    /// Metres.
    pub const CELL: f64 = 0.25;

    /// How far along a walk straight the bot looks before it trusts it, in metres.
    pub const LOOK: f64 = 2.0;

    /// How far round the box of the bot and the portal a way is looked for, in metres.
    pub const MARGIN: f64 = 6.0;

    pub const MOST: i32 = 4096;

    /// Of Cell, where it found none: the #360 rule's 0.9 m doorway leaves a lane narrower than Cell.
    pub const FINER: f64 = 0.5;

    const EIGHT_WAYS: [(f64, f64); 8] = [
        (1.0, 0.0),
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (0.0, 1.0),
        (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (-1.0, 0.0),
        (-FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
        (0.0, -1.0),
        (FRAC_1_SQRT_2, -FRAC_1_SQRT_2),
    ];

    const LEAP_WAYS: i32 = 16;

    /// Body's radii a wedged bot's jump may land off, the nearest first.
    const LEAP_REACH: [f64; 3] = [2.0, 2.5, 3.0];

    /// Of a jump's height, what a body surely clears on its way: a bath, a bench, a berth.
    const CLEARS: f64 = 0.7;

    /// How far round a bot in a lane no square fits looks for one a body stands on, in metres.
    pub const OUT: f64 = 3.0;

    /// Finer only this near the end: on a far one's floor it settles too many squares to find it.
    pub const NARROW: f64 = Self::MARGIN;

    /// Further off its way, it looks again; the target moved this far off its end, likewise.
    pub const NEAR: f64 = 1.0;

    /// Of a body's radius, what a square holds: a doorway a body's width still lets one through.
    pub const SNUG: f64 = 0.95;

    /// Of a body's radius, a walk straight's: a doorway's jamb it lines up on blocks no walk.
    pub const LEAN: f64 = 0.5;

    /// The most ways it looks for along one leg once off the last it found.
    pub const FINDS: i32 = 4;

    /// Across, down, and which two of the four squares beside it (over, before, after, under).
    const WAYS: [(i32, i32, usize, usize); 8] = [
        (-1, -1, 0, 1),
        (0, -1, 0, 0),
        (1, -1, 0, 2),
        (-1, 0, 1, 1),
        (1, 0, 2, 2),
        (-1, 1, 3, 1),
        (0, 1, 3, 3),
        (1, 1, 3, 2),
    ];

    /// More than the square and a half Ends asks of, for the rounding.
    const AROUND: i32 = 3;

    /// Squares ahead it tries to walk straight to, furthest first.
    pub const AHEAD: &'static [i32] = &[12, 8, 4, 2, 1];

    pub fn new(walk_graph: Shared<WalkGraph>, rules: Arc<BrawlRules>, think_period: i32) -> Self {
        let surfaces = walk_graph.borrow().surfaces();
        let snug = rules.body_radius * Self::SNUG;
        let lean = rules.body_radius * Self::LEAN;
        let plans = FloorPlans::new(PlanBody {
            radius: snug,
            step: rules.step_height,
            body_height: rules.body_height,
            crawl_height: rules.crawl_height,
        });
        BotFloorWay {
            walk_graph,
            surfaces,
            rules,
            snug,
            lean,
            every: think_period,
            wait: 0,
            aim: Vec3::INF,
            way: Vec::new(),
            way_leg: None,
            finds: Self::FINDS,
            way_to: Vec3::INF,
            short: false,
            asked: false,
            beyond: false,
            pinched: false,
            settled: 0,
            marks: Vec::new(),
            stands: Vec::new(),
            cost: Vec::new(),
            came: Vec::new(),
            done: Vec::new(),
            off: Vec::new(),
            search: 0,
            open: Open::default(),
            plans,
        }
    }

    pub fn settled(&self) -> i32 {
        self.settled
    }

    /// Whether its next Toward() looks afresh: what may search the floor's squares.
    pub fn looks_next(&self) -> bool {
        self.wait <= 0
    }

    /// `to` while a walk straight holds, off its feet or on the leg's stair; else along the way.
    pub fn toward(
        &mut self,
        from: Vec3,
        surface: i32,
        leg: Option<&walk_graph::Portal>,
        to: Vec3,
    ) -> Vec3 {
        if surface == Surfaces::NONE {
            return to;
        }

        if !Self::same_leg(self.way_leg.as_ref(), leg) {
            self.way.clear();
            self.way_leg = leg.cloned();
            self.finds = Self::FINDS;
            self.beyond = false;
            self.pinched = false;
            self.asked = false;
            self.wait = 0;
        } else if leg.is_none() && !self.way.is_empty() && Self::flat(self.way_to, to) > Self::NEAR
        {
            // Its target has moved on from where the way round to it ends.
            self.way.clear();
            self.wait = 0;
        }

        let surfaces = self.surfaces.clone();
        let deck = surfaces.borrow();
        if let Some(leg) = leg {
            if leg.ramp != WalkGraph::NONE && surface == deck.ramp_surface(leg.ramp) {
                self.wait = 0;
                return to;
            }
        }

        if self.wait > 0 {
            self.wait -= 1;
            return if self.aim == Vec3::INF { to } else { self.aim };
        }

        self.wait = self.every - 1;
        self.aim = self.look_for(&deck, from, surface, leg, to);
        if self.aim == Vec3::INF {
            to
        } else {
            self.aim
        }
    }

    /// No step a body's radius long, any of eight ways, leaves a body standing (ADR 0252).
    pub fn hemmed(&self, from: Vec3, surface: i32) -> bool {
        if surface == Surfaces::NONE {
            return false;
        }

        let surfaces = self.surfaces.clone();
        let deck = surfaces.borrow();
        let reach = self.rules.body_radius;
        Self::EIGHT_WAYS.iter().all(|&(x, z)| {
            let at = Vec3::new(from.x + x * reach, from.y, from.z + z * reach);
            let under = deck.under(at, self.rules.step_height, Surfaces::NONE);
            !self.stands(&deck, at, under, &[surface], self.snug)
        })
    }

    /// The ways a jump lands a body standing, over what it clears: nearest first, then nearest `own`.
    pub fn leap_ways(&self, from: Vec3, surface: i32, own: Vec2) -> Vec<Vec2> {
        let surfaces = self.surfaces.clone();
        let deck = surfaces.borrow();
        let radius = self.rules.body_radius;
        let mut found: Vec<(f64, f64, Vec2)> = Vec::new();
        for turn in 0..Self::LEAP_WAYS {
            let angle = SimMath::PI * 2.0 * turn as f64 / Self::LEAP_WAYS as f64;
            let way = Vec2::new(1.0, 0.0).rotated(angle);
            for reach in Self::LEAP_REACH {
                let off = way * (reach * radius);
                let to = Vec3::new(from.x + off.x, from.y, from.z + off.y);
                if self.leaps_to(&deck, from, to, surface) {
                    found.push((reach, -way.dot(own), way));
                    break;
                }
            }
        }

        found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        found.into_iter().map(|(_, _, way)| way).collect()
    }

    /// A body stands at `to`, and nothing a jump does not clear lies on the line there.
    fn leaps_to(&self, deck: &Surfaces, from: Vec3, to: Vec3, surface: i32) -> bool {
        let keep = [surface];
        let step = self.rules.step_height;
        let under = deck.under(to, step, Surfaces::NONE);
        if !self.stands(deck, to, under, &keep, self.snug) {
            return false;
        }

        let clears = self.rules.jump_height * Self::CLEARS;
        let flat = Vec2::new(to.x - from.x, to.z - from.z);
        let steps = SimMath::ceil_to_int(flat.length() / self.lean);
        (1..steps).all(|index| {
            let off = flat * (index as f64 / steps as f64);
            let at = Vec3::new(from.x + off.x, from.y, from.z + off.y);
            let under = deck.under(at, step, Surfaces::NONE);
            self.stands_over(deck, at, under, &keep, self.lean, clears)
        })
    }

    /// No headway (BotBrain): its next look searches afresh, though a walk straight holds.
    pub fn round_about(&mut self) {
        self.asked = true;
        self.beyond = false;
        self.finds = SimMath::max_i32(self.finds, 1);
        self.way.clear();
        self.wait = 0;
    }

    /// Within Near of its way round: through whatever zones, it is still on its leg.
    pub fn holds(&self, leg: Option<&walk_graph::Portal>, from: Vec3) -> bool {
        leg.is_some() && Self::same_leg(self.way_leg.as_ref(), leg) && self.nearest(from) != -1
    }

    /// The C#'s ReferenceEquals of two legs.
    fn same_leg(one: Option<&walk_graph::Portal>, other: Option<&walk_graph::Portal>) -> bool {
        match (one, other) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.from_zone == b.from_zone
                    && a.to_zone == b.to_zone
                    && a.entry == b.entry
                    && a.exit == b.exit
                    && a.along == b.along
                    && a.half_width == b.half_width
                    && a.ramp == b.ramp
            }
            _ => false,
        }
    }

    /// Vec3.Inf to walk at `to`; none found ends the leg's looks, unless off floor or beyond Narrow.
    fn look_for(
        &mut self,
        deck: &Surfaces,
        from: Vec3,
        surface: i32,
        leg: Option<&walk_graph::Portal>,
        to: Vec3,
    ) -> Vec3 {
        let mut keep = vec![surface];
        if let Some(leg) = leg {
            if leg.ramp != WalkGraph::NONE {
                keep.push(deck.ramp_surface(leg.ramp));
            }
        }

        let heads = self.heads(from, leg, to);
        let mut near = self.nearest(from);
        if near != -1 && self.short && Self::flat(from, self.way[self.way.len() - 1]) <= Self::NEAR
        {
            near = -1;
            self.finds = Self::FINDS;
        }

        if near == -1 {
            self.way.clear();
            let look = Look {
                deck,
                from,
                surface,
                leg,
                to,
                heads,
                keep: &keep,
            };
            if !self.seek(&look) {
                let out = if self.pinched {
                    self.way_out(deck, from, &keep)
                } else {
                    None
                };
                return out.unwrap_or(Vec3::INF);
            }

            near = 0;
        }

        let last = self.way.len() as i32 - 1;
        for &ahead in Self::AHEAD {
            let at = SimMath::min_i32(near + ahead, last);
            if self.walks(deck, from, self.way[at as usize], &keep, f64::INFINITY) {
                if at == last && !self.short && self.holds_straight(deck, from, to, heads, &keep) {
                    return Vec3::INF;
                }

                return self.way[at as usize];
            }
        }

        self.way[SimMath::min_i32(near + 1, last) as usize]
    }

    /// Whether it found a way round, kept in `way`.
    fn seek(&mut self, look: &Look<'_>) -> bool {
        let Look {
            deck,
            from,
            surface,
            leg,
            to,
            heads,
            keep,
        } = *look;
        if self.pinched {
            // From such a lane a search settles one square: it is asked again at every look.
            self.finds = Self::FINDS;
            self.beyond = false;
        }

        if self.finds == 0 {
            return false;
        }

        let end = match leg {
            None => to,
            Some(leg) => leg.entry,
        };
        let narrow = Self::flat(from, end) <= Self::NARROW;
        if self.holds_straight(deck, from, to, heads, keep)
            && (narrow || !(self.asked || self.leaves(deck, from, surface, leg, heads)))
        {
            self.pinched = false;
            return false;
        }

        if self.beyond && !narrow {
            return false;
        }

        self.asked = false;
        self.way = self.toward_end(look, end, false, narrow);
        if self.way.is_empty() {
            // A far end's doorway lane too: the Titanic's 0.94 m doorways aft of C deck promenade.
            self.way = self.toward_end(look, end, true, narrow);
        }

        self.way_to = end;
        // Its own square settled and no other: none beside it holds a body.
        self.pinched = self.way.is_empty() && self.settled == 1;
        self.short = !self.way.is_empty() && self.way[self.way.len() - 1] != end;
        let ends = self.way.is_empty() && self.stands(deck, from, surface, keep, self.snug);
        if ends && !narrow {
            // A doorway's lane may fall between Cell's squares: Finer's decide, within Narrow.
            self.beyond = true;
        } else {
            self.finds = if ends { 0 } else { self.finds - 1 };
        }

        !self.way.is_empty()
    }

    /// The nearest square a body stands on that a walk straight reaches, within Out.
    fn way_out(&self, deck: &Surfaces, from: Vec3, keep: &[i32]) -> Option<Vec3> {
        let side = Self::CELL;
        let reach = SimMath::ceil_to_int(Self::OUT / side);
        let x0 = SimMath::round_half_away(from.x / side);
        let z0 = SimMath::round_half_away(from.z / side);
        let mut best: Option<(f64, Vec3)> = None;
        for dz in -reach..reach + 1 {
            for dx in -reach..reach + 1 {
                let point = Vec3::new((x0 + dx as f64) * side, from.y, (z0 + dz as f64) * side);
                let off = Self::flat(from, point);
                // A square at its feet is no way out: on a pedestal it would stand there for good.
                let apart = off >= side * 2.0 && off <= Self::OUT;
                if !apart || best.is_some_and(|(least, _)| off >= least) {
                    continue;
                }

                if self.open_floor(deck, point, side, keep)
                    && self.walks(deck, from, point, keep, f64::INFINITY)
                {
                    best = Some((off, point));
                }
            }
        }

        best.map(|(_, point)| point)
    }

    /// A square a body stands on with two beside it: a search from it has somewhere to go.
    fn open_floor(&self, deck: &Surfaces, point: Vec3, side: f64, keep: &[i32]) -> bool {
        let holds = |at: Vec3| {
            let surface = deck.under(at, self.rules.step_height, Surfaces::NONE);
            self.stands(deck, at, surface, keep, self.snug)
        };
        if !holds(point) {
            return false;
        }

        let beside = [(side, 0.0), (-side, 0.0), (0.0, side), (0.0, -side)];
        let mut held = 0;
        for (dx, dz) in beside {
            if holds(Vec3::new(point.x + dx, point.y, point.z + dz)) {
                held += 1;
            }
        }

        held >= 2
    }

    /// Never onto a stair not of keep (Strays): up or down it leads where the route comes back.
    fn holds_straight(
        &self,
        deck: &Surfaces,
        from: Vec3,
        to: Vec3,
        heads: Vec3,
        keep: &[i32],
    ) -> bool {
        if !self.walks(deck, from, to, keep, Self::LOOK) {
            return false;
        }

        heads == to || !self.strays(deck, from, heads, keep, Self::LOOK)
    }

    /// Beyond Narrow, only as much as the search found and the bot's zone holds (InItsZone).
    fn toward_end(&mut self, look: &Look<'_>, end: Vec3, fine: bool, narrow: bool) -> Vec<Vec3> {
        let Look {
            deck,
            from,
            surface,
            keep,
            ..
        } = *look;
        let short_by = if narrow { 0.0 } else { Self::LOOK };
        let mut way = self.find_on(deck, from, end, keep, fine, short_by);
        if !way.is_empty() && way[way.len() - 1] != end {
            way = self.in_its_zone(deck, way, from, surface, end);
        }

        way
    }

    /// Into another zone than the leg leads into, within Look: from there its route is another.
    fn leaves(
        &self,
        deck: &Surfaces,
        from: Vec3,
        surface: i32,
        leg: Option<&walk_graph::Portal>,
        heads: Vec3,
    ) -> bool {
        let graph = self.walk_graph.borrow();
        let zone = graph.zone_at(from, surface);
        if zone == WalkGraph::NONE {
            return false;
        }

        let flat = Vec2::new(heads.x - from.x, heads.z - from.z);
        let length = SimMath::min(flat.length(), Self::LOOK);
        let steps = SimMath::ceil_to_int(length / (self.lean * 2.0));
        let mut feet = from.y;
        for index in 1..steps + 1 {
            let at = Vec2::new(from.x, from.z)
                + (flat.normalized() * (length * index as f64 / steps as f64));
            let point = Vec3::new(at.x, feet, at.y);
            let on = deck.under(point, self.rules.step_height, Surfaces::NONE);
            if on == Surfaces::NONE {
                return false;
            }

            feet = deck.height_at(on, point);
            let into = graph.zone_at(Vec3::new(at.x, feet, at.y), on);
            if into != zone && into != WalkGraph::NONE && leg.is_none_or(|leg| into != leg.to_zone)
            {
                return true;
            }
        }

        false
    }

    /// None of it once what lies in its zone leaves it less than Look nearer the end.
    fn in_its_zone(
        &self,
        deck: &Surfaces,
        way: Vec<Vec3>,
        from: Vec3,
        surface: i32,
        end: Vec3,
    ) -> Vec<Vec3> {
        let graph = self.walk_graph.borrow();
        let zone = graph.zone_at(from, surface);
        let mut kept = Vec::new();
        for point in way {
            let on = deck.under(point, self.rules.step_height, Surfaces::NONE);
            if graph.zone_at(point, on) != zone {
                break;
            }

            kept.push(point);
        }

        if kept.is_empty()
            || Self::flat(kept[kept.len() - 1], end) > Self::flat(from, end) - Self::LOOK
        {
            kept.clear();
        }

        kept
    }

    /// In front of the leg's way through, along its line to where it crosses it (WalkGraph.Line).
    fn heads(&self, from: Vec3, leg: Option<&walk_graph::Portal>, to: Vec3) -> Vec3 {
        let Some(leg) = leg else {
            return to;
        };

        let offset = Vec2::new(from.x - leg.entry.x, from.z - leg.entry.z);
        if offset.dot(leg.along) >= 0.0 {
            return to;
        }

        let room = SimMath::max(leg.half_width - (self.rules.body_radius * 2.0), 0.0);
        let across = leg.along.orthogonal();
        let side = across * SimMath::clamp(offset.dot(across), -room, room);
        let crossing = leg.entry + Vec3::new(side.x, 0.0, side.y);
        if Self::flat(from, crossing) > Self::flat(from, to) {
            crossing
        } else {
            to
        }
    }

    /// Within Near; -1 when none.
    fn nearest(&self, from: Vec3) -> i32 {
        let mut best = -1;
        let mut best_distance = Self::NEAR;
        for (index, point) in self.way.iter().enumerate() {
            let distance = Vec2::new(point.x - from.x, point.z - from.z).length();
            if distance <= best_distance {
                best = index as i32;
                best_distance = distance;
            }
        }

        best
    }

    /// Feet carried a step at a time (up and down a stair of keep), each where Lean could stand.
    fn walks(&self, deck: &Surfaces, from: Vec3, to: Vec3, keep: &[i32], reach: f64) -> bool {
        let flat = Vec2::new(to.x - from.x, to.z - from.z);
        let length = SimMath::min(flat.length(), reach);
        let stride = self.lean * 2.0;
        if length < stride {
            return true;
        }

        let way = flat.normalized();
        let steps = SimMath::ceil_to_int(length / stride);
        let mut feet = from.y;
        for index in 1..steps + 1 {
            let at = Vec2::new(from.x, from.z) + (way * (length * index as f64 / steps as f64));
            let point = Vec3::new(at.x, feet, at.y);
            let surface = deck.under(point, self.rules.step_height, Surfaces::NONE);
            if !self.stands(deck, point, surface, keep, self.lean) {
                return false;
            }

            feet = deck.height_at(surface, point);
        }

        true
    }

    /// Onto a stair not of keep before it leaves every surface, feet carried as Walks does.
    fn strays(&self, deck: &Surfaces, from: Vec3, to: Vec3, keep: &[i32], reach: f64) -> bool {
        let flat = Vec2::new(to.x - from.x, to.z - from.z);
        let length = SimMath::min(flat.length(), reach);
        let steps = SimMath::ceil_to_int(length / (self.lean * 2.0));
        let mut feet = from.y;
        for index in 1..steps + 1 {
            let at = Vec2::new(from.x, from.z)
                + (flat.normalized() * (length * index as f64 / steps as f64));
            let point = Vec3::new(at.x, feet, at.y);
            let surface = deck.under(point, self.rules.step_height, Surfaces::NONE);
            if surface == Surfaces::NONE {
                return false;
            }

            if deck.is_ramp(surface) && !keep.contains(&surface) {
                return true;
            }

            feet = deck.height_at(surface, point);
        }

        false
    }

    /// On a floor or a stair of keep, held back by nothing, as the sim holds a body on its feet.
    fn stands(
        &self,
        deck: &Surfaces,
        point: Vec3,
        surface: i32,
        keep: &[i32],
        radius: f64,
    ) -> bool {
        self.stands_over(deck, point, surface, keep, radius, self.rules.step_height)
    }

    /// As `stands`, held back by nothing under `step` over its feet; a railing still holds.
    fn stands_over(
        &self,
        deck: &Surfaces,
        point: Vec3,
        surface: i32,
        keep: &[i32],
        radius: f64,
        step: f64,
    ) -> bool {
        if surface == Surfaces::NONE || (deck.is_ramp(surface) && !keep.contains(&surface)) {
            return false;
        }

        let feet = Vec3::new(point.x, deck.height_at(surface, point), point.z);
        let rules = &self.rules;
        if deck.any_obstacle(&ObstacleBody {
            ship_point: feet,
            radius,
            body_height: rules.body_height,
            step,
            except_prop: Surfaces::NONE,
            crawl_height: rules.crawl_height,
            crawl_reach: -1.0,
            there: false,
        }) {
            return false;
        }

        !deck.any_rail(
            feet,
            radius,
            surface,
            rules.step_height,
            rules.railing_height,
        )
    }

    /// Empty past Most or if it can't end, but short_by takes the nearest settled; 32-bit (Apart).
    pub fn find(
        &mut self,
        from: Vec3,
        end: Vec3,
        keep: &[i32],
        fine: bool,
        short_by: f64,
    ) -> Vec<Vec3> {
        let surfaces = self.surfaces.clone();
        let deck = surfaces.borrow();
        self.find_on(&deck, from, end, keep, fine, short_by)
    }

    fn find_on(
        &mut self,
        deck: &Surfaces,
        from: Vec3,
        end: Vec3,
        keep: &[i32],
        fine: bool,
        short_by: f64,
    ) -> Vec<Vec3> {
        let side = if fine {
            Self::CELL * Self::FINER
        } else {
            Self::CELL
        };
        let most = if fine {
            (Self::MOST as f64 / (Self::FINER * Self::FINER)) as i32
        } else {
            Self::MOST
        };
        let start = Vec2::new(from.x, from.z).held();
        let goal = Vec2::new(end.x, end.z).held();
        let bounds = Rect2::new(start, Vec2::ZERO)
            .expand(goal)
            .grow(Self::MARGIN);
        let origin = ((bounds.position / side).held().floor() * side).held();
        let width = SimMath::ceil_to_int((bounds.end().x - origin.x) / side);
        let height = SimMath::ceil_to_int((bounds.end().y - origin.y) / side);
        let grid = Grid {
            origin,
            width,
            height,
            side,
            fine,
            lattice: FloorPlan::lattice(origin, side, width, height),
        };
        let cells = width * height;
        let first = grid.cell_of(start);
        self.plans.begin(deck);

        // Stands per square: 0 not yet asked, 1 a body stands there, 2 it does not.
        self.begin(cells);
        self.fresh(first);
        self.stands[first as usize] = 1;
        self.cost[first as usize] = 0.0;
        if short_by <= 0.0 && !self.ends(deck, first, &grid, goal, from.y, keep) {
            // Else it would settle every square it reaches and give no way: the longest search.
            self.settled = 0;
            return Vec::new();
        }

        let straight = side;
        let across = side * Self::diagonal();
        let mut open = std::mem::take(&mut self.open);
        open.clear();
        open.push(Self::apart(start, goal), first);
        let mut settled = 0;
        let mut reached = -1;
        let mut nearest = -1;
        let mut nearest_off = f64::INFINITY;
        while !open.is_empty() && settled < most {
            let cell = open.pop();
            if self.done[cell as usize] == 1 {
                continue;
            }

            self.done[cell as usize] = 1;
            settled += 1;
            let off = self.off_of(cell, &grid, goal);
            if off <= side * 1.5 {
                reached = cell;
                break;
            }

            if off < nearest_off {
                nearest = cell;
                nearest_off = off;
            }

            // A step is onto one of the four beside it, or between two: never across a corner.
            let x = cell % width;
            let z = cell / width;
            let beside = [
                z > 0 && self.square(deck, cell - width, &grid, from.y, keep),
                x > 0 && self.square(deck, cell - 1, &grid, from.y, keep),
                x + 1 < width && self.square(deck, cell + 1, &grid, from.y, keep),
                z + 1 < height && self.square(deck, cell + width, &grid, from.y, keep),
            ];
            let cost = self.cost[cell as usize];
            for &(dx, dz, one, other) in &Self::WAYS {
                if !(beside[one] && beside[other]) {
                    continue;
                }

                let next = cell + (dz * width) + dx;
                let corner = one != other;
                if corner && !self.square(deck, next, &grid, from.y, keep) {
                    continue;
                }

                let through = cost + if corner { across } else { straight };
                if self.done[next as usize] == 0 && through < self.cost[next as usize] {
                    self.cost[next as usize] = through;
                    self.came[next as usize] = cell;
                    let weight = through + self.off_of(next, &grid, goal);
                    open.push(weight, next);
                }
            }
        }

        self.open = open;
        self.settled = settled;
        let mut way = Vec::new();
        if reached == -1 {
            if short_by <= 0.0 || nearest == -1 || nearest_off > Self::apart(start, goal) - short_by
            {
                return way;
            }

            reached = nearest;
        } else {
            way.push(end);
        }

        let mut back = reached;
        while back != -1 {
            let middle = grid.middle(back);
            way.push(Vec3::new(middle.x, from.y, middle.y));
            back = self.came[back as usize];
        }

        way.reverse();
        way
    }

    /// A standing square within a square and a half of the goal; with none, it settles all.
    fn ends(
        &mut self,
        deck: &Surfaces,
        first: i32,
        grid: &Grid,
        goal: Vec2,
        feet: f64,
        keep: &[i32],
    ) -> bool {
        let reach = grid.side * 1.5;
        if self.off_of(first, grid, goal) <= reach {
            return true;
        }

        let at = ((goal - grid.origin).held() / grid.side).held().floor();
        let x = at.x as i32;
        let z = at.y as i32;
        let rows = SimMath::max_i32(z - Self::AROUND, 0)
            ..=SimMath::min_i32(z + Self::AROUND, grid.height - 1);
        for row in rows {
            let columns = SimMath::max_i32(x - Self::AROUND, 0)
                ..=SimMath::min_i32(x + Self::AROUND, grid.width - 1);
            for column in columns {
                let cell = (row * grid.width) + column;
                self.fresh(cell);
                if self.off_of(cell, grid, goal) <= reach
                    && self.square(deck, cell, grid, feet, keep)
                {
                    return true;
                }
            }
        }

        false
    }

    /// Asked once, then read from `stands`.
    fn square(&mut self, deck: &Surfaces, cell: i32, grid: &Grid, feet: f64, keep: &[i32]) -> bool {
        self.fresh(cell);
        if self.stands[cell as usize] == 0 {
            self.stands[cell as usize] = if self.asks(deck, cell, grid, feet, keep) {
                1
            } else {
                2
            };
        }

        self.stands[cell as usize] == 1
    }

    /// Off her plans where plain, else of Surfaces: the same answer either way (ADR 0082).
    fn asks(&mut self, deck: &Surfaces, cell: i32, grid: &Grid, feet: f64, keep: &[i32]) -> bool {
        if let Some((column, row)) = grid.lattice {
            let square = (column + (cell % grid.width), row + (cell / grid.width));
            if let Some(stands) = self.plans.stands(deck, grid.fine, grid.side, square, feet) {
                return stands;
            }
        }

        let middle = grid.middle(cell);
        let point = Vec3::new(middle.x, feet, middle.y);
        let surface = deck.under(point, self.rules.step_height, Surfaces::NONE);
        self.plans.stood_on(deck, surface);
        self.stands(deck, point, surface, keep, self.snug)
    }

    /// Room for every square, and a mark of its own that no square holds yet.
    fn begin(&mut self, cells: i32) {
        let cells = cells as usize;
        if self.marks.len() < cells {
            self.marks = vec![0; cells];
            self.stands = vec![0; cells];
            self.cost = vec![0.0; cells];
            self.came = vec![0; cells];
            self.done = vec![0; cells];
            self.off = vec![0.0; cells];
            self.search = 0;
        }

        if self.search == i32::MAX {
            self.marks.fill(0);
            self.search = 0;
        }

        self.search += 1;
    }

    /// Unasked, unreached and unsettled, the first time this search asks of it.
    fn fresh(&mut self, cell: i32) {
        let at = cell as usize;
        if self.marks[at] != self.search {
            self.marks[at] = self.search;
            self.stands[at] = 0;
            self.cost[at] = f64::INFINITY;
            self.came[at] = -1;
            self.done[at] = 0;
            self.off[at] = f64::NAN;
        }
    }

    /// Once a search: a square is weighed as often as a neighbour of it settles.
    fn off_of(&mut self, cell: i32, grid: &Grid, goal: Vec2) -> f64 {
        let mut off = self.off[cell as usize];
        if off.is_nan() {
            off = Self::apart(grid.middle(cell), goal);
            self.off[cell as usize] = off;
        }

        off
    }

    fn flat(a: Vec3, b: Vec3) -> f64 {
        Vec2::new(a.x - b.x, a.z - b.z).length()
    }

    /// In squares, as a 32-bit vector's length gives it.
    fn diagonal() -> f64 {
        SimMath::round_to_single(SimMath::sqrt(2.0))
    }

    /// As Godot's 32-bit vectors measure it: every step rounded to a 32-bit float.
    fn apart(a: Vec2, b: Vec2) -> f64 {
        let x = Self::single(a.x - b.x);
        let y = Self::single(a.y - b.y);
        let squares = Self::single(Self::single(x * x) + Self::single(y * y));
        Self::single(SimMath::sqrt(squares))
    }

    /// SimMath.RoundToSingle by a cast, to the bit (`a_cast_rounds_as_round_to_single`), far sooner.
    fn single(value: f64) -> f64 {
        f64::from(value as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::{BotFloorWay, Grid, Open};
    use crate::ai::floor_plan::FloorPlan;
    use crate::ai::walk_graph::OpenSet;
    use crate::sim_math::SimMath;
    use crate::vec2::Vec2;

    /// A linear congruential generator: the same every run.
    struct Numbers(u64);

    impl Numbers {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 ^ (self.0 >> 29)
        }

        fn between(&mut self, low: f64, high: f64) -> f64 {
            low + ((high - low) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64))
        }
    }

    fn single(value: f64) {
        assert_eq!(
            BotFloorWay::single(value).to_bits(),
            SimMath::round_to_single(value).to_bits(),
            "{value:e} ({:#x})",
            value.to_bits()
        );
    }

    #[test]
    fn a_cast_rounds_as_round_to_single() {
        let mut numbers = Numbers(1);
        for _ in 0..500_000 {
            // Any double at all, but a NaN: every sign, exponent and fraction.
            let any = f64::from_bits(numbers.next());
            if !any.is_nan() {
                single(any);
            }

            // Two floats and the doubles at and a step off half way: a tie to even, else nearer.
            let float = f32::from_bits(numbers.next() as u32);
            if float.is_finite() {
                let after = f32::from_bits(float.to_bits() + 1);
                let half = (f64::from(float) + f64::from(after)) * 0.5;
                for near in [-1i64, 0, 1] {
                    single(f64::from_bits((half.to_bits() as i64 + near) as u64));
                }
            }

            // What a search rounds: metres across her, and their squares.
            let metres = numbers.between(-400.0, 400.0);
            single(metres);
            single(metres * metres);
        }

        for edge in [
            0.0,
            f64::INFINITY,
            f64::MAX,
            f64::MIN_POSITIVE,
            f64::from_bits(1),
            f64::from(f32::MAX),
            f64::from(f32::MAX) * (1.0 + f64::EPSILON),
            3.402823567797337e38,
            f64::from(f32::MIN_POSITIVE),
            f64::from(f32::MIN_POSITIVE) * 0.5,
            f64::from(f32::from_bits(1)) * 0.5,
            f64::from(f32::from_bits(1)) * 0.75,
        ] {
            single(edge);
            single(-edge);
        }
    }

    #[test]
    fn a_grid_on_the_lattice_has_its_middles_to_the_bit() {
        let mut numbers = Numbers(2);
        let mut on_it = 0;
        for round in 0..400 {
            let fine = round % 2 == 1;
            let side = if fine {
                BotFloorWay::CELL * BotFloorWay::FINER
            } else {
                BotFloorWay::CELL
            };

            // As Find makes its grid, anywhere the lattice reaches, and now and then past it.
            let reach = if round % 50 == 49 { 20_000.0 } else { 3_500.0 };
            let corner = Vec2::new(
                numbers.between(-reach, reach),
                numbers.between(-reach, reach),
            )
            .held();
            let origin = ((corner / side).held().floor() * side).held();
            let width = 1 + (numbers.next() % 400) as i32;
            let height = 1 + (numbers.next() % 200) as i32;
            let mut grid = Grid {
                origin,
                width,
                height,
                side,
                fine,
                lattice: FloorPlan::lattice(origin, side, width, height),
            };
            if grid.lattice.is_none() {
                assert!(reach > FloorPlan::REACH, "a grid within reach is on it");
                continue;
            }

            on_it += 1;
            for cell in 0..width * height {
                let read = grid.middle(cell);
                let worked = grid.held_middle(cell % width, cell / width);
                assert_eq!(
                    (read.x.to_bits(), read.y.to_bits()),
                    (worked.x.to_bits(), worked.y.to_bits()),
                    "square {cell} of a grid from {origin:?}, {side} m"
                );
            }

            grid.lattice = None;
            let last = grid.middle((width * height) - 1);
            let worked = grid.held_middle(width - 1, height - 1);
            assert_eq!((last.x, last.y), (worked.x, worked.y));
        }

        assert!(on_it > 300, "most grids are on the lattice: {on_it}");

        // A side that is no whole number of the lattice's parts, an origin off it: no plan.
        assert!(FloorPlan::lattice(Vec2::ZERO, 0.3, 10, 10).is_none());
        assert!(FloorPlan::lattice(Vec2::new(0.1, 0.0), 0.25, 10, 10).is_none());
        assert!(FloorPlan::lattice(Vec2::new(-12.5, 3.75), 0.25, 10, 10) == Some((-50, 15)));
    }

    #[test]
    fn the_open_squares_come_as_the_walk_graphs_open_set_gives_them() {
        let mut numbers = Numbers(3);
        let mut open = Open::default();
        let mut set = OpenSet::default();
        let mut held = 0;
        for turn in 0..60_000 {
            // Weights that tie often, as a search's do; more pushed than popped, then all out.
            if turn < 40_000 && !numbers.next().is_multiple_of(3) {
                let weight = (numbers.next() % 64) as f64 * 0.125;
                let square = (numbers.next() % 5_000) as i32;
                open.push(weight, square);
                set.push(weight, square);
                held += 1;
            } else if !open.is_empty() {
                assert_eq!(open.pop(), set.pop(), "turn {turn}");
                held -= 1;
            }
        }

        while !open.is_empty() {
            assert_eq!(open.pop(), set.pop(), "the last of them");
            held -= 1;
        }

        assert!(held == 0 && set.is_empty());
    }
}
