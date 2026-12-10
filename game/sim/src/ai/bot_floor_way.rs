//! A bot's way over the floor to its route's next portal, or its target in its own zone: straight
//! while a walk the next Look metres holds, else the shortest way over a grid of Cell squares a
//! body stands on (Finer where Cell's finds none), walked as far as it holds straight.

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
use std::sync::Arc;

/// One look for a way (LookFor): the bot's feet at a point on a surface of her deck, the leg it
/// is on, the point it walks at and where its head leads, and the stairs it keeps to.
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

/// Finds and keeps a bot's way round by the floor, looking once a think. Beyond Narrow a search
/// settles at most Most squares and walks to the one nearest the end, kept to the bot's zone,
/// then looks again; a bot making no headway asks for a way round anyway (RoundAbout).
pub struct BotFloorWay {
    walk_graph: Shared<WalkGraph>,
    surfaces: Shared<Surfaces>,
    rules: Arc<BrawlRules>,
    /// What a square holds, and what a walk straight is looked along by (Snug, Lean).
    snug: f64,
    lean: f64,
    /// Ticks between its looks: the bot's think period.
    every: i32,
    /// Ticks to its next look, and where it walks till then: Vec3.Inf for the point its route gives.
    wait: i32,
    aim: Vec3,
    /// The way round found last, from where it stood to the portal or target, its leg (None for the
    /// target in its own zone) and how many more looks that leg allows; where it was looked for to,
    /// and whether it stops short of there (Find).
    way: Vec<Vec3>,
    way_leg: Option<walk_graph::Portal>,
    finds: i32,
    way_to: Vec3,
    short: bool,
    /// Whether the bot, making no headway, has asked for a way round since its last search (RoundAbout): it looks for one though a walk straight holds.
    asked: bool,
    /// Whether a search over Cell's squares found no way round along this leg from further than Narrow off its end, where it does not look over Finer's: it looks again only once within Narrow of it (#567).
    beyond: bool,
    /// How many squares its last search settled.
    settled: i32,
    /// Per-square search state, kept and grown from search to search so a search allocates none: a
    /// square holds this search's data only while its mark is the search's own (Fresh), else reads
    /// as unasked. Likewise the open squares.
    marks: Vec<i32>,
    stands: Vec<u8>,
    cost: Vec<f64>,
    came: Vec<i32>,
    done: Vec<u8>,
    off: Vec<f64>,
    search: i32,
    open: Open,
    /// Her decks' plans: where a square is asked of first (FloorPlans, ADR 0082).
    plans: FloorPlans,
}

/// The squares a search has reached, the least weight first and of equals the lowest square, as
/// walk_graph's OpenSet orders zones: a binary heap of keys, a weight's bits over its square's
/// number — a weight is never under nothing, so its bits order as it does.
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

/// The grid a search runs over (Find): its first square's corner, its width and height in
/// squares, and a square's side; whether its squares are Finer's, and its first square's column
/// and row on her decks' plans, where its squares are theirs (FloorPlan.Lattice).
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
    /// A square's middle, as Godot's 32-bit vectors hold it: on the plans' lattice, the plan's own, the same to the bit with nothing rounded (FloorPlan.Lattice).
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

    /// Middle, worked as Godot works it: each sum and product rounded to a 32-bit float.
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
    /// The side of a square of the floor a way round is found over, in metres.
    pub const CELL: f64 = 0.25;

    /// How far along a walk straight at its point the bot looks before it trusts it, in metres.
    pub const LOOK: f64 = 2.0;

    /// How far round the box of the bot and the portal a way round is looked for, in metres.
    pub const MARGIN: f64 = 6.0;

    /// The most squares a search for a way round settles before it gives up.
    pub const MOST: i32 = 4096;

    /// The side of a square, as a part of Cell, a way round none was found for over Cell's squares is looked for again over, as far round: a doorway the #360 rule's 0.9 m clear leaves a body's middle a lane narrower than Cell, which no square's middle need fall in.
    pub const FINER: f64 = 0.5;

    /// How near its end a way none was found to over Cell's squares must be for it to look again over Finer's: a doorway's clear width is what keeps a near end from a body, and a search over a far one's floor finer still settles too many squares to find it.
    pub const NARROW: f64 = Self::MARGIN;

    /// How near the way round it found the bot keeps to it: further off, it looks again — and how far its target may move off the end of a way round to it before that way is for where the target stood.
    pub const NEAR: f64 = 1.0;

    /// A body's radius by this is what a square holds: a doorway a body's width wide still lets one through.
    pub const SNUG: f64 = 0.95;

    /// A body's radius by this is what a walk straight is looked along by, a step of twice it at a time: the jamb of a doorway it lines up on (WalkGraph.Toward) stands in no walk's way, a stair's side or a wall does.
    pub const LEAN: f64 = 0.5;

    /// The most ways round it looks for along one leg — or one walk at its target in its own zone — once off the last it found.
    pub const FINDS: i32 = 4;

    /// The eight steps off a square, row by row: how many squares across and down, and which of the four squares beside it — over, before, after, under — the step is onto, or passes between.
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

    /// How many squares either side of the goal's Ends looks over: more than the square and a half it asks of, for the rounding.
    const AROUND: i32 = 3;

    /// The squares ahead along the way that it tries to walk straight to, furthest first.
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

    /// How many squares its last search settled.
    pub fn settled(&self) -> i32 {
        self.settled
    }

    /// Whether its next Toward() looks afresh, rather than walk at what it found: what may
    /// search the floor's squares.
    pub fn looks_next(&self) -> bool {
        self.wait <= 0
    }

    /// Where a body at a point on a surface walks to go on along a leg toward `to` (or to `to` in
    /// its own zone, with no leg): `to` while a walk straight holds or it is off its feet, else the
    /// furthest point of the way round it could walk straight to; on the leg's own stair, `to`.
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

    /// The bot makes no headway (BotBrain): at its next look it looks for a way round afresh, whatever it found or did not find before along this leg, and though a walk straight holds as far as it looks.
    pub fn round_about(&mut self) {
        self.asked = true;
        self.beyond = false;
        self.finds = SimMath::max_i32(self.finds, 1);
        self.way.clear();
        self.wait = 0;
    }

    /// Whether a body at a point is on the way round it holds for a leg, within Near of a point of it: through whatever zones that way takes it, it is still on its leg.
    pub fn holds(&self, leg: Option<&walk_graph::Portal>, from: Vec3) -> bool {
        leg.is_some() && Self::same_leg(self.way_leg.as_ref(), leg) && self.nearest(from) != -1
    }

    /// The C#'s ReferenceEquals of two legs, null or a portal of the graph: the same portal.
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

    /// One look (Toward): Vec3.Inf to walk at `to`, else the point to walk to. A walk straight is
    /// taken unless it Leaves (beyond Narrow) or RoundAbout asks; a way short of `to` is looked for
    /// again at its end; none found ends the leg's looks, unless off the floor or beyond Narrow.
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
                return Vec3::INF;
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

    /// Looks for a way round for LookFor, which holds none the bot is on, and keeps it (_way): whether it found one.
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
            return false;
        }

        if self.beyond && !narrow {
            return false;
        }

        self.asked = false;
        self.way = self.toward_end(look, end, false, narrow);
        if self.way.is_empty() {
            // Over Finer's squares: a doorway's lane on the way to a far end too, as the
            // 0.94 m doorways in the after wall of the Titanic's C deck promenade.
            self.way = self.toward_end(look, end, true, narrow);
        }

        self.way_to = end;
        self.short = !self.way.is_empty() && self.way[self.way.len() - 1] != end;
        let ends = self.way.is_empty() && self.stands(deck, from, surface, keep, self.snug);
        if ends && !narrow {
            // A doorway's lane may fall between Cell's squares: none found over them says
            // nothing of the leg till Finer's are looked over too, within Narrow.
            self.beyond = true;
        } else {
            self.finds = if ends { 0 } else { self.finds - 1 };
        }

        !self.way.is_empty()
    }

    /// Whether a walk straight from a point at to holds, as far as Look (Walks), and walked on to heads (Heads), as far as Look, never steps onto a stair not of keep (Strays): off a stair's foot or head a walk is taken up or down it, into a zone whose route is back the way it came.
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

    /// The way round from a look's point to an end (Find, fine): the whole of it to an end within Narrow (narrow); to one further off, as much of it as the search found and the bot's zone holds (InItsZone).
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

    /// Whether a walk straight from a point on a surface at heads, up to Look (feet carried as
    /// Strays carries them), steps out of its zone into another than the leg leads into: from
    /// there its route is another.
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

    /// As much of a way, one that stops short of its end (Find), as lies in the zone a body at a point on a surface stands in: none of it once that leaves it less than Look nearer the end than it stands.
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

    /// Where a body at a point walking at `to`, the walk graph's point for a leg, heads: in front
    /// of the leg's way through, along its own line to where that crosses it (WalkGraph.Line); else
    /// `to` itself, and `to` once it lies further.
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

    /// The index of the point of the way round held that lies nearest a point, within Near of it; -1 when none does, or none is held.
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

    /// Whether a body could walk straight from a point at to, as far as reach metres of it: its feet carried along it a step at a time — up and down a stair on keep — every one where a body Lean of its radius round could stand (Stands).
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

    /// Whether a walk straight from a point at to, as far as reach metres of it, its feet carried along it a step at a time as Walks carries them, steps onto a stair not of keep before it leaves every surface.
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

    /// Whether a body radius round could stand with its feet at a point on a surface: a floor, not a stair but one of keep, and nothing there holding it back, as the sim holds a body on its feet — no blocker, stair side or deck edge too high to step onto, crate or railing.
    fn stands(
        &self,
        deck: &Surfaces,
        point: Vec3,
        surface: i32,
        keep: &[i32],
        radius: f64,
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
            step: rules.step_height,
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

    /// The shortest way by the floor from a point to an end over the squares (Cell, or Finer when
    /// fine) a body stands on, eight ways; empty if it settles Most first or can't end (Ends), but
    /// with short_by, to the settled square nearest the end. In Godot's 32-bit floats (Apart).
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

    /// Find, asked of the surfaces borrowed for the look.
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

        // Per square: 0 not yet asked, 1 a body stands there, 2 it does not; the cost to it, the
        // square it was reached from, and whether it is settled (Fresh).
        self.begin(cells);
        self.fresh(first);
        self.stands[first as usize] = 1;
        self.cost[first as usize] = 0.0;
        if short_by <= 0.0 && !self.ends(deck, first, &grid, goal, from.y, keep) {
            // No square round the end that the search could settle: it would settle every
            // one it can reach and give no way, as long a search as there is.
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

            // The four squares beside it a body stands on, asked where not yet: a step is onto
            // one of them, or corner to corner between two of them — never across a corner.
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

    /// Whether a search from a first square could ever end (Find): it or another square a body
    /// stands on lies within a square and a half of the goal; with none, it settles all it reaches.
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

    /// Whether a body could stand on a square of the grid from an origin, so many squares wide, each side across, with its feet at a height (Stands): asked once, then read from stands.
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

    /// Square's answer, asked: read off her decks' plans where one has the square plain, else
    /// asked of Surfaces as Stands asks it — the same answer either way (ADR 0082).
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

    /// Starts a search over so many squares (Find): room for them all, and a mark of its own that no square holds yet.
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

    /// A square as this search first finds it, the first time it is asked of: not yet asked whether a body stands there, unreached and unsettled.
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

    /// How far a square's middle is from the goal (Apart), worked once a search: a square is weighed as often as a neighbour of it settles.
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

    /// The length of a step to a square corner to corner, in squares, as a 32-bit vector's length gives it.
    fn diagonal() -> f64 {
        SimMath::round_to_single(SimMath::sqrt(2.0))
    }

    /// How far apart two points of the grid are as Godot's 32-bit vectors measure it: each difference, square, sum and the root rounded to a 32-bit float as it is worked out.
    fn apart(a: Vec2, b: Vec2) -> f64 {
        let x = Self::single(a.x - b.x);
        let y = Self::single(a.y - b.y);
        let squares = Self::single(Self::single(x * x) + Self::single(y * y));
        Self::single(SimMath::sqrt(squares))
    }

    /// SimMath.RoundToSingle by the processor's own cast: the 32-bit float nearest a number, a tie to even, past the greatest infinite. The same float to the bit (`a_cast_rounds_as_round_to_single`), far sooner: a search weighs every square it reaches.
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

    /// Numbers to try, the same every run: a linear congruential generator's.
    struct Numbers(u64);

    impl Numbers {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 ^ (self.0 >> 29)
        }

        /// A number from a low to a high.
        fn between(&mut self, low: f64, high: f64) -> f64 {
            low + ((high - low) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64))
        }
    }

    /// The cast and RoundToSingle make the same float of a number, to the bit.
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

            // A float, the float after it, and the doubles half way between and a step either
            // side of there: a tie goes to even, the rest to the nearer.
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

            // As Find makes its grid, round a bot anywhere on a ship of any size the lattice
            // reaches over, and now and then past it.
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
