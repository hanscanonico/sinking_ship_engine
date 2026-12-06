//! A bot's way over the floor to the portal its route goes through next (D10, #491), or to its
//! target in its own zone (#497). The walk graph routes as if a zone's floor were open from
//! portal to portal, and it is not always: a passage holds the solid side of the stair down
//! into it and, beside it, the hole of the stair on down; a staircase's room walls in its lift
//! well; a house stands on an open deck, and her gear on her forecastle and poop. While a body
//! could walk straight at the point its route gives — the next Look metres of that walk on a
//! floor, or the leg's own stair, clear of all that holds a body back — the bot walks straight
//! there; else round by the floor: the shortest way to the portal, or the target, over a grid
//! of Cell squares, each one a body could stand on, never a stair but its own — through
//! whatever zones the floor runs through, and over squares Finer of Cell across where none is
//! found over Cell's — then along that way as far as it could walk straight. To an end further
//! off than Narrow the search settles its Most squares long before it gets there: the way round
//! is then as much of one as the search found, to the square it settled nearest that end, kept
//! to the zone the bot stands in — a room nearer the end is no way to it — and from its end the
//! bot looks again. So it comes out of a pocket of the floor a walk straight at a far stair
//! runs into, as the Titanic's boat deck has between her officers' house and the winch beside
//! it; and where that walk would hold but leave its zone short of its portal — into a room
//! beside her C deck's promenade, whose route is back out by the door it came in by — it keeps
//! to its zone's floor instead (Leaves). A bot that makes no headway asks for a way round
//! whatever it found before (RoundAbout). It looks once a think, the bot's own think period,
//! and walks at what it found in between. Asked of the Surfaces of the frame it stands in;
//! nothing here rolls the bot's stream. The Godot game runs the search in its extension where
//! that is loaded, square for square (#410); this is its GDScript, the only path here.
//!
//! Ported from the C# `Ai/BotFloorWay.cs`. The C# knows a leg by its Portal object
//! (ReferenceEquals); a leg is a value here, the same leg while it is the same portal.

use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::rect2::Rect2;
use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot's way over the floor to the portal its route goes through next (D10, #491), or to its target in its own zone (#497). The walk graph routes as if a zone's floor were open from portal to portal, and it is not always: a passage holds the solid side of the stair down into it and, beside it, the hole of the stair on down; a staircase's room walls in its lift well; a house stands on an open deck, and her gear on her forecastle and poop. While a body could walk straight at the point its route gives — the next Look metres of that walk on a floor, or the leg's own stair, clear of all that holds a body back — the bot walks straight there; else round by the floor: the shortest way to the portal, or the target, over a grid of Cell squares, each one a body could stand on, never a stair but its own — through whatever zones the floor runs through, and over squares Finer of Cell across where none is found over Cell's — then along that way as far as it could walk straight. To an end further off than Narrow the search settles its Most squares long before it gets there: the way round is then as much of one as the search found, to the square it settled nearest that end, kept to the zone the bot stands in — a room nearer the end is no way to it — and from its end the bot looks again. So it comes out of a pocket of the floor a walk straight at a far stair runs into, as the Titanic's boat deck has between her officers' house and the winch beside it; and where that walk would hold but leave its zone short of its portal — into a room beside her C deck's promenade, whose route is back out by the door it came in by — it keeps to its zone's floor instead (Leaves). A bot that makes no headway asks for a way round whatever it found before (RoundAbout). It looks once a think, the bot's own think period, and walks at what it found in between. Asked of the Surfaces of the frame it stands in; nothing here rolls the bot's stream. The Godot game runs the search in its extension where that is loaded, square for square (#410); this is its GDScript, the only path here.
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
    /// The way round it found last, its points from where it stood to the portal or the target, the leg it is for — null for its target in its own zone — and how many more it may look for along that leg; empty for none. Where that way was looked for to, and whether it stops short of there: as far toward it as the search got (Find).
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
    /// What a search keeps per square (Find), kept from search to search and grown to the most squares one has needed, so a search makes none of it: a square holds what this search put there only while its mark is the search's own (Fresh), and is read as unasked, unreached and unsettled till then. The squares still open, likewise.
    marks: Vec<i32>,
    stands: Vec<u8>,
    cost: Vec<f64>,
    came: Vec<i32>,
    done: Vec<u8>,
    off: Vec<f64>,
    search: i32,
    open: walk_graph::OpenSet,
}

/// The grid a search runs over (Find): its first square's corner, its width and height in squares, and a square's side.
#[derive(Clone, Copy)]
struct Grid {
    origin: Vec2,
    width: i32,
    height: i32,
    side: f64,
}

impl Grid {
    fn middle(&self, cell: i32) -> Vec2 {
        let at = Vec2::new((cell % self.width) as f64, (cell / self.width) as f64);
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

    /// How many squares either side of the goal's Ends looks over: more than the square and a half it asks of, for the rounding.
    const AROUND: i32 = 3;

    /// The squares ahead along the way that it tries to walk straight to, furthest first.
    pub const AHEAD: &'static [i32] = &[12, 8, 4, 2, 1];

    pub fn new(walk_graph: Shared<WalkGraph>, rules: Arc<BrawlRules>, think_period: i32) -> Self {
        let surfaces = walk_graph.borrow().surfaces();
        let snug = rules.body_radius * Self::SNUG;
        let lean = rules.body_radius * Self::LEAN;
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
            open: walk_graph::OpenSet::default(),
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

    /// Where a body at a point on a surface walks to go on along a leg toward to — the walk graph's point for it (WalkGraph.Toward) — or, with no leg, to to in its own zone, where its target stands: to itself while a walk straight at it holds, or the bot is off its feet; else the furthest point along the way round to the leg's entry, or to to, that it could walk straight to — to once that is the way's end, or with no way round found. Between its looks, the same. On the leg's own stair, as it reckons, to: the way round ends at the stair's near end, and it is through it (#550). A railing beside the stair holds its reckoned body off the stair as it holds its body (BotReckoning.BySteps, #557).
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

    /// One look (Toward): Vec3.Inf to walk at to, else the point of the way round to walk to. At the end of a way that stops short of where it was looked for to, it looks again from there, as often as along a fresh leg: it has come on. A walk straight that holds is taken — but to an end further off than Narrow where it leaves the bot's zone for another than its leg leads into (Leaves), or the bot has asked (RoundAbout). None found, it looks for none again along the leg — unless it looked from where no body could stand, where its reckoning, carried on by a walk that a blocker stopped, puts it: none from there says nothing of the leg, and it looks again next think; or from further than Narrow off its end, where it looks again once within Narrow (#567).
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
            if !self.seek(deck, from, surface, leg, to, heads, &keep) {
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
    #[allow(clippy::too_many_arguments)]
    fn seek(
        &mut self,
        deck: &Surfaces,
        from: Vec3,
        surface: i32,
        leg: Option<&walk_graph::Portal>,
        to: Vec3,
        heads: Vec3,
        keep: &[i32],
    ) -> bool {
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
        self.way = self.toward_end(deck, from, surface, end, keep, false, narrow);
        if self.way.is_empty() {
            // Over Finer's squares: a doorway's lane on the way to a far end too, as the
            // 0.94 m doorways in the after wall of the Titanic's C deck promenade.
            self.way = self.toward_end(deck, from, surface, end, keep, true, narrow);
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

    /// The way round from a point on a surface to an end (Find, fine): the whole of it to an end within Narrow (narrow); to one further off, as much of it as the search found and the bot's zone holds (InItsZone).
    #[allow(clippy::too_many_arguments)]
    fn toward_end(
        &mut self,
        deck: &Surfaces,
        from: Vec3,
        surface: i32,
        end: Vec3,
        keep: &[i32],
        fine: bool,
        narrow: bool,
    ) -> Vec<Vec3> {
        let short_by = if narrow { 0.0 } else { Self::LOOK };
        let mut way = self.find_on(deck, from, end, keep, fine, short_by);
        if !way.is_empty() && way[way.len() - 1] != end {
            way = self.in_its_zone(deck, way, from, surface, end);
        }

        way
    }

    /// Whether a walk straight from a point on a surface at heads, as far as Look and its feet carried as Strays carries them, steps out of the zone it starts in into another than the leg leads into: on from there its route is another, and back the way it came where that zone's way on is through the one it left.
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

    /// Where a body at a point walking at to, the point the walk graph gives it for a leg (WalkGraph.Toward), heads: in front of the leg's way through, that point stays a body's width on along the body's own line, which it walks on to where that line crosses the way through (WalkGraph.Line); else to itself, and to once it lies further.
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
        if deck.any_obstacle(
            feet,
            radius,
            rules.body_height,
            rules.step_height,
            Surfaces::NONE,
            rules.crawl_height,
            -1.0,
            false,
        ) {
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

    /// The shortest way round by the floor from a point to an end — a leg's entry, or the bot's target — over the squares of a grid round the two, Margin past their box, that a body could stand on with its feet at the point's height (Stands, keep), eight ways — never across a corner — as points from the middle of its first square on to the end; empty when the search settles Most squares, or all it can reach, before it comes within a square and a half of the end — and with no shortBy, at once when no square that near stands (Ends): the search could only settle all it can reach. Fine, over squares Finer of Cell across, as many more of them as cover as much floor. With shortBy over 0, a search that ends so gives the way to the square it settled nearest the end — the first such — when that is at least shortBy metres nearer it than the point: that way ends at the square's middle, not at the end. Of two ways as long the one whose cost comes out a hair less is taken, and where the way then turns says what a bot walks at: the grid, the squares' middles and every distance summed are worked as Godot's 32-bit vectors work them (Held, Apart, Diagonal), or the ways are as long and not the same squares (BotFloorWayGoldenTests).
    /// C# defaults: fine = false, shortBy = 0.0.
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
        };
        let cells = width * height;
        let first = grid.cell_of(start);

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

            let x = cell % width;
            let z = cell / width;
            for dz in -1..2 {
                for dx in -1..2 {
                    let nx = x + dx;
                    let nz = z + dz;
                    if (dx == 0 && dz == 0) || nx < 0 || nz < 0 || nx >= width || nz >= height {
                        continue;
                    }

                    let next = (nz * width) + nx;
                    self.fresh(next);
                    if self.done[next as usize] == 1
                        || !self.square(deck, next, &grid, from.y, keep)
                    {
                        continue;
                    }

                    // Never across a corner: both squares it passes between stand too.
                    if dx != 0
                        && dz != 0
                        && !(self.square(deck, (z * width) + nx, &grid, from.y, keep)
                            && self.square(deck, (nz * width) + x, &grid, from.y, keep))
                    {
                        continue;
                    }

                    let step = if dx != 0 && dz != 0 {
                        Self::diagonal()
                    } else {
                        1.0
                    };
                    let through = self.cost[cell as usize] + (side * step);
                    if through < self.cost[next as usize] {
                        self.cost[next as usize] = through;
                        self.came[next as usize] = cell;
                        let weight = through + self.off_of(next, &grid, goal);
                        open.push(weight, next);
                    }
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

    /// Whether a search from a first square could ever end (Find): the first square is within a square and a half of the goal, or another there that a body could stand on. A search settles the first square and only squares a body stands on, and ends at the first it settles within that reach: with none, it ends only once it has settled every square it can reach. Those within it are a square or two either side of the goal's, asked as the search asks them (Square).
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
            let middle = grid.middle(cell);
            let point = Vec3::new(middle.x, feet, middle.y);
            let surface = deck.under(point, self.rules.step_height, Surfaces::NONE);
            self.stands[cell as usize] = if self.stands(deck, point, surface, keep, self.snug) {
                1
            } else {
                2
            };
        }

        self.stands[cell as usize] == 1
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
        let x = SimMath::round_to_single(a.x - b.x);
        let y = SimMath::round_to_single(a.y - b.y);
        let squares = SimMath::round_to_single(
            SimMath::round_to_single(x * x) + SimMath::round_to_single(y * y),
        );
        SimMath::round_to_single(SimMath::sqrt(squares))
    }
}
