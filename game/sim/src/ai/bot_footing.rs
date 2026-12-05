//! What a walk from where a bot stands would meet, for one bot's edge margin: the water, an
//! open edge, the trench between two decks, a wall or a stair's solid side; what the deck round
//! a seat would do with a shove; and whether the deck pulls the bot, by its seat's own rules.
//! Every answer is asked of Surfaces (D6, D13) under the pose handed in; nothing here remembers
//! a tick.
//!
//! Ported from the C# `Ai/BotFooting.cs`.

use crate::ai::bot_view::BotView;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What a walk from where a bot stands would meet, for one bot's edge margin: the water, an open edge, the trench between two decks, a wall or a stair's solid side; what the deck round a seat would do with a shove; and whether the deck pulls the bot, by its seat's own rules. Every answer is asked of Surfaces (D6, D13) under the pose handed in; nothing here remembers a tick.
pub struct BotFooting {
    /// How far from water and open edges the bot keeps, in metres: its profile's edge margin, or less once few dry decks are left to share.
    pub margin: f64,
    /// Whether the water is a danger, as it is but to a bot wading out (BotRefuge.WadeOut): then only open edges are.
    pub heed_water: bool,
    /// The rules as they stand for the bot's seat, by what its view shows it holding and its bonus (SeatRules) — Sure footing's grip angle, say: set as it decides, as HeedWater is; the shared ones until then.
    pub seat_rules: Arc<SeatRules>,
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    rules: Arc<BrawlRules>,
    /// How far ahead a heading is looked along: the profile's edge margin, whatever the late game makes of the margin.
    look_ahead: f64,
    /// How long the bot takes to find the deck carrying it at an edge, in seconds: its view's lag and the wait for its next think. An idle slide over it is what SlideReach covers.
    lag_s: f64,
    /// How deep the water stands over the floor the bot stands on, in metres, as its view shows it (Stand): 0 dry.
    wading: f64,
}

impl BotFooting {
    /// Directions probed round the bot.
    pub const PROBES: i32 = 8;

    /// The turns ClearHeading tries a wish by, in probe steps: straight first, then a step either way, then two.
    const TURNS: [i32; 5] = [0, 1, -1, 2, -2];

    /// C# defaults: lagS = 0.0.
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

    /// Takes the water over the floor the bot stands on, a surface under its feet, in a pose — its view's — for its grip (Slides): set as it decides, as SeatRules is; none until then.
    pub fn stand(&mut self, feet: Vec3, surface: i32, pose: &Arc<ShipPose>) {
        self.wading = 0.0;
        let surfaces = self.surfaces.borrow();
        if surface != Surfaces::NONE && surfaces.wet(feet, pose) {
            self.wading = pose.water_height(feet) - surfaces.height_at(surface, feet);
        }
    }

    /// Whether the deck under a pose is tilted past the bot's own grip angle (SeatRules), lower in the water it stands in (Stand; BrawlRules.WetAngle): idle there it is pulled downhill, and wherever it walks it slides; under it, it holds where it stands.
    pub fn slides(&self, pose: &Arc<ShipPose>) -> bool {
        pose.slope_deg()
            > self
                .rules
                .wet_angle(self.seat_rules.grip_angle_deg, self.wading)
    }

    /// How far down the deck under a pose the bot, going at a velocity, would be carried before it could find itself slipping: on at its speed downhill, and an idle slide (BrawlRules.IdleSlide) on top, over its lag. None under its grip angle, where it holds where it stands.
    pub fn slide_reach(&self, pose: &Arc<ShipPose>, my_vel: Vec3) -> f64 {
        if !self.slides(pose) {
            return 0.0;
        }

        let gravity = pose.ship_gravity(self.rules.gravity);
        let downhill = Vec2::new(gravity.x, gravity.z).normalized();
        let speed = SimMath::max(Vec2::new(my_vel.x, my_vel.z).dot(downhill), 0.0);
        (speed + (0.5 * self.rules.idle_slide(pose.slope_deg()) * self.lag_s)) * self.lag_s
    }

    /// Whether the deck under a pose, tilted past the bot's grip angle, would carry it, going at a velocity, toward water or an open edge within its margin and its SlideReach (#341). Stood idle up the slope from there, the deck would bring it into its margin too fast to stop before its lag let it see where it was: at 40° a bot with Sure footing went over the edge that way. Asked at the margin too: on a narrow deck the farther probes find its high edge as well, which would balance the low one out.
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
            let push =
                Self::away(&self.dangers(my_pos, my_surface, pose, mark, Vec2::ZERO, true, past));
            if push != Vec2::ZERO && push.dot(downhill) < 0.0 {
                return true;
            }
        }

        false
    }

    /// Where to walk to reach a target: straight at it, except past the brawl rules' grip angle, where the bot first gets uphill of it so that its shove goes downhill. Past it the target slides on after its stagger, whatever the bot's own grip (#341): only a bonus of its own would hold it.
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

    /// The probe direction at an index, of Probes.
    pub fn probe(index: i32) -> Vec2 {
        Vec2::from_angle(SimMath::TAU * index as f64 / Self::PROBES as f64)
    }

    /// Away from some dangers: a unit vector when they lie to one side, shorter the more they balance out — a stair with a drop either side pushes only off the nearer.
    pub fn away(dangers: &[Vec2]) -> Vec2 {
        let mut push = Vec2::ZERO;
        for &danger in dangers {
            push = push - danger;
        }

        push.limit_length(1.0)
    }

    /// The directions of the probes at the margin round a point — beyond past it — that are wet or past an open edge, as DangerToward finds them.
    /// C# defaults: heedDrops = true, beyond = 0.0.
    pub fn dangers(
        &self,
        my_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        mark: Option<&Snapshot>,
        stair_ahead: Vec2,
        heed_drops: bool,
        beyond: f64,
    ) -> Vec<Vec2> {
        (0..Self::PROBES)
            .map(Self::probe)
            .filter(|&direction| {
                self.danger_toward(
                    my_pos,
                    my_surface,
                    pose,
                    mark,
                    stair_ahead,
                    direction,
                    heed_drops,
                    beyond,
                )
            })
            .collect()
    }

    /// Whether the probe at the margin from a point along a direction — beyond past it — is wet or past an open edge: walking there would drop off it, even onto a surface within a step of its feet beyond — a trench is an edge. One past a railing of the surface is safe; one through a gap is not, unless the mark is lined up for a shove through it — nor one into the sea, when the mark is climbing out of it there. On a stair whose way on is stairAhead, an open edge ahead of it is the stair's far end and its sides, and is no danger. Unless heedDrops, only a wet one is; unless HeedWater, only one past an edge.
    /// C# defaults: beyond = 0.0.
    pub fn danger_toward(
        &self,
        my_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        mark: Option<&Snapshot>,
        stair_ahead: Vec2,
        direction: Vec2,
        heed_drops: bool,
        beyond: f64,
    ) -> bool {
        let probe = my_pos + (Vec3::new(direction.x, 0.0, direction.y) * (self.margin + beyond));
        let surfaces = self.surfaces.borrow();
        if self.heed_water && surfaces.wet(probe, pose) {
            let guarding = mark.is_some_and(|mark| Self::int_of(mark, "climb") > 0);
            return !(guarding && self.lined_up(my_pos, probe, mark));
        }

        heed_drops
            && direction.dot(stair_ahead) <= 0.0
            && surfaces.drops(my_pos, probe, self.rules.step_height)
            && !surfaces.railed(my_pos, probe, my_surface, &self.rules)
            && !self.lined_up(my_pos, probe, mark)
    }

    /// Whether any probe at a reach round a point is wet or past an edge, railed or not, even onto a deck beyond — a trench is an edge: the look further out that says whether the margin's probes are worth making until the next think. A railing counts — a step along it may bring a gap in it into the margin.
    pub fn danger_within(&self, my_pos: Vec3, pose: &Arc<ShipPose>, reach: f64) -> bool {
        let surfaces = self.surfaces.borrow();
        (0..Self::PROBES).map(Self::probe).any(|direction| {
            let probe = my_pos + (Vec3::new(direction.x, 0.0, direction.y) * reach);
            surfaces.wet(probe, pose) || surfaces.drops(my_pos, probe, self.rules.step_height)
        })
    }

    /// Whether any probe at the margin round a point is wet.
    pub fn water_near(&self, my_pos: Vec3, pose: &Arc<ShipPose>) -> bool {
        let surfaces = self.surfaces.borrow();
        (0..Self::PROBES).map(Self::probe).any(|direction| {
            surfaces.wet(
                my_pos + (Vec3::new(direction.x, 0.0, direction.y) * self.margin),
                pose,
            )
        })
    }

    /// How far a walk from a point on a surface along a direction goes before it meets the water or a drop within a reach — a body's width at a time — or INF when it meets neither, or a wall stands before it, or, unless throughRailings, a railing of a surface it walked on does: a deck in pieces railed along its outer one's edge stops a walk from an inner one.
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
                feet = surfaces.height_at(under, at);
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

    /// How high the feet of a walk from a point straight to another's x/z come, a step at a time: up a stair, its top is a deck to walk onto, not a wall. Where the walk leaves every surface, the height they had there.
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

            feet = surfaces.height_at(surface, point);
        }

        feet
    }

    /// Whether feet at a point would stand inside something that holds a body back — a stair's solid side, a deck's edge too high to step onto — as the sim asks it of a body on its feet, which ducks under what it can crawl under.
    pub fn walled(&self, point: Vec3) -> bool {
        self.surfaces.borrow().any_obstacle(
            point,
            self.rules.body_radius * 0.1,
            self.rules.body_height,
            self.rules.step_height,
            Surfaces::NONE,
            self.rules.crawl_height,
            self.rules.body_radius,
            false,
        )
    }

    /// A wish turned as little as it can, a probe direction at a time either way, so that the walk's next edge margin neither runs into a blocker or a stair's side nor, when keepTo lists surfaces, steps onto any surface but those or a platform of the zones keepZones; unturned when every way does.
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

    /// The share of her deck area under water under a pose: each platform by its area, under once the water stands over its middle — a small platform going under floods little of her: its walk graph's answer (WalkGraph.FloodedShare), worked out once per pose for every bot reading that graph.
    pub fn flooded_share(&self, pose: &Arc<ShipPose>) -> f64 {
        self.walk_graph.borrow_mut().flooded_share(pose)
    }

    /// Whether a probe toward a point lies toward a mark the bot means to shove, within the shove cone and the margin of it: an edge it is lined up on to shove someone off is no danger. A mark remembered, not seen, is never lined up on.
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

    /// A whole number of a snapshot record's, as the C#'s `(int)mark[key]`.
    fn int_of(mark: &Snapshot, key: &str) -> i32 {
        match mark.get(key) {
            Some(SnapValue::Int(value)) => *value,
            other => panic!("a mark's {key}: {other:?}"),
        }
    }
}
