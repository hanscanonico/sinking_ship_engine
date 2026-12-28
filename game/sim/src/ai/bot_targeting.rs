//! Whom a bot goes at and where the drop by its target lies; it rolls no stream.

use crate::ai::bot_footing::BotFooting;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_temper::BotTemper;
use crate::ai::bot_throws::{BotThrows, Struck};
use crate::ai::bot_view::BotView;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::brawl_rules::BrawlRules;
use crate::player_state::{PlayerAction, PlayerBody};
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::shove_resolver::{Attempt, Candidate, ShoveResolver};
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Zones of the walk graph; `under`: how much of her is under (refuge_from reads it).
#[derive(Clone, Copy, Debug)]
pub struct Stakes {
    pub perch: i32,
    pub refuge: i32,
    pub under: f64,
}

pub struct BotTargeting {
    /// Metres a shove carries an unbraced body on a level deck: how near a drop is worth it.
    pub carry: f64,
    /// From the target to the water or an unrailed drop within carry; zero and INF for none.
    pub drop_way: Vec2,
    pub drop_distance: f64,
    seat: i32,
    /// A seat on another piece than its floors' stands on surfaces of its own.
    piece: i32,
    windup_ticks: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    footing: Shared<BotFooting>,
    throws: BotThrows,
    walk_graph: Shared<WalkGraph>,
    /// Its refuge and highest ground: every match is played for survival (ADR 0056).
    fights: Vec<i32>,
    /// Till refuge_from of her is under, nothing is worth a fight.
    holds: bool,
    /// The seat it holds its shove at, first and last snapshot tick; -1 for none (`spares`).
    sparing: Vec<i32>,
    let_be: IndexMap<i32, i32>,
    /// The seat it means to pay a shove back, its feud when none is fresh; -1 for none.
    grudge: i32,
    /// This think's draws, by seat: what of it brings a bot of this temper off its perch after it.
    draws: IndexMap<i32, f64>,
    /// This think's looks round seats: where each stood, and its probes' distances to a drop.
    looked_from: IndexMap<i32, Vec3>,
    looked: IndexMap<i32, Vec<f64>>,
}

impl BotTargeting {
    pub fn new(
        seat: i32,
        piece: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        footing: Shared<BotFooting>,
        walk_graph: Shared<WalkGraph>,
    ) -> Self {
        let surfaces = walk_graph.borrow().surfaces();
        BotTargeting {
            carry: Self::carry_down(&rules, 0.0),
            drop_way: Vec2::ZERO,
            drop_distance: f64::INFINITY,
            seat,
            piece,
            windup_ticks: Ticks::from_seconds(rules.shove_windup),
            throws: BotThrows::new(seat, piece, Arc::clone(&rules), footing.clone(), surfaces),
            profile,
            rules,
            footing,
            walk_graph,
            fights: Vec::new(),
            holds: false,
            sparing: vec![-1, 0, 0],
            let_be: IndexMap::new(),
            grudge: -1,
            draws: IndexMap::new(),
            looked_from: IndexMap::new(),
            looked: IndexMap::new(),
        }
    }

    /// -1 for none; `kept` stays unless beaten past the hysteresis, ties to the lower seat.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        stakes: Stakes,
        (kept, feud): (i32, i32),
    ) -> i32 {
        let Stakes {
            perch,
            refuge,
            under,
        } = stakes;
        self.fights.clear();
        self.holds = under < self.profile.refuge_from;
        if !self.holds {
            self.fights.push(refuge);
            self.fights.push(perch);
        }

        self.draws.clear();
        self.looked_from.clear();
        self.looked.clear();
        let my_pos = snap::vec3(me, "pos");
        let tick = snap::int(seen, "tick");
        self.grudge = feud;
        let since = tick - snap::int(me, "last_hit_at");
        if self.profile.grudge_weight > 0.0 && since < Ticks::from_seconds(self.profile.grudge_s) {
            self.grudge = snap::int(me, "last_hit_by");
        }

        let mut candidates: Vec<Arc<Snapshot>> = Vec::new();
        let mut nearest = f64::INFINITY;
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for entry in snap::records(seen, "seats").iter() {
            let seat = snap::int(entry, "seat");
            if seat == self.seat
                || snap::flag(entry, "out")
                || snap::int(entry, "state") == PlayerBody::Swimming as i32
                || snap::int(entry, "piece") != self.piece
            {
                continue;
            }

            if let Some(&until) = self.let_be.get(&seat) {
                if until > tick {
                    continue;
                }
            }

            let zone = self.zone_of(entry);
            if zone != WalkGraph::NONE && !found.reaches(zone) {
                continue;
            }

            // Not down into a room the sea is about to take: the bot would climb out of it.
            {
                let mut graph = self.walk_graph.borrow_mut();
                if graph.room_of(zone) != WalkGraph::NONE
                    && graph.floor_height(zone, snap::vec3(entry, "pos"), pose)
                        < self.profile.climb_margin_m
                {
                    continue;
                }
            }

            let draw = self.draw(seen, entry);
            if draw > 0.0 && under < BotTemper::UNTIL {
                self.draws.insert(seat, draw);
            }

            candidates.push(entry.clone());
        }

        if !self.fights.is_empty() {
            let standing: Vec<Arc<Snapshot>> = candidates
                .iter()
                .filter(|entry| !self.off_perch(Some(entry)))
                .cloned()
                .collect();
            if !standing.is_empty() {
                candidates = standing;
            }
        }

        for entry in &candidates {
            let pos = snap::vec3(entry, "pos");
            let height = pose.world_height(pos);
            nearest = SimMath::min(nearest, my_pos.distance_to(pos));
            lowest = SimMath::min(lowest, height);
            highest = SimMath::max(highest, height);
        }

        let mut bias = self.profile.king_of_hill_bias;
        let mut on_perch = 0;
        for entry in &candidates {
            on_perch += i32::from(perch != WalkGraph::NONE && self.zone_of(entry) == perch);
        }

        if on_perch >= self.profile.crowd_seats {
            bias *= 1.0 - self.profile.crowd_taper;
        }

        let span = [nearest, lowest, highest, bias];
        let scores = self.scores(seen, my_pos, &candidates, &span, pose, kept);
        let mut best = -1;
        let mut best_score = f64::NEG_INFINITY;
        let mut kept_score = f64::NEG_INFINITY;
        for (index, candidate) in candidates.iter().enumerate() {
            if scores[index] > best_score {
                best = snap::int(candidate, "seat");
                best_score = scores[index];
            }

            if snap::int(candidate, "seat") == kept {
                kept_score = scores[index];
            }
        }

        if best != -1 && kept_score + self.profile.hysteresis >= best_score {
            return kept;
        }

        best
    }

    /// Whether a shove so could send a seat within the spar margin of a drop or railing.
    pub fn spares(
        &mut self,
        seen: &Snapshot,
        my_pos: Vec3,
        look: f64,
        victim: &Snapshot,
        spar: f64,
        pose: &Arc<ShipPose>,
    ) -> bool {
        let lag =
            (self.profile.reaction_ticks + self.windup_ticks) as f64 * Ticks::SECONDS_PER_TICK;
        let surfaces = self.walk_graph.borrow().surfaces();
        let surfaces = surfaces.borrow();
        let rules = Arc::clone(&self.rules);
        let gravity = pose.ship_gravity(rules.gravity);
        let down = Vec2::new(gravity.x, gravity.z);
        let more = Self::carry_down(&rules, down.length()) - self.carry;
        let down = down.normalized();
        let stands = pose.slope_deg() <= rules.stand_limit_deg;

        // The sim's autoaim turns a shove anywhere in its cone, onto any seat so near.
        let aim = SimMath::deg_to_rad(rules.autoaim_cone_deg);
        let cone = rules.shove_cone_deg + rules.autoaim_cone_deg;
        let attempt = Attempt::new(self.seat, my_pos, rules.body_radius, Vec2::from_angle(look));
        for entry in snap::records(seen, "seats").iter() {
            let seat = snap::int(entry, "seat");
            if seat == self.seat
                || snap::flag(entry, "out")
                || entry.contains_key(BotView::REMEMBERED)
            {
                continue;
            }

            let seen_at = snap::vec3(entry, "pos");
            let vel = snap::vec3(entry, "vel");
            let places = [seen_at, seen_at + (Vec3::new(vel.x, 0.0, vel.z) * lag)];
            for at in places {
                let height = rules.height_at(&surfaces, at);
                let body = Candidate::new(seat, at, rules.body_radius, height);
                let (reach, step) = (rules.shove_reach, rules.step_height);
                if !ShoveResolver::lands(&attempt, &body, reach, cone, &surfaces, step) {
                    continue;
                }

                let surface = snap::surface_on(entry, self.piece);
                let footing = self.footing.borrow();
                let edged = [0.0, -aim, aim].into_iter().any(|turn| {
                    let way = Vec2::from_angle(look + turn);
                    let reach = spar + (more * SimMath::max(way.dot(down), 0.0));
                    footing.edge_toward(at, surface, way, reach, pose, true) < f64::INFINITY
                });
                drop(footing);

                // Past the stand limit nobody shoved stops short of whatever lies below.
                if edged || !stands {
                    if seat == snap::int(victim, "seat") {
                        self.held_fire(seat, snap::int(seen, "tick"));
                    }

                    return true;
                }
            }
        }

        false
    }

    /// Carry straight down a deck pulling at `pull` m/s²: through its stagger, then to a stop.
    fn carry_down(rules: &BrawlRules, pull: f64) -> f64 {
        let knock = rules.knockback;
        let slowed = (rules.stagger_friction - pull) * rules.stagger;
        if slowed >= knock {
            return knock * knock / (2.0 * (rules.stagger_friction - pull));
        }

        let stops = SimMath::max(rules.ground_friction - pull, 1.0);
        ((knock + knock - slowed) * 0.5 * rules.stagger)
            + (SimMath::pow(knock - slowed, 2.0) / (2.0 * stops))
    }

    pub fn lets_be(&mut self, seat: i32, tick: i32) {
        let release = Ticks::from_seconds(self.profile.spar_release_s);
        self.let_be.insert(seat, tick + release);
    }

    pub fn let_none_be(&mut self) {
        self.let_be.clear();
        self.sparing[0] = -1;
    }

    /// Held spar_patience_s, breaks under a second let by, it lets that seat be spar_release_s.
    fn held_fire(&mut self, at_seat: i32, tick: i32) {
        if self.sparing[0] != at_seat || tick - self.sparing[2] > Ticks::RATE {
            self.sparing = vec![at_seat, tick, tick];
            return;
        }

        self.sparing[2] = tick;
        if tick - self.sparing[1] >= Ticks::from_seconds(self.profile.spar_patience_s) {
            self.lets_be(at_seat, tick);
            self.sparing[0] = -1;
        }
    }

    /// -INF for one that could not win even fully exposed, never looked round; `kept`'s whole.
    fn scores(
        &mut self,
        seen: &Snapshot,
        my_pos: Vec3,
        candidates: &[Arc<Snapshot>],
        span: &[f64; 4],
        pose: &Arc<ShipPose>,
        kept: i32,
    ) -> Vec<f64> {
        let nearest = span[0];
        let lowest = span[1];
        let highest = span[2];
        let bias = span[3];
        let mut bases: Vec<f64> = Vec::new();
        let mut scores = vec![0.0; candidates.len()];
        let mut fought: Vec<bool> = Vec::new();
        let mut looks: Vec<usize> = Vec::new();
        for entry in candidates {
            let pos = snap::vec3(entry, "pos");
            let distance = my_pos.distance_to(pos);
            let near = nearest / SimMath::max(distance, self.rules.body_radius);
            let mut high = 1.0;
            if highest - lowest > self.rules.step_height {
                high = (pose.world_height(pos) - lowest) / (highest - lowest);
            }

            let mut base_score = ((1.0 - bias) * near) + (bias * high);
            if snap::int(entry, "seat") == self.grudge {
                base_score += self.profile.grudge_weight;
            }

            if let Some(draw) = self.draws.get(&snap::int(entry, "seat")) {
                base_score += draw;
            }

            let mut bound = base_score;
            if self.profile.exposure_weight > 0.0 && distance < self.carry * 2.0 {
                bound += self.profile.exposure_weight;
                looks.push(bases.len());
            }

            let crowded = self.profile.crowd_aversion > 0.0 && self.fought(seen, entry, distance);
            fought.push(crowded);
            if crowded {
                bound -= self.profile.crowd_aversion;
            }

            scores[bases.len()] = bound;
            bases.push(base_score);
        }

        let mut best_score = f64::NEG_INFINITY;
        for (index, &score) in scores.iter().enumerate() {
            if !looks.contains(&index) {
                best_score = SimMath::max(best_score, score);
            }
        }

        // Equal bounds in their own order: both are looked round or neither is.
        let bounds = scores.clone();
        looks.sort_by(|&a, &b| {
            if bounds[a] != bounds[b] {
                bounds[b].total_cmp(&bounds[a])
            } else {
                a.cmp(&b)
            }
        });
        for index in looks {
            let entry = &candidates[index];
            if bounds[index] < best_score && snap::int(entry, "seat") != kept {
                scores[index] = f64::NEG_INFINITY;
                continue;
            }

            let mut score =
                bases[index] + (self.profile.exposure_weight * self.exposure(entry, pose));
            if fought[index] {
                score -= self.profile.crowd_aversion;
            }

            scores[index] = score;
            best_score = SimMath::max(best_score, score);
        }

        scores
    }

    /// Every probe that meets a drop weighs in, the nearer the more.
    pub fn find_drop(&mut self, mark: Option<&Snapshot>, pose: &Arc<ShipPose>) {
        self.drop_way = Vec2::ZERO;
        self.drop_distance = f64::INFINITY;
        let Some(mark) = mark else {
            return;
        };

        let edges = self.look_round(mark, pose);
        let mut way = Vec2::ZERO;
        for index in 0..BotFooting::PROBES {
            let edge = edges[index as usize];
            if edge < f64::INFINITY {
                way = way + (BotFooting::probe(index) * (1.0 - (edge / self.carry)));
                self.drop_distance = SimMath::min(self.drop_distance, edge);
            }
        }

        self.drop_way = way.normalized();
    }

    /// 1 with a drop right behind, 0 at the carry or past a railing; braced, braced_exposure of it.
    fn exposure(&mut self, entry: &Snapshot, pose: &Arc<ShipPose>) -> f64 {
        let mut behind = f64::INFINITY;
        for distance in self.look_round(entry, pose) {
            behind = SimMath::min(behind, distance);
        }

        if behind == f64::INFINITY {
            return 0.0;
        }

        let braced = if snap::flag(entry, "bracing") {
            self.profile.braced_exposure
        } else {
            1.0
        };
        (1.0 - (behind / self.carry)) * braced
    }

    /// Per probe, the distance to a drop within the carry, not past a railing; once a think a place.
    fn look_round(&mut self, entry: &Snapshot, pose: &Arc<ShipPose>) -> Vec<f64> {
        let seat = snap::int(entry, "seat");
        let pos = snap::vec3(entry, "pos");
        if let Some(known) = self.looked.get(&seat) {
            if self.looked_from[&seat] == pos {
                return known.clone();
            }
        }

        let surface = snap::surface_on(entry, self.piece);
        let edges: Vec<f64> = if self.profile.throw_read > 0.0 {
            // As a shove would send it, over a railing too (BotThrows).
            let body = Struck {
                at: pos,
                surface,
                guarded: false,
            };
            (0..BotFooting::PROBES)
                .map(BotFooting::probe)
                .map(|way| {
                    self.throws
                        .sent_over(&body, way, self.rules.knockback, pose)
                })
                .collect()
        } else {
            let footing = self.footing.borrow();
            (0..BotFooting::PROBES)
                .map(|index| {
                    footing.edge_toward(
                        pos,
                        surface,
                        BotFooting::probe(index),
                        self.carry,
                        pose,
                        false,
                    )
                })
                .collect()
        };
        self.looked_from.insert(seat, pos);
        self.looked.insert(seat, edges.clone());
        edges
    }

    /// Bonuses past which a seat draws a thief no more.
    const PRIZES: usize = 3;

    /// Metres round a seat with nobody else in them, for it to be on its own.
    const LONE_M: f64 = 7.0;

    /// Metres between two seats at blows.
    const BLOWS_M: f64 = 2.0;

    fn draw(&self, seen: &Snapshot, entry: &Snapshot) -> f64 {
        let profile = &self.profile;
        let mut draw = profile.brawl_draw;
        // As last seen: past earshot it looks at a body once a think, and remembers it between.
        if profile.prize_draw > 0.0 {
            let holds = snap::ints(entry, "bonuses").len().min(Self::PRIZES);
            draw += profile.prize_draw * holds as f64;
        }

        if profile.lone_draw > 0.0 && !self.another_within(seen, entry, Self::LONE_M) {
            draw += profile.lone_draw;
        }

        let weak = profile.weak_draw > 0.0
            && (snap::int(entry, "stagger") > 0
                || snap::flag(entry, "exhausted")
                || (snap::int(entry, "action") != PlayerAction::Idle as i32
                    && self.another_within(seen, entry, Self::BLOWS_M)));
        if weak {
            draw += profile.weak_draw;
        }

        draw
    }

    /// A third seat, neither the bot nor `entry`, on its feet near `entry`.
    fn another_within(&self, seen: &Snapshot, entry: &Snapshot, reach: f64) -> bool {
        let pos = snap::vec3(entry, "pos");
        let seat = snap::int(entry, "seat");
        snap::records(seen, "seats").iter().any(|other| {
            let third = snap::int(other, "seat");
            third != self.seat
                && third != seat
                && !snap::flag(other, "out")
                && snap::int(other, "state") != PlayerBody::Swimming as i32
                && snap::vec3(other, "pos").distance_to(pos) < reach
        })
    }

    /// Off everyone on its level within keep_off_m, the nearer the more; zero with none there.
    pub fn away_from_all(&self, seen: &Snapshot, now_pos: Vec3) -> Vec2 {
        let keep = self.profile.keep_off_m;
        let mut away = Vec2::ZERO;
        for entry in snap::records(seen, "seats").iter() {
            if !self.sees_another(entry, PlayerBody::Grounded) {
                continue;
            }

            let off = now_pos - snap::vec3(entry, "pos");
            let level = Vec2::new(off.x, off.z);
            let far = level.length();
            if far < keep && SimMath::abs(off.y) < self.rules.body_height {
                away = away + (level.normalized() * (1.0 - (far / keep)));
            }
        }

        away
    }

    /// Someone nearer the seat than the bot is at it already.
    fn fought(&self, seen: &Snapshot, entry: &Snapshot, distance: f64) -> bool {
        let pos = snap::vec3(entry, "pos");
        snap::records(seen, "seats").iter().any(|other| {
            snap::int(other, "seat") != self.seat
                && snap::int(other, "seat") != snap::int(entry, "seat")
                && !snap::flag(other, "out")
                && snap::int(other, "state") != PlayerBody::Swimming as i32
                && snap::vec3(other, "pos").distance_to(pos) < distance
        })
    }

    pub fn anyone_within(&self, seen: &Snapshot, now_pos: Vec3, reach: f64) -> bool {
        snap::records(seen, "seats").iter().any(|entry| {
            snap::int(entry, "seat") != self.seat
                && snap::int(entry, "state") == PlayerBody::Grounded as i32
                && now_pos.distance_to(snap::vec3(entry, "pos")) < reach
        })
    }

    /// Toward the nearest seat within watch_near_m, seen now; zero for none.
    pub fn nearest_way(&self, seen: &Snapshot, now_pos: Vec3) -> Vec2 {
        let mut nearest = self.profile.watch_near_m;
        let mut way = Vec2::ZERO;
        for entry in snap::records(seen, "seats").iter() {
            if snap::int(entry, "seat") == self.seat
                || snap::flag(entry, "out")
                || snap::int(entry, "state") == PlayerBody::Swimming as i32
                || entry.contains_key(BotView::REMEMBERED)
            {
                continue;
            }

            let off = snap::vec3(entry, "pos") - now_pos;
            if off.length() < nearest {
                nearest = off.length();
                way = Vec2::new(off.x, off.z);
            }
        }

        way
    }

    /// Going at it off the zones it fights over, or before it fights at all.
    pub fn off_perch(&self, entry: Option<&Snapshot>) -> bool {
        let owed = entry.is_some_and(|entry| {
            let seat = snap::int(entry, "seat");
            seat == self.grudge || self.draws.contains_key(&seat)
        });
        if self.holds && !owed {
            return true;
        }

        !owed
            && !self.fights.is_empty()
            && match entry {
                None => true,
                Some(entry) => !self.fights.contains(&self.zone_of(entry)),
            }
    }

    fn zone_of(&self, entry: &Snapshot) -> i32 {
        self.walk_graph.borrow().zone_at(
            snap::vec3(entry, "pos"),
            snap::surface_on(entry, self.piece),
        )
    }

    /// Not itself, and seen now, not remembered.
    fn sees_another(&self, entry: &Snapshot, state: PlayerBody) -> bool {
        snap::int(entry, "seat") != self.seat
            && snap::int(entry, "state") == state as i32
            && !entry.contains_key(BotView::REMEMBERED)
    }

    /// A swimmer within guard_range_m may climb out at the bot's feet; -1 for none.
    pub fn swimmer_near(&self, seen: &Snapshot, my_pos: Vec3) -> i32 {
        let mut nearest = -1;
        let mut best = self.profile.guard_range_m;
        for entry in snap::records(seen, "seats").iter() {
            if !self.sees_another(entry, PlayerBody::Swimming) {
                continue;
            }

            let distance = my_pos.distance_to(snap::vec3(entry, "pos"));
            if distance < best {
                best = distance;
                nearest = snap::int(entry, "seat");
            }
        }

        nearest
    }

    /// A read, not a reaction: the view is reaction_ticks old.
    pub fn threat(&self, seen: &Snapshot, me: &Snapshot) -> Option<Arc<Snapshot>> {
        let mut nearest: Option<Arc<Snapshot>> = None;
        let mut best = f64::INFINITY;
        let my_pos = snap::vec3(me, "pos");
        let surfaces = self.walk_graph.borrow().surfaces();
        let surfaces = surfaces.borrow();
        let mine = Candidate::new(
            self.seat,
            my_pos,
            self.rules.body_radius,
            self.rules.height_at(&surfaces, my_pos),
        );
        for entry in snap::records(seen, "seats").iter() {
            if !self.sees_another(entry, PlayerBody::Grounded) {
                continue;
            }

            let action = snap::int(entry, "action");
            if action == PlayerAction::Active as i32 || action == PlayerAction::Recovery as i32 {
                continue;
            }

            if snap::int(entry, "stagger") > 0 {
                continue;
            }

            let pos = snap::vec3(entry, "pos");
            let theirs = Attempt::new(
                snap::int(entry, "seat"),
                pos,
                self.rules.body_radius,
                Vec2::from_angle(snap::double(entry, "facing")),
            );
            if !ShoveResolver::lands(
                &theirs,
                &mine,
                self.rules.shove_reach,
                self.rules.shove_cone_deg,
                &surfaces,
                self.rules.step_height,
            ) {
                continue;
            }

            let distance = my_pos.distance_squared_to(pos);
            if distance < best {
                best = distance;
                nearest = Some(entry.clone());
            }
        }

        nearest
    }
}
