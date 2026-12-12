//! What a body hangs by (ADR 0106): a railing of the frame's layout, its hands on the rail's top,
//! or an open deck edge, its hands on the deck; named by the number a seat keeps
//! (`PlayerState::hang`): a railing's index plus one, an edge's below zero (`HangHolds::edge`).

use crate::brawl_rules::BrawlRules;
use crate::geometry2d::Geometry2D;
use crate::rect2::Rect2;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// A hold as a frame's surfaces have it: a span in the deck plane, the way onto its platform, and
/// the height a body's hands grip it at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub from: Vec2,
    pub to: Vec2,
    /// Unit vector in the deck plane from the span onto its platform.
    pub onto: Vec2,
    pub hands: f64,
    pub platform: i32,
}

impl Hold {
    /// The nearest point of the span to a point, in the deck plane.
    pub fn nearest(&self, point: Vec2) -> Vec2 {
        Geometry2D::get_closest_point_to_segment(point, self.from, self.to)
    }

    /// The span's way, a unit vector from its first end to its last.
    pub fn along(&self) -> Vec2 {
        (self.to - self.from).normalized()
    }
}

/// What a body hangs by: its holds named, found and read back.
pub struct HangHolds;

impl HangHolds {
    /// How far off a hold's line a body hanging by it stands, past its radius: a hair, so the
    /// railing it holds is not one it is in.
    pub const CLEAR: f64 = 0.001;

    /// The number a railing is held by.
    pub fn railing(index: i32) -> i32 {
        index + 1
    }

    /// The number a platform's side is held by: 0 its least z, 1 its most x, 2 its most z, 3 its
    /// least x.
    pub fn edge(platform: i32, side: i32) -> i32 {
        -1 - ((platform * 4) + side)
    }

    /// The hold a number names, as a frame's surfaces have it now: none for nothing, for a railing
    /// broken or a platform gone, or for a number the frame has not got.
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

    /// A platform's side as a hold.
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

    /// The hold a body so tall with its feet at a point catches at a Grab press, or 0: the nearest
    /// railing or open edge within `hang_reach` of its circle, gripped between its waist and
    /// `hang_reach` over its head; in the air (`aloft`), only one it is not over the platform of.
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

    /// Whether a deck edge drops away off its platform by the point of it nearest a point: no
    /// surface within a step of the deck just past it.
    fn open(surfaces: &Surfaces, rules: &BrawlRules, hold: &Hold, point: Vec2) -> bool {
        let past = hold.nearest(point) - (hold.onto * Self::CLEAR * 10.0);
        surfaces.under(
            Vec3::new(past.x, hold.hands, past.y),
            rules.step_height,
            Surfaces::NONE,
        ) == Surfaces::NONE
    }

    /// Where a body hanging by a hold stands in the deck plane, by its nearest point: off the
    /// line on the side `side` (1 onto its platform, -1 off it) by its radius and a hair.
    pub fn beside(hold: &Hold, at: Vec2, side: f64, radius: f64) -> Vec2 {
        at + (hold.onto * (side * (radius + Self::CLEAR)))
    }

    /// The point of a hold's span `by` metres along it from a point's nearest point of it, kept
    /// within its ends.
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
