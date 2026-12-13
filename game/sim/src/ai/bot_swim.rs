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
use crate::surfaces::Surfaces;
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
}

impl BotSwim {
    pub const PROBES: i32 = 8;

    /// Metres between the open-water points tried for a way round.
    pub const SWIM_LEG: f64 = 1.5;

    /// Metres, well past what single-precision points can round a ring's leg by.
    pub const RING_SLACK: f64 = 0.001;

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
        }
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

    fn find_out(&mut self, reach: f64, now_pos: Vec3, pose: &Arc<ShipPose>) {
        self.via = Vec3::INF;
        self.legs = Vec::new();
        self.way_out = self.surfaces.borrow().nearest_climb(
            now_pos,
            pose,
            &self.rules,
            reach,
            self.climb_reach,
            0.0,
        );
        if self.way_out.is_some() {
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
        for ring in 1..4 {
            // Its leg alone as long as the best, no point of this ring or past finds a shorter.
            if (Self::SWIM_LEG * ring as f64) - Self::RING_SLACK >= best {
                break;
            }

            for index in 0..Self::PROBES {
                let direction = Vec2::from_angle(SimMath::TAU * index as f64 / Self::PROBES as f64);
                let point = now_pos
                    + (Vec3::new(direction.x, 0.0, direction.y) * Self::SWIM_LEG * ring as f64);
                if !surfaces.line_of_sight(now_pos + eye, point + eye, pose) {
                    continue;
                }

                let leg = now_pos.distance_to(point);
                let probe = (((ring - 1) * Self::PROBES) + index) as usize;
                let tried = if again { self.tried[probe] } else { 0.0 };
                let climb = surfaces.nearest_climb(
                    point,
                    pose,
                    &self.rules,
                    within - leg,
                    self.climb_reach,
                    tried,
                );
                self.tried[probe] = SimMath::max(tried, within - leg);
                let Some(climb) = climb else {
                    continue;
                };
                if leg + point.distance_to(climb.stand) >= best {
                    continue;
                }

                best = leg + point.distance_to(climb.stand);
                self.way_out = Some(climb);
                self.via = point;
            }
        }

        self.way_out.is_some()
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
