//! What a body hangs by, a railing or an open deck edge (ADR 0106).

use crate::brawl_rules::BrawlRules;
use crate::geometry2d::Geometry2D;
use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub from: Vec2,
    pub to: Vec2,
    /// Unit vector in the deck plane from the span onto its platform.
    pub onto: Vec2,
    /// The height the hands grip it at.
    pub hands: f64,
    pub platform: i32,
}

impl Hold {
    pub fn nearest(&self, point: Vec2) -> Vec2 {
        Geometry2D::get_closest_point_to_segment(point, self.from, self.to)
    }

    pub fn along(&self) -> Vec2 {
        (self.to - self.from).normalized()
    }
}

pub struct HangHolds;

impl HangHolds {
    /// Past its radius, so the railing it holds is not one it is in.
    pub const CLEAR: f64 = 0.001;

    /// A railing's `PlayerState::hang`: its index plus one.
    pub fn railing(index: i32) -> i32 {
        index + 1
    }

    /// Below zero; side 0 least z, 1 most x, 2 most z, 3 least x.
    pub fn edge(platform: i32, side: i32) -> i32 {
        -1 - ((platform * 4) + side)
    }

    /// None for 0, a broken railing, a gone platform or a number the frame has not got.
    pub fn of(surfaces: &Surfaces, rules: &BrawlRules, hang: i32) -> Option<Hold> {
        if hang > 0 {
            let index = (hang - 1) as usize;
            if index >= surfaces.railings.len() || surfaces.rail_gone[index] == 1 {
                return None;
            }

            let railing = &surfaces.railings[index];
            let deck = surfaces.platforms[railing.platform as usize].height;
            return Some(Hold {
                from: railing.from,
                to: railing.to,
                onto: surfaces.rail_normals[index],
                hands: deck + rules.railing_height,
                platform: railing.platform,
            });
        }

        if hang < 0 {
            let named = -1 - hang;
            let platform = named / 4;
            if platform >= surfaces.platform_count() || surfaces.gone[platform as usize] == 1 {
                return None;
            }

            return Some(Self::side(surfaces, platform, named % 4));
        }

        None
    }

    fn side(surfaces: &Surfaces, platform: i32, side: i32) -> Hold {
        let deck = &surfaces.platforms[platform as usize];
        let area: Rect2 = deck.area;
        let low = area.position;
        let high = area.end();
        let (from, to, onto) = match side {
            0 => (low, Vec2::new(high.x, low.y), Vec2::new(0.0, 1.0)),
            1 => (Vec2::new(high.x, low.y), high, Vec2::new(-1.0, 0.0)),
            2 => (high, Vec2::new(low.x, high.y), Vec2::new(0.0, -1.0)),
            _ => (Vec2::new(low.x, high.y), low, Vec2::new(1.0, 0.0)),
        };
        Hold {
            from,
            to,
            onto,
            hands: deck.height,
            platform,
        }
    }

    /// The nearest hold gripped from waist to `hang_reach` overhead, or 0; aloft, none it is over.
    pub fn find(
        surfaces: &Surfaces,
        rules: &BrawlRules,
        feet: Vec3,
        height: f64,
        aloft: bool,
    ) -> i32 {
        let point = Vec2::new(feet.x, feet.z);
        let reach = rules.body_radius + rules.hang_reach;
        let lowest = feet.y + (height * 0.5);
        let highest = feet.y + height + rules.hang_reach;
        let box_ = Rect2::new(point - (Vec2::ONE * reach), Vec2::ONE * reach * 2.0);
        let mut best = 0;
        let mut nearest = f64::INFINITY;
        let mut take = |hang: i32, hold: &Hold, edge: bool| {
            if hold.hands < lowest || hold.hands > highest {
                return;
            }

            let at = hold.nearest(point);
            let off = point - at;
            let distance = off.length();
            let inside = off.dot(hold.onto);
            if distance > reach || ((aloft || edge) && inside > rules.body_radius) {
                return;
            }

            if aloft && !Self::clear(surfaces, rules, hold, at) {
                return;
            }

            // A railing before the edge it runs along, at one distance: its hands are higher.
            if distance < nearest {
                nearest = distance;
                best = hang;
            }
        };

        let rails = surfaces.rail_grid.near_shared(
            box_,
            lowest - rules.railing_height,
            highest - rules.railing_height,
        );
        for &index in rails.iter() {
            if let Some(hold) = Self::of(surfaces, rules, Self::railing(index)) {
                take(Self::railing(index), &hold, false);
            }
        }

        let near = surfaces
            .grid
            .near_shared(box_, f64::NEG_INFINITY, f64::INFINITY);
        for &surface in near.iter() {
            if surface >= surfaces.platform_count() || surfaces.gone[surface as usize] == 1 {
                continue;
            }

            for side in 0..4 {
                let hold = Self::side(surfaces, surface, side);
                if hold.hands < lowest || hold.hands > highest {
                    continue;
                }

                if Self::open(surfaces, rules, &hold, point) {
                    take(Self::edge(surface, side), &hold, true);
                }
            }
        }

        best
    }

    /// No surface within a step just past the edge.
    fn open(surfaces: &Surfaces, rules: &BrawlRules, hold: &Hold, point: Vec2) -> bool {
        let past = hold.nearest(point) - (hold.onto * Self::CLEAR * 10.0);
        surfaces.under(
            Vec3::new(past.x, hold.hands, past.y),
            rules.step_height,
            Surfaces::NONE,
        ) == Surfaces::NONE
    }

    /// Nothing to stand on beside the hold from its hands down to where the feet hang (ADR 0230).
    pub fn clear(surfaces: &Surfaces, rules: &BrawlRules, hold: &Hold, at: Vec2) -> bool {
        let spot = Self::beside(hold, at, -1.0, rules.body_radius);
        let under = surfaces.landing(Vec3::new(spot.x, hold.hands, spot.y), Surfaces::NONE);
        under == Surfaces::NONE
            || surfaces.height_at(under, Vec3::new(spot.x, 0.0, spot.y))
                <= hold.hands - rules.body_height
    }

    /// `side` 1 onto its platform, -1 off it.
    pub fn beside(hold: &Hold, at: Vec2, side: f64, radius: f64) -> Vec2 {
        at + (hold.onto * (side * (radius + Self::CLEAR)))
    }

    /// Kept within its ends.
    pub fn moved_along(hold: &Hold, point: Vec2, by: f64) -> Vec2 {
        let span = hold.to - hold.from;
        let length = span.length();
        if length <= 0.0 {
            return hold.from;
        }

        let along = (point - hold.from).dot(span) / length;
        hold.from + (span * (SimMath::clamp(along + by, 0.0, length) / length))
    }
}
