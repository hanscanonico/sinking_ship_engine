//! A bot's edge margin and footing, asked under the pose handed in; it remembers no tick.

use crate::ai::bot_view::BotView;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces::ObstacleBody;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct Margin<'a> {
    pub my_pos: Vec3,
    pub my_surface: i32,
    pub pose: &'a Arc<ShipPose>,
    pub mark: Option<&'a Snapshot>,
    pub stair_ahead: Vec2,
    pub heed_drops: bool,
    pub beyond: f64,
}

pub struct BotFooting {
    /// Metres kept from water and open edges: the profile's, less once few dry decks are left.
    pub margin: f64,
    /// False only wading out (BotRefuge.WadeOut): then only open edges are dangers.
    pub heed_water: bool,
    /// By what its view shows it holding and its bonus (Sure's grip angle); shared ones till set.
    pub seat_rules: Arc<SeatRules>,
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    rules: Arc<BrawlRules>,
    /// The profile's edge margin, whatever the late game makes of `margin`.
    look_ahead: f64,
    /// Seconds to find the deck carrying it at an edge: its view's lag and the wait for a think.
    lag_s: f64,
    /// Metres of water over its floor, as its view shows it (`stand`); 0 dry.
    wading: f64,
}

impl BotFooting {
    pub const PROBES: i32 = 8;

    /// In probe steps: straight first, then a step either way, then two.
    const TURNS: [i32; 5] = [0, 1, -1, 2, -2];

    /// C#'s lagS defaults to 0.
    pub fn new(
        surfaces: Shared<Surfaces>,
        walk_graph: Shared<WalkGraph>,
        rules: Arc<BrawlRules>,
        edge_margin: f64,
        lag_s: f64,
    ) -> Self {
        assert!(
            Shared::ptr_eq(&surfaces, &walk_graph.borrow().surfaces()),
            "a footing reads its walk graph's surfaces"
        );
        let seat_rules = Arc::new(SeatRules::of(&rules, None, None));
        BotFooting {
            margin: edge_margin,
            heed_water: true,
            seat_rules,
            surfaces,
            walk_graph,
            rules,
            look_ahead: edge_margin,
            lag_s,
            wading: 0.0,
        }
    }

    /// The water over its floor in its view's pose, for its grip (`slides`); set as it decides.
    pub fn stand(&mut self, feet: Vec3, surface: i32, pose: &Arc<ShipPose>) {
        self.wading = 0.0;
        let surfaces = self.surfaces.borrow();
        if surface != Surfaces::NONE && surfaces.wet(feet, pose) {
            self.wading = pose.water_height(feet) - surfaces.height_at(surface, feet);
        }
    }

    /// Past its own grip angle, lower when wet (BrawlRules.WetAngle): idle, it is pulled downhill.
    pub fn slides(&self, pose: &Arc<ShipPose>) -> bool {
        pose.slope_deg()
            > self
                .rules
                .wet_angle(self.seat_rules.grip_angle_deg, self.wading)
    }

    /// Past the stand limit, within the brace's hold, both wet as its floor (ADR 0106).
    pub fn scrambles(&self, pose: &Arc<ShipPose>) -> bool {
        let slope = pose.slope_deg();
        slope
            > self
                .rules
                .wet_angle(self.seat_rules.stand_limit_deg, self.wading)
            && slope <= self.rules.wet_angle(self.rules.brace_holds_to, self.wading)
    }

    /// How far downhill it is carried over its lag before it notices (BrawlRules.IdleSlide on top).
    pub fn slide_reach(&self, pose: &Arc<ShipPose>, my_vel: Vec3) -> f64 {
        if !self.slides(pose) {
            return 0.0;
        }

        let gravity = pose.ship_gravity(self.rules.gravity);
        let downhill = Vec2::new(gravity.x, gravity.z).normalized();
        let speed = SimMath::max(Vec2::new(my_vel.x, my_vel.z).dot(downhill), 0.0);
        (speed + (0.5 * self.rules.idle_slide(pose.slope_deg()) * self.lag_s)) * self.lag_s
    }

    /// At the margin only: further out a narrow deck's high edge balances it (a Sure bot at 40°).
    pub fn slipping(
        &self,
        my_pos: Vec3,
        my_vel: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        mark: Option<&Snapshot>,
    ) -> bool {
        if !self.slides(pose) {
            return false;
        }

        let gravity = pose.ship_gravity(self.rules.gravity);
        let downhill = Vec2::new(gravity.x, gravity.z);
        let beyond = self.slide_reach(pose, my_vel);
        let outs: &[f64] = if beyond > 0.0 { &[0.0, beyond] } else { &[0.0] };
        for &past in outs {
            let margin = Margin {
                my_pos,
                my_surface,
                pose,
                mark,
                stair_ahead: Vec2::ZERO,
                heed_drops: true,
                beyond: past,
            };
            let push = Self::away(&self.dangers(&margin));
            if push != Vec2::ZERO && push.dot(downhill) < 0.0 {
                return true;
            }
        }

        false
    }

    /// Past the grip angle, uphill of it first: the target slides on after its stagger (#341).
    pub fn approach(&self, my_pos: Vec3, target_pos: Vec3, pose: &Arc<ShipPose>) -> Vec3 {
        if pose.slope_deg() <= self.rules.grip_angle_deg {
            return target_pos;
        }

        let gravity = pose.ship_gravity(self.rules.gravity);
        let uphill = -Vec3::new(gravity.x, 0.0, gravity.z).normalized();
        if (my_pos - target_pos).dot(uphill) >= 0.0 {
            return target_pos;
        }

        target_pos + (uphill * ((self.rules.body_radius * 2.0) + self.rules.shove_reach))
    }

    pub fn probe(index: i32) -> Vec2 {
        Vec2::from_angle(SimMath::TAU * index as f64 / Self::PROBES as f64)
    }

    /// Shorter the more they balance out: a stair dropping either side pushes off the nearer.
    pub fn away(dangers: &[Vec2]) -> Vec2 {
        let mut push = Vec2::ZERO;
        for &danger in dangers {
            push = push - danger;
        }

        push.limit_length(1.0)
    }

    /// C# defaults: heedDrops = true, beyond = 0.
    pub fn dangers(&self, margin: &Margin<'_>) -> Vec<Vec2> {
        (0..Self::PROBES)
            .map(Self::probe)
            .filter(|&direction| self.danger_toward(margin, direction))
            .collect()
    }

    /// Metres deeper than where it stands in water that is still no danger to it (ADR 0228).
    const DEEPER: f64 = 0.1;

    /// Past the shallows itself, and that ahead no deeper by Deeper: no more a danger than here.
    fn as_deep(my_pos: Vec3, probe: Vec3, pose: &ShipPose) -> bool {
        let mine = pose.above_water(my_pos);
        mine < -WalkGraph::SHALLOW && pose.above_water(probe) >= mine - Self::DEEPER
    }

    /// Up on a floor a step over it: from a stair's last treads a deck awash reads too deep to wade.
    fn stepped_up(&self, surfaces: &Surfaces, probe: Vec3) -> Vec3 {
        let on = surfaces.under(probe, self.rules.step_height, Surfaces::NONE);
        if on == Surfaces::NONE {
            return probe;
        }

        let floor = Self::feet_on(surfaces, on, probe);
        probe.with_y(SimMath::max(probe.y, floor))
    }

    /// Even a step down: a trench is an edge. Safe past a railing or lined up for a shove.
    pub fn danger_toward(&self, margin: &Margin<'_>, direction: Vec2) -> bool {
        let Margin {
            my_pos,
            my_surface,
            pose,
            mark,
            stair_ahead,
            heed_drops,
            beyond,
        } = *margin;
        let probe = my_pos + (Vec3::new(direction.x, 0.0, direction.y) * (self.margin + beyond));
        let surfaces = self.surfaces.borrow();
        let drowns = |feet: Vec3| surfaces.wet(feet + (Vec3::UP * WalkGraph::SHALLOW), pose);
        if self.heed_water
            && drowns(probe)
            && drowns(self.stepped_up(&surfaces, probe))
            && !Self::as_deep(my_pos, probe, pose)
        {
            let guarding = mark.is_some_and(|mark| snap::int(mark, "climb") > 0);
            return !(guarding && self.lined_up(my_pos, probe, mark));
        }

        heed_drops
            && direction.dot(stair_ahead) <= 0.0
            && surfaces.drops(my_pos, probe, self.rules.step_height)
            && !surfaces.railed(my_pos, probe, my_surface, &self.rules)
            && !self.lined_up(my_pos, probe, mark)
    }

    /// Railed or not (a step along a railing may bring a gap in): worth probing till next think.
    pub fn danger_within(&self, my_pos: Vec3, pose: &Arc<ShipPose>, reach: f64) -> bool {
        let surfaces = self.surfaces.borrow();
        (0..Self::PROBES).map(Self::probe).any(|direction| {
            let probe = my_pos + (Vec3::new(direction.x, 0.0, direction.y) * reach);
            surfaces.wet(probe, pose) || surfaces.drops(my_pos, probe, self.rules.step_height)
        })
    }

    pub fn water_near(&self, my_pos: Vec3, pose: &Arc<ShipPose>) -> bool {
        let surfaces = self.surfaces.borrow();
        (0..Self::PROBES).map(Self::probe).any(|direction| {
            surfaces.wet(
                my_pos + (Vec3::new(direction.x, 0.0, direction.y) * self.margin),
                pose,
            )
        })
    }

    /// INF for none, a wall first, or a railing first unless `through_railings`.
    pub fn edge_toward(
        &self,
        from: Vec3,
        surface: i32,
        direction: Vec2,
        reach: f64,
        pose: &Arc<ShipPose>,
        through_railings: bool,
    ) -> f64 {
        let surfaces = self.surfaces.borrow();
        let stride = self.rules.body_radius * 2.0;
        let mut feet = from.y;
        let mut walked = vec![surface];
        for index in 1..SimMath::ceil_to_int(reach / stride) + 1 {
            let along = SimMath::min(index as f64 * stride, reach);
            let at = (from + (Vec3::new(direction.x, 0.0, direction.y) * along)).with_y(feet);
            let under = if surfaces.wet(at, pose) {
                Surfaces::NONE
            } else {
                surfaces.under(at, self.rules.step_height, Surfaces::NONE)
            };
            if under != Surfaces::NONE {
                feet = Self::feet_on(&surfaces, under, at);
                if !walked.contains(&under) {
                    walked.push(under);
                }

                continue;
            }

            let height = self.rules.height_at(&surfaces, from);
            if surfaces.blocked(from, at, height, self.rules.step_height)
                || (!through_railings
                    && walked
                        .iter()
                        .any(|&on| surfaces.railed(from, at, on, &self.rules)))
            {
                return f64::INFINITY;
            }

            return along;
        }

        f64::INFINITY
    }

    /// A step at a time: a stair's top is a deck to walk onto, not a wall.
    pub fn feet_at(&self, from: Vec3, to: Vec3) -> f64 {
        let surfaces = self.surfaces.borrow();
        let start = Vec2::new(from.x, from.z);
        let end = Vec2::new(to.x, to.z);
        let samples = SimMath::max_i32(
            1,
            SimMath::ceil_to_int(start.distance_to(end) / self.rules.step_height),
        );
        let mut feet = from.y;
        for index in 1..samples + 1 {
            let at = start.lerp(end, index as f64 / samples as f64);
            let point = Vec3::new(at.x, feet, at.y);
            let surface = surfaces.under(point, self.rules.step_height, Surfaces::NONE);
            if surface == Surfaces::NONE {
                break;
            }

            feet = Self::feet_on(&surfaces, surface, point);
        }

        feet
    }

    /// As the sim holds a body's: on a roof unrounded they are in the room under it, and its water.
    pub fn feet_on(surfaces: &Surfaces, surface: i32, at: Vec3) -> f64 {
        SimMath::round_to_single(surfaces.height_at(surface, at))
    }

    /// As the sim asks it of a body on its feet, which ducks under what it can crawl under.
    pub fn walled(&self, point: Vec3) -> bool {
        self.surfaces.borrow().any_obstacle(&ObstacleBody {
            ship_point: point,
            radius: self.rules.body_radius * 0.1,
            body_height: self.rules.body_height,
            step: self.rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: self.rules.crawl_height,
            crawl_reach: self.rules.body_radius,
            there: false,
        })
    }

    /// Turned least, off blockers and off surfaces but `keep_to`'s; unturned when every way fails.
    pub fn clear_heading(
        &self,
        my_pos: Vec3,
        wish: Vec2,
        keep_to: &[i32],
        keep_zones: &[i32],
    ) -> Vec2 {
        if wish == Vec2::ZERO {
            return wish;
        }

        for turn in Self::TURNS {
            let heading = wish.rotated(SimMath::TAU * turn as f64 / Self::PROBES as f64);
            let mut ahead = my_pos + (Vec3::new(heading.x, 0.0, heading.y) * self.look_ahead);
            ahead = ahead.with_y(self.feet_at(my_pos, ahead));
            let (blocked, onto) = {
                let surfaces = self.surfaces.borrow();
                let height = self.rules.height_at(&surfaces, my_pos);
                (
                    surfaces.blocked(my_pos, ahead, height, self.rules.step_height),
                    surfaces.under(ahead, self.rules.step_height, Surfaces::NONE),
                )
            };
            if blocked {
                continue;
            }

            if self.walled(ahead) || self.walled(my_pos.lerp(ahead, 0.5)) {
                continue;
            }

            if !keep_to.is_empty()
                && onto != Surfaces::NONE
                && !keep_to.contains(&onto)
                && (self.surfaces.borrow().is_ramp(onto)
                    || !keep_zones.contains(&self.walk_graph.borrow().zone_at(ahead, onto)))
            {
                continue;
            }

            return heading;
        }

        wish
    }

    /// By area, a platform under once water is over its middle; once a pose (FloodedShare).
    pub fn flooded_share(&self, pose: &Arc<ShipPose>) -> f64 {
        self.walk_graph.borrow_mut().flooded_share(pose)
    }

    /// An edge lined up for a shove is no danger; a mark remembered, not seen, never lines up.
    fn lined_up(&self, my_pos: Vec3, probe: Vec3, mark: Option<&Snapshot>) -> bool {
        let Some(mark) = mark else {
            return false;
        };
        if mark.contains_key(BotView::REMEMBERED) {
            return false;
        }

        let mark_pos = match mark.get("pos") {
            Some(SnapValue::Vec3(pos)) => *pos,
            other => panic!("a mark's pos: {other:?}"),
        };
        let toward_probe = Vec2::new(probe.x - my_pos.x, probe.z - my_pos.z);
        let toward_mark = Vec2::new(mark_pos.x - my_pos.x, mark_pos.z - my_pos.z);
        mark_pos.distance_to(probe) < self.margin
            && SimMath::abs(toward_probe.angle_to(toward_mark))
                <= SimMath::deg_to_rad(self.rules.shove_cone_deg)
    }
}
