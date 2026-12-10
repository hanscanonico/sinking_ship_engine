//! Whom a bot goes at, of the seats it perceives, and which way the drop nearest its target lies. A
//! think looks round each seat within two shoves' carry once, for both target choice and the
//! line-up. Nothing here rolls the bot's stream.

use crate::ai::bot_footing::BotFooting;
use crate::ai::bot_profile::BotProfile;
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

/// What a think found the bot fights over: its highest ground (perch) and its refuge, zones of
/// the walk graph, and how much of her is under (refuge_from reads it).
#[derive(Clone, Copy, Debug)]
pub struct Stakes {
    pub perch: i32,
    pub refuge: i32,
    pub under: f64,
}

/// Whom a bot goes at, and the drops round the seats it perceives.
pub struct BotTargeting {
    /// How far a shove carries an unbraced body on a level deck, from the rules: how near a drop a target must stand to be worth lining up.
    pub carry: f64,
    /// The way from the target to the water or unrailed drop within a shove's carry of it, and how far the nearest is, as the last think found them; zero and INF for none.
    pub drop_way: Vec2,
    pub drop_distance: f64,
    seat: i32,
    /// The piece of her its floors are of: a seat on another stands on surfaces of its own.
    piece: i32,
    windup_ticks: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    footing: Shared<BotFooting>,
    walk_graph: Shared<WalkGraph>,
    /// The zones it fights over, as the last think found them: its refuge and its highest ground — every match is played for survival (ADR 0056). Empty while it holds.
    fights: Vec<i32>,
    /// Whether it fights nobody yet: until it sees refuge_from of the ship under water, nothing is worth a fight while she still holds them all.
    holds: bool,
    /// Sparring, the seat it has held its shove at, the snapshot tick it began to and the last it did: -1 for none (Spares). And by seat, the snapshot tick until which it lets that seat be.
    sparing: Vec<i32>,
    let_be: IndexMap<i32, i32>,
    /// This think's looks round seats, by seat: where it stood, and how far the water or an open drop is along each probe direction.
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
        BotTargeting {
            carry: Self::carry_down(&rules, 0.0),
            drop_way: Vec2::ZERO,
            drop_distance: f64::INFINITY,
            seat,
            piece,
            windup_ticks: Ticks::from_seconds(rules.shove_windup),
            profile,
            rules,
            footing,
            walk_graph,
            fights: Vec::new(),
            holds: false,
            sparing: vec![-1, 0, 0],
            let_be: IndexMap::new(),
            looked_from: IndexMap::new(),
            looked: IndexMap::new(),
        }
    }

    /// The seat to go at, -1 for none: of those on their feet it can reach, scored by nearness,
    /// height, exposure and crowd aversion; `kept` stays unless beaten by the hysteresis, ties to
    /// the lower seat. Past refuge_from it fights only over the stakes; spared seats never.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        stakes: Stakes,
        kept: i32,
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

        self.looked_from.clear();
        self.looked.clear();
        let my_pos = snap::vec3(me, "pos");
        let tick = snap::int(seen, "tick");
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

    /// Sparring, whether a shove looking so could send a seat at water, an open drop or a railing
    /// within the spar margin: by the look or the autoaim's cone either side of it, further down a
    /// deck that pulls (carry_down); and any shove past the stand limit. Held, it tells held_fire.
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

        // The sim turns a shove on the nearest seat within its autoaim's cone of the look, and
        // sends that way whoever its cone then holds: any way in the cone, on any seat so near.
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

    /// How far a shove carries an unbraced body straight down a deck that pulls it so hard, in m/s²: through its stagger, then to a stop on its feet. Carry on a level one, more the steeper she lies.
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

    /// Sparring no more, it lets no seat be: whoever it let be is fought again.
    pub fn let_none_be(&mut self) {
        self.let_be.clear();
        self.sparing[0] = -1;
    }

    /// A shove held at a victim: held spar_patience_s running (no break over two thinks), it lets that seat be for spar_release_s — choose() passes it over.
    fn held_fire(&mut self, at_seat: i32, tick: i32) {
        if self.sparing[0] != at_seat || tick - self.sparing[2] > self.profile.think_period * 2 {
            self.sparing = vec![at_seat, tick, tick];
            return;
        }

        self.sparing[2] = tick;
        if tick - self.sparing[1] >= Ticks::from_seconds(self.profile.spar_patience_s) {
            self.let_be.insert(
                at_seat,
                tick + Ticks::from_seconds(self.profile.spar_release_s),
            );
            self.sparing[0] = -1;
        }
    }

    /// Each candidate's score as choose() has it, but -INF for one that could not beat the best
    /// even fully exposed, so it is never looked round. `kept`'s is always whole.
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

            let base_score = ((1.0 - bias) * near) + (bias * high);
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

        // Highest bound first; equal bounds in their own order — whichever of two goes
        // first, both are looked round or neither is.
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

    /// The way from a mark to the water or unrailed drop within a shove's carry of it — every probe that meets one, the nearer the more — and how far the nearest is, into DropWay and DropDistance; zero and INF for none.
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

    /// How far over a shove would put the seat an entry describes: 1 with the water or an open drop right behind it, down to 0 at the carry or past a railing; braced, the profile's braced_exposure of that.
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

    /// How far the water or an open drop is along each probe direction from the seat an entry describes, within the carry and not past a railing — looked once a think for each place.
    fn look_round(&mut self, entry: &Snapshot, pose: &Arc<ShipPose>) -> Vec<f64> {
        let seat = snap::int(entry, "seat");
        let pos = snap::vec3(entry, "pos");
        if let Some(known) = self.looked.get(&seat) {
            if self.looked_from[&seat] == pos {
                return known.clone();
            }
        }

        let surface = snap::surface_on(entry, self.piece);
        let edges: Vec<f64> = {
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

    /// Whether another seat stands nearer the seat an entry describes than the bot, a distance off it, does: someone better placed is at it already.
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

    /// Whether it would be going at an entry — a seat of the snapshot, or none — off the zones it fights over, or before it fights at all (Choose).
    pub fn off_perch(&self, entry: Option<&Snapshot>) -> bool {
        if self.holds {
            return true;
        }

        !self.fights.is_empty()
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

    /// The nearest seat seen in the sea within guard_range_m of a point, or -1: one there may climb out at the bot's feet.
    pub fn swimmer_near(&self, seen: &Snapshot, my_pos: Vec3) -> i32 {
        let mut nearest = -1;
        let mut best = self.profile.guard_range_m;
        for entry in snap::records(seen, "seats").iter() {
            if snap::int(entry, "seat") == self.seat
                || snap::int(entry, "state") != PlayerBody::Swimming as i32
                || entry.contains_key(BotView::REMEMBERED)
            {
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

    /// The nearest seat whose shove would land on the bot and that could be winding one up (seen in
    /// a windup or charge, or idle and able to). A read, not a reaction: the view is reaction_ticks
    /// old.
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
            if snap::int(entry, "seat") == self.seat
                || snap::int(entry, "state") != PlayerBody::Grounded as i32
                || entry.contains_key(BotView::REMEMBERED)
            {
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
