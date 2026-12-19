//! The flat shapes of Surfaces' questions in her x/z plane; pure functions, nothing kept.

use crate::geometry2d::Geometry2D;
use crate::rect2::Rect2;
use crate::ship_blocker::ShipBlocker;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::Contact;
use crate::vec2::Vec2;

pub struct PlaneShapes;

/// Out of a rectangle's sides: -x, +x, -z, +z.
const WAYS: [Vec2; 4] = [Vec2::LEFT, Vec2::RIGHT, Vec2::UP, Vec2::DOWN];

/// An empty stretch (from > to).
const MISSED: Vec2 = Vec2::new(f64::INFINITY, f64::NEG_INFINITY);

impl PlaneShapes {
    /// Under a step's reach, so a body slammed up a ramp still finds it within a step.
    pub const CLIMB_MARGIN: f64 = 0.001;

    /// How far apart two pieces' faces may stand and still be one face (`carries_on`).
    pub const SEAM: f64 = 0.001;

    /// It cannot step up onto it, and it is not clear overhead.
    pub fn overlaps(feet: f64, body_height: f64, step: f64, bottom: f64, top: f64) -> bool {
        feet + step < top && feet + body_height > bottom
    }

    pub fn rect_contact(rect: Rect2, point: Vec2, radius: f64) -> Option<surfaces::Contact> {
        let closest = point.clamp(rect.position, rect.end());
        let offset = point - closest;
        let distance = offset.length();
        if distance > 0.0 {
            return if distance < radius {
                Some(Contact::new(offset / distance, radius - distance, -1))
            } else {
                None
            };
        }

        // The centre is inside: out through the nearest side.
        let depths = Self::depths(rect, point);
        let mut nearest = 0;
        for side in 0..4 {
            if depths[side] < depths[nearest] {
                nearest = side;
            }
        }

        Some(Contact::new(WAYS[nearest], depths[nearest] + radius, -1))
    }

    pub fn inside(rect: Rect2, point: Vec2, radius: f64) -> bool {
        let end = rect.end();
        point.x - rect.position.x >= radius
            && end.x - point.x >= radius
            && point.y - rect.position.y >= radius
            && end.y - point.y >= radius
    }

    /// Whether it carries a corner's face on toward a point: then the corner is a seam.
    pub fn carries_on(rect: Rect2, corner: Vec2, point: Vec2) -> bool {
        let low = rect.position;
        let high = rect.end();
        if corner.x < low.x - Self::SEAM || corner.x > high.x + Self::SEAM {
            return false;
        }

        if corner.y < low.y - Self::SEAM || corner.y > high.y + Self::SEAM {
            return false;
        }

        let along_x = if point.x < corner.x {
            low.x < corner.x - Self::SEAM
        } else {
            high.x > corner.x + Self::SEAM
        };
        if along_x {
            return true;
        }

        if point.y < corner.y {
            low.y < corner.y - Self::SEAM
        } else {
            high.y > corner.y + Self::SEAM
        }
    }

    pub fn circle_contact(
        centre: Vec2,
        circle_radius: f64,
        point: Vec2,
        radius: f64,
    ) -> Option<surfaces::Contact> {
        let offset = point - centre;
        let distance = offset.length();
        if distance >= circle_radius + radius {
            return None;
        }

        let normal = if distance > 0.0 {
            offset / distance
        } else {
            Vec2::RIGHT
        };
        Some(Contact::new(normal, circle_radius + radius - distance, -1))
    }

    /// A prop's push on a circle `offset` from its middle, their radii `reach`: its way and depth.
    pub fn prop_meets(offset: Vec2, half: Vec2, reach: f64) -> Option<(Vec2, f64)> {
        if half != Vec2::ZERO {
            let met = Self::rect_contact(Rect2::new(-half, half * 2.0), offset, reach)?;
            return Some((met.normal, met.depth));
        }

        let distance = offset.length();
        if distance >= reach {
            return None;
        }

        let normal = if distance > 0.0 {
            offset / distance
        } else {
            Vec2::RIGHT
        };
        Some((normal, reach - distance))
    }

    /// A box at `point` (inner half `half`, corners rounded by `radius`) pushed off a round blocker.
    pub fn box_off_circle(
        point: Vec2,
        half: Vec2,
        radius: f64,
        blocker: &ShipBlocker,
    ) -> Option<surfaces::Contact> {
        let inner = Rect2::new(point - half, half * 2.0);
        let met = Self::rect_contact(inner, blocker.centre, blocker.radius + radius)?;
        Some(Contact::new(-met.normal, met.depth, -1))
    }

    /// Where it rises above `reach`: back down, out a side or the low end; never the high end.
    pub fn climb_contact(
        ramp: &ShipRamp,
        point: Vec2,
        radius: f64,
        reach: f64,
    ) -> surfaces::Contact {
        let x_axis = ramp.axis == RampAxis::X;
        let axis = if x_axis { 0 } else { 1 };
        let length = ramp.area.size[axis];
        let along = point[axis] - ramp.area.position[axis];
        let rise = (ramp.end_height - ramp.start_height) / length;
        let outward = if x_axis { Vec2::RIGHT } else { Vec2::DOWN };
        let high_end = if rise > 0.0 { outward } else { -outward };

        // A hair under the reach, so the feet find the ramp within a step when grounded.
        let limit = SimMath::clamp(
            (reach - Self::CLIMB_MARGIN - ramp.start_height) / rise,
            0.0,
            length,
        );
        let mut best = Contact::new(
            -high_end,
            SimMath::abs(along - limit) + (Self::CLIMB_MARGIN / SimMath::abs(rise)),
            -1,
        );
        let depths = Self::depths(ramp.area, point);
        for side in 0..4 {
            if WAYS[side] == high_end {
                continue;
            }

            if depths[side] + radius < best.depth {
                best = Contact::new(WAYS[side], depths[side] + radius, -1);
            }
        }

        best
    }

    pub fn segment_meets_rect(start: Vec2, end: Vec2, rect: Rect2) -> bool {
        if rect.has_point(start) || rect.has_point(end) {
            return true;
        }

        let corners = Self::corners(rect);
        for index in 0..4 {
            let side_start = corners[index];
            let side_end = corners[(index + 1) % 4];
            if Geometry2D::segment_intersects_segment(start, end, side_start, side_end) {
                return true;
            }
        }

        false
    }

    /// (from, to) fractions along it; from > to when it misses.
    pub fn segment_in_rect(start: Vec2, end: Vec2, rect: Rect2) -> Vec2 {
        let mut low = 0.0;
        let mut high = 1.0;
        let delta = end - start;
        let rect_end = rect.end();
        for axis in 0..2 {
            let lower = rect.position[axis];
            let upper = rect_end[axis];
            if SimMath::is_zero_approx(delta[axis]) {
                if start[axis] < lower || start[axis] > upper {
                    return MISSED;
                }

                continue;
            }

            let first = (lower - start[axis]) / delta[axis];
            let second = (upper - start[axis]) / delta[axis];
            low = SimMath::max(low, SimMath::min(first, second));
            high = SimMath::min(high, SimMath::max(first, second));
        }

        if low <= high {
            Vec2::new(low, high).held()
        } else {
            MISSED
        }
    }

    /// (from, to) fractions along it; from > to when it misses.
    pub fn segment_in_circle(start: Vec2, end: Vec2, centre: Vec2, radius: f64) -> Vec2 {
        let delta = end - start;
        let a = delta.length_squared();
        let offset = start - centre;
        let b = offset.dot(delta);
        let discriminant = (b * b) - (a * (offset.length_squared() - (radius * radius)));
        if a == 0.0 || discriminant < 0.0 {
            return MISSED;
        }

        let root = SimMath::sqrt(discriminant);
        let low = SimMath::max(0.0, (-b - root) / a);
        let high = SimMath::min(1.0, (-b + root) / a);
        if low <= high {
            Vec2::new(low, high).held()
        } else {
            MISSED
        }
    }

    /// Touching shapes facing one way hold a body back once; the deepest names what holds it.
    pub fn deepest_per_direction(mut contacts: Vec<surfaces::Contact>) -> Vec<surfaces::Contact> {
        if contacts.len() < 2 {
            return contacts;
        }

        // The kept are the list's first kept: one is never written over before it is read.
        let mut kept = 0;
        for at in 0..contacts.len() {
            let contact = contacts[at].clone();
            let mut merged = false;
            for other in &mut contacts[..kept] {
                if other.normal.is_equal_approx(contact.normal) {
                    if contact.depth > other.depth {
                        other.depth = contact.depth;
                        other.railing = contact.railing;
                        other.prop = contact.prop;
                    }

                    merged = true;
                    break;
                }
            }

            if !merged {
                contacts[kept] = contact;
                kept += 1;
            }
        }

        contacts.truncate(kept);
        contacts
    }

    /// In from each side: -x, +x, -z, +z.
    fn depths(rect: Rect2, point: Vec2) -> [f64; 4] {
        let end = rect.end();
        [
            point.x - rect.position.x,
            end.x - point.x,
            point.y - rect.position.y,
            end.y - point.y,
        ]
    }

    fn corners(rect: Rect2) -> [Vec2; 4] {
        let end = rect.end();
        [
            rect.position,
            Vec2::new(end.x, rect.position.y),
            end,
            Vec2::new(rect.position.x, end.y),
        ]
    }
}
