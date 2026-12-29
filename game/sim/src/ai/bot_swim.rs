//! Where a bot in the sea swims; nothing here rolls the bot's stream.

use crate::ai::bot_pockets::BotPockets;
use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::{ClimbAsked, Surfaces};
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// In a pocket it waits till its meter is down to the swim on plus its lag; none past its meter.
pub struct BotSwim {
    pub way_out: Option<surfaces::Climb>,
    /// Open water round a wall, the next portal out of a flooded room, or a pocket; INF for none.
    pub via: Vec3,
    pub waiting: bool,
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    rules: Arc<BrawlRules>,
    eye_height: f64,
    pockets: BotPockets,
    /// Cold meter kept in hand in a pocket for what drains between looks and while its view lags.
    lag: f64,
    legs: Vec<walk_graph::Portal>,
    /// The pocket's cell it set out from, or -1: once it goes, it goes.
    leaving: i32,
    /// Per point `round` tries, the reach already asked: a second round asks only past it.
    tried: Vec<f64>,
    climb_reach: f64,
    /// Where its strokes last got it anywhere, since which tick, and the last tick it swam.
    got_to: Vec3,
    presses_from: i32,
    pressed_at: i32,
    /// To and fro between two answers: the place, and since which tick.
    paces_at: Vec3,
    paces_from: i32,
    /// Seen with nothing between: held to when a corner hides it a stroke on (ADR 0601).
    swims_at: Option<surfaces::Climb>,
    /// Where it pressed in vain, each with the tick till which it lets it be.
    barred: Vec<(Vec3, i32)>,
    /// The surface it left for the swim, or NONE, and the tick till which it swims on from it.
    left: (i32, i32),
}

impl BotSwim {
    pub const PROBES: i32 = 8;

    /// A climb starts the tick it is touched, or a second late after a fall back in.
    const VAIN_TICKS: i32 = Ticks::RATE;
    const BARRED_TICKS: i32 = Ticks::RATE * 8;

    /// Body's radii round one place, and the ticks of strokes in it, that are pacing (ADR 0601).
    const PACES: f64 = 5.0;
    const PACES_TICKS: i32 = Ticks::RATE * 3;

    /// Metres between the open-water points tried for a way round.
    const SWIM_LEG: f64 = 1.5;

    /// Metres, well past what single-precision points can round a ring's leg by.
    const RING_SLACK: f64 = 0.001;

    pub fn new(
        walk_graph: Shared<WalkGraph>,
        rules: Arc<BrawlRules>,
        profile: Arc<BotProfile>,
    ) -> Self {
        let surfaces = walk_graph.borrow().surfaces();
        let pockets = BotPockets::new(surfaces.clone(), Arc::clone(&rules), profile.eye_height_m);
        let lag = (profile.reaction_ticks + Ticks::RATE) as f64
            * Ticks::SECONDS_PER_TICK
            * rules.pocket_cold_rate;
        BotSwim {
            way_out: None,
            via: Vec3::INF,
            waiting: false,
            surfaces,
            walk_graph,
            rules,
            eye_height: profile.eye_height_m,
            pockets,
            lag,
            legs: Vec::new(),
            leaving: -1,
            tried: vec![0.0; (Self::PROBES * 3) as usize],
            climb_reach: 0.0,
            got_to: Vec3::INF,
            presses_from: 0,
            pressed_at: 0,
            paces_at: Vec3::INF,
            paces_from: 0,
            swims_at: None,
            barred: Vec::new(),
            left: (Surfaces::NONE, 0),
        }
    }

    /// Off a dry place for a better one: not up it again at once, unless the cold turns it back.
    pub fn leaves(&mut self, surface: i32, tick: i32) {
        self.left = (surface, tick + Self::BARRED_TICKS);
    }

    /// Through `via` first; INF when it waits or found nowhere.
    pub fn goal(&self) -> Vec3 {
        if self.waiting {
            return Vec3::INF;
        }

        if self.via != Vec3::INF {
            return self.via;
        }

        match &self.way_out {
            Some(climb) => climb.aim,
            None => Vec3::INF,
        }
    }

    /// Straight, else round, else a pocket, else round within a whole meter, else the graph ashore.
    pub fn find(&mut self, cold: f64, now_pos: Vec3, pose: &Arc<ShipPose>, mine: &Arc<SeatRules>) {
        let cold = cold / mine.sea_cold_rate;
        self.climb_reach = mine.climb_reach;
        let speed = self.rules.swim_speed * mine.swim_pace;
        let reach = cold * speed;
        let height = self.rules.height_at(&self.surfaces.borrow(), now_pos);
        let head = now_pos + (Vec3::UP * self.rules.head_height_height(height));
        self.waiting = false;
        self.pockets.look(now_pos, pose);
        self.find_out(reach, now_pos, pose);
        if !pose.in_pocket(head) || pose.cell_at(head) == self.leaving {
            return;
        }

        self.leaving = -1;
        if self.way_out.is_some() && self.via == Vec3::INF {
            return;
        }

        let cost = self.length(now_pos, pose) / speed;
        self.waiting = cold > cost + self.lag || cost > cold;
        if !self.waiting {
            self.leaving = pose.cell_at(head);
        }
    }

    /// Whether, pressing on somewhere (`presses`), it is held off it (ADR 0598).
    pub fn gets_nowhere(&mut self, now_pos: Vec3, tick: i32, presses: bool) -> bool {
        self.barred.retain(|&(_, until)| until > tick);
        if self.left.1 <= tick {
            self.left.0 = Surfaces::NONE;
        }

        let radius = self.rules.body_radius;
        let anew = !presses || tick - self.pressed_at > 1;
        if anew {
            self.swims_at = None;
        }

        if anew || now_pos.distance_to(self.got_to) >= radius {
            self.got_to = now_pos;
            self.presses_from = tick;
        }

        if anew || now_pos.distance_to(self.paces_at) >= radius * Self::PACES {
            self.paces_at = now_pos;
            self.paces_from = tick;
        }

        self.pressed_at = tick;
        if tick - self.paces_from >= Self::PACES_TICKS {
            self.paces_from = tick;
            // The first leg of its way changes with every stroke: the way out itself is let be.
            if let Some(climb) = &self.way_out {
                self.barred.push((climb.aim, tick + Self::BARRED_TICKS));
            }

            return true;
        }

        let nowhere = tick - self.presses_from >= Self::VAIN_TICKS;
        if nowhere {
            self.presses_from = tick;
        }

        nowhere
    }

    /// Where it swims to: another way out is looked for.
    pub fn lets_be(&mut self, tick: i32) {
        self.barred.push((self.goal(), tick + Self::BARRED_TICKS));
    }

    fn find_out(&mut self, reach: f64, now_pos: Vec3, pose: &Arc<ShipPose>) {
        if reach < self.rules.cold_meter * self.rules.swim_speed * 0.5 {
            self.left.0 = Surfaces::NONE;
        }

        self.look_for(reach, now_pos, pose);

        // Every way let be: the first of them again, rather than none.
        let lets_be = !self.barred.is_empty() || self.left.0 != Surfaces::NONE;
        if self.way_out.is_none() && self.via == Vec3::INF && lets_be {
            self.left.0 = Surfaces::NONE;
            self.barred.clear();
            self.look_for(reach, now_pos, pose);
        }
    }

    fn look_for(&mut self, reach: f64, now_pos: Vec3, pose: &Arc<ShipPose>) {
        self.via = Vec3::INF;
        self.legs = Vec::new();
        let but: Vec<Vec3> = self.barred.iter().map(|&(at, _)| at).collect();
        let asked = ClimbAsked {
            within: reach,
            climb_reach: self.climb_reach,
            tried: 0.0,
            but: &but,
            but_on: self.left.0,
        };
        let seen = self
            .surfaces
            .borrow()
            .nearest_climb_but(now_pos, pose, &self.rules, &asked);
        let far = |climb: &surfaces::Climb| Self::across(now_pos, climb.stand);
        let kept = self.swims_at.take().filter(|kept| {
            far(kept) < seen.as_ref().map_or(reach, far)
                && kept.surface != self.left.0
                && !but
                    .iter()
                    .any(|at| kept.aim.distance_to(*at) < ClimbAsked::BY_IT)
        });
        self.way_out = kept.or(seen);
        if self.way_out.is_some() {
            self.swims_at.clone_from(&self.way_out);
            return;
        }

        if self.round(reach, now_pos, pose, false) {
            return;
        }

        self.via = self.pockets.nearest(now_pos, reach, pose);
        if self.via != Vec3::INF {
            return;
        }

        if self.round(
            self.rules.cold_meter * self.rules.swim_speed,
            now_pos,
            pose,
            true,
        ) {
            return;
        }

        let sea = Vec3::new(now_pos.x, pose.water_height(now_pos), now_pos.z);
        let bottom = self.surfaces.borrow().landing(sea, Surfaces::NONE);
        let mut graph = self.walk_graph.borrow_mut();
        self.legs = graph.way_ashore(now_pos, bottom, pose);
        if let Some(leg) = self.legs.first() {
            self.via = graph.toward(leg, now_pos, bottom);
        }
    }

    fn round(&mut self, within: f64, now_pos: Vec3, pose: &Arc<ShipPose>, again: bool) -> bool {
        let eye = Vec3::UP * self.eye_height;
        let mut best = f64::INFINITY;
        let surfaces = self.surfaces.clone();
        let surfaces = surfaces.borrow();
        let but: Vec<Vec3> = self.barred.iter().map(|&(at, _)| at).collect();
        for ring in 1..4 {
            // Its leg alone as long as the best, no point of this ring or past finds a shorter.
            if (Self::SWIM_LEG * ring as f64) - Self::RING_SLACK >= best {
                break;
            }

            for index in 0..Self::PROBES {
                let direction = Vec2::from_angle(SimMath::TAU * index as f64 / Self::PROBES as f64);
                let point = now_pos
                    + (Vec3::new(direction.x, 0.0, direction.y) * Self::SWIM_LEG * ring as f64);
                let (height, step) = (self.rules.body_height, self.rules.step_height);
                if !surfaces.line_of_sight(now_pos + eye, point + eye, pose)
                    || surfaces.blocked(now_pos, point, height, step)
                    || but
                        .iter()
                        .any(|at| point.distance_to(*at) < Self::SWIM_LEG * 0.5)
                {
                    continue;
                }

                let leg = now_pos.distance_to(point);
                let probe = (((ring - 1) * Self::PROBES) + index) as usize;
                let tried = if again { self.tried[probe] } else { 0.0 };
                let asked = ClimbAsked {
                    within: within - leg,
                    climb_reach: self.climb_reach,
                    tried,
                    but: &but,
                    but_on: self.left.0,
                };
                let climb = surfaces.nearest_climb_but(point, pose, &self.rules, &asked);
                self.tried[probe] = SimMath::max(tried, within - leg);
                let Some(climb) = climb else {
                    continue;
                };
                if leg + point.distance_to(climb.stand) >= best
                    || self.over_a_drop(&surfaces, now_pos, point, pose)
                {
                    continue;
                }

                best = leg + point.distance_to(climb.stand);
                self.way_out = Some(climb);
                self.via = point;
            }
        }

        self.way_out.is_some()
    }

    /// A body's breadth of the way passes a hold or a stairwell still dry: it falls in (ADR 0601).
    fn over_a_drop(&self, surfaces: &Surfaces, from: Vec3, to: Vec3, pose: &ShipPose) -> bool {
        let radius = self.rules.body_radius;
        let way = Vec2::new(to.x - from.x, to.z - from.z);
        let along = way.normalized() * radius;
        let steps = SimMath::ceil_to_int(way.length() / radius);
        (1..=steps).any(|step| {
            let middle = Vec2::new(from.x, from.z) + (along * f64::from(step));
            [-1.0, 0.0, 1.0].iter().any(|side| {
                let at = middle + (Vec2::new(-along.y, along.x) * *side);
                let over = Vec3::new(at.x, from.y + self.rules.step_height, at.y);
                let floor = surfaces.landing(over, Surfaces::NONE);
                floor != Surfaces::NONE && {
                    let bed = over.with_y(surfaces.height_at(floor, over));
                    bed.y < from.y && pose.above_water_held(bed) > 0.0
                }
            })
        })
    }

    fn length(&self, now_pos: Vec3, pose: &ShipPose) -> f64 {
        let mut from = now_pos;
        let mut length = 0.0;
        if self.via != Vec3::INF {
            length += Self::across(from, self.via);
            from = self.via;
        }

        if let Some(climb) = &self.way_out {
            return length + Self::across(from, climb.stand);
        }

        for leg in &self.legs {
            for point in [leg.entry, leg.exit] {
                if point.y > pose.water_height(point) - self.climb_reach {
                    return length + Self::across(from, point);
                }
            }
        }

        length
    }

    fn across(a: Vec3, b: Vec3) -> f64 {
        Vec2::new(a.x, a.z).distance_to(Vec2::new(b.x, b.z))
    }
}
