//! Whom a bot goes at, of the seats it perceives (D10), and which way the drop nearest its
//! target lies. A think looks round each seat within two shoves' carry once, for the water and
//! open drops along each probe direction: target choice weighs how far over a shove would put
//! it, and the line-up reads its target's drop from that same look. Nothing here rolls the
//! bot's stream.
//!
//! Ported from the C# `Ai/BotTargeting.cs`.

use crate::ai::bot_footing::BotFooting;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_view::BotView;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::brawl_rules::BrawlRules;
use crate::match_rules;
use crate::player_state::{PlayerAction, PlayerBody};
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::shove_resolver::{Candidate, ShoveResolver};
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Whom a bot goes at, of the seats it perceives (D10), and which way the drop nearest its target lies. A think looks round each seat within two shoves' carry once, for the water and open drops along each probe direction: target choice weighs how far over a shove would put it, and the line-up reads its target's drop from that same look. Nothing here rolls the bot's stream.
pub struct BotTargeting {
    /// How far a shove carries an unbraced body on a level deck, from the rules: how near a drop a target must stand to be worth lining up.
    pub carry: f64,
    /// The way from the target to the water or unrailed drop within a shove's carry of it, and how far the nearest is, as the last think found them; zero and INF for none.
    pub drop_way: Vec2,
    pub drop_distance: f64,
    seat: i32,
    windup_ticks: i32,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    footing: Shared<BotFooting>,
    walk_graph: Shared<WalkGraph>,
    plays_for: match_rules::MatchGoal,
    /// The zones a survival bot fights over, as the last think found them: its refuge and its highest ground. Empty under the battle royale, where it fights anywhere.
    fights: Vec<i32>,
    /// Whether a survival bot fights nobody yet: until it sees refuge_from of the ship under water, nothing is worth a fight while she still holds them all.
    holds: bool,
    /// Sparring, the seat it has held its shove at, the snapshot tick it began to and the last it did: -1 for none (Spares). And by seat, the snapshot tick until which it lets that seat be (#776).
    sparing: Vec<i32>,
    let_be: IndexMap<i32, i32>,
    /// This think's looks round seats, by seat: where it stood, and how far the water or an open drop is along each probe direction.
    looked_from: IndexMap<i32, Vec3>,
    looked: IndexMap<i32, Vec<f64>>,
}

impl BotTargeting {
    /// playsFor is what the match is played for (MatchRules.MatchGoal).
    /// C# defaults: playsFor = MatchRules.MatchGoal.LastStanding.
    pub fn new(
        seat: i32,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        footing: Shared<BotFooting>,
        walk_graph: Shared<WalkGraph>,
        plays_for: match_rules::MatchGoal,
    ) -> Self {
        let knock = rules.knockback;
        let slowed = rules.stagger_friction * rules.stagger;
        let carry = if slowed >= knock {
            knock * knock / (2.0 * rules.stagger_friction)
        } else {
            ((knock + knock - slowed) * 0.5 * rules.stagger)
                + (SimMath::pow(knock - slowed, 2.0) / (2.0 * rules.ground_friction))
        };
        BotTargeting {
            carry,
            drop_way: Vec2::ZERO,
            drop_distance: f64::INFINITY,
            seat,
            windup_ticks: Ticks::from_seconds(rules.shove_windup),
            profile,
            rules,
            footing,
            walk_graph,
            plays_for,
            fights: Vec::new(),
            holds: false,
            sparing: vec![-1, 0, 0],
            let_be: IndexMap::new(),
            looked_from: IndexMap::new(),
            looked: IndexMap::new(),
        }
    }

    /// The seat to go at, kept the one it goes at now: of those it perceives on their feet, in a zone it can reach — but a room whose floor stands within climb_margin_m of the sea — scored by how near — against the nearest — and by king_of_hill_bias how high they stand, against the lowest and the highest; that bias tapered by crowd_taper while crowd_seats or more stand in perch, the highest zone it can reach. By exposure_weight, one within two shoves' carry scores by how far over a shove would put it; by crowd_aversion, one nearer another seat than the bot scores less. kept stays unless another beats it by the hysteresis; ties go to the lower seat. -1 for none. Under survival, once it sees the share under of her deck area reach refuge_from, it fights over refuge and perch: while anyone stands in them, only those are weighed — before that, nobody is fought (OffPerch). A seat it lets be (Spares) is none of them.
    /// C# defaults: refuge = WalkGraph.None, under = 0.0.
    #[allow(clippy::too_many_arguments)]
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        perch: i32,
        kept: i32,
        refuge: i32,
        under: f64,
    ) -> i32 {
        self.fights.clear();
        self.holds =
            self.plays_for == match_rules::MatchGoal::Survival && under < self.profile.refuge_from;
        if self.plays_for == match_rules::MatchGoal::Survival && !self.holds {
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

    /// Sparring with a spar margin, whether a shove from a point would land on a seat in a snapshot — one lands says it lands on — with the water, an open drop or a railing it could go over within that margin the way the shove sends it, straight away from the bot: from where it was seen, or from where its seen velocity carries it by the time the shove lands. Held for victim's sake — not a bystander's — for spar_patience_s running, no break of more than two thinks, it lets that seat be for spar_release_s (#776): Choose() passes it over.
    pub fn spares(
        &mut self,
        seen: &Snapshot,
        my_pos: Vec3,
        victim: &Snapshot,
        lands: &dyn Fn(&Snapshot) -> bool,
        spar: f64,
        pose: &Arc<ShipPose>,
    ) -> bool {
        let lag =
            (self.profile.reaction_ticks + self.windup_ticks) as f64 * Ticks::SECONDS_PER_TICK;
        for entry in snap::records(seen, "seats").iter() {
            if snap::int(entry, "seat") == self.seat || !lands(entry) {
                continue;
            }

            let seen_at = snap::vec3(entry, "pos");
            let vel = snap::vec3(entry, "vel");
            let places = [seen_at, seen_at + (Vec3::new(vel.x, 0.0, vel.z) * lag)];
            for at in places {
                let way = Vec2::new(at.x - my_pos.x, at.z - my_pos.z).normalized();
                let edge = self.footing.borrow().edge_toward(
                    at,
                    snap::int(entry, "surface"),
                    way,
                    spar,
                    pose,
                    true,
                );
                if edge < f64::INFINITY {
                    if snap::int(entry, "seat") == snap::int(victim, "seat") {
                        self.held_fire(snap::int(victim, "seat"), snap::int(seen, "tick"));
                    }

                    return true;
                }
            }
        }

        false
    }

    /// Sparring no more, it lets no seat be: whoever it let be is fought again.
    pub fn let_none_be(&mut self) {
        self.let_be.clear();
        self.sparing[0] = -1;
    }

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

    /// Each of the candidates' scores as Choose() has them — span holds the nearest distance, the lowest and highest height and the king-of-hill bias — but -INF for one that could not beat the best fully exposed: every score but for exposure comes first, and the most exposure could add to it, so such a seat is never looked round. kept's is always whole.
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

        let surface = snap::int(entry, "surface");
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

    /// Whether a survival bot would be going at an entry — a seat of the snapshot, or none — off the zones it fights over, or before it fights at all (Choose); never under the battle royale.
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
        self.walk_graph
            .borrow()
            .zone_at(snap::vec3(entry, "pos"), snap::int(entry, "surface"))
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

    /// The nearest seat whose shove would land on the bot as things stand and that could be winding one up: seen in a windup or a charge, or idle and able to start one. The view is reaction_ticks old, so this is a read, never a reaction to a quick windup — that has landed before the bot could see it. None when there is none.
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
            if !ShoveResolver::lands(
                pos,
                self.rules.body_radius,
                Vec2::from_angle(snap::double(entry, "facing")),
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
