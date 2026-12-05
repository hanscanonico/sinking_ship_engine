//! The flat shapes Surfaces' questions are made of, in the ship's x/z plane: where a circle
//! meets a rectangle, another circle or a stair too steep for it, where a segment crosses one,
//! and how contacts facing one way merge. Pure functions, nothing kept.
//!
//! Ported from the C# `PlaneShapes.cs`.

use crate::geometry2d::Geometry2D;
use crate::rect2::Rect2;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::Contact;
use crate::vec2::Vec2;

/// The flat shapes Surfaces' questions are made of, in the ship's x/z plane: where a circle meets a rectangle, another circle or a stair too steep for it, where a segment crosses one, and how contacts facing one way merge. Pure functions, nothing kept.
pub struct PlaneShapes;

/// The four sides' ways out of a rectangle: -x, +x, -z, +z.
const WAYS: [Vec2; 4] = [Vec2::LEFT, Vec2::RIGHT, Vec2::UP, Vec2::DOWN];

/// What misses: an empty stretch (from > to).
const MISSED: Vec2 = Vec2::new(f64::INFINITY, f64::NEG_INFINITY);

impl PlaneShapes {
    /// How far under a step's reach a body slammed up a ramp is held, so that its feet still find the ramp within a step.
    pub const CLIMB_MARGIN: f64 = 0.001;

    /// How far apart two pieces' faces may stand and still be one face (CarriesOn).
    pub const SEAM: f64 = 0.001;

    /// Whether a body so tall with its feet at a height meets something between a bottom and a top — it cannot step up onto it, and it is not clear overhead.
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

    /// Whether a circle of a radius centred on a point lies wholly inside a rectangle: its middle the radius or more in from every side, at none of its edges.
    pub fn inside(rect: Rect2, point: Vec2, radius: f64) -> bool {
        let end = rect.end();
        point.x - rect.position.x >= radius
            && end.x - point.x >= radius
            && point.y - rect.position.y >= radius
            && end.y - point.y >= radius
    }

    /// Whether a rectangle carries on toward a point one of the two faces that meet at a corner, another rectangle's corner nearest a circle centred there: it stands over the corner, within Seam, and on past it along one of those faces toward the circle. The two rectangles' edges are then one edge, and the corner a seam in it (#566).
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

    /// What holds back a circle of a radius whose centre at a point stands on a ramp where it rises above a reach, the highest its feet can step this tick — carried up a steep stair faster than a step a tick, or onto its side: the least move of back down the ramp to where the rise runs out, or out through a side or the low end. Never out through the high end: past a stair's head is the deck it climbs to, standing over a wall or the hull.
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

    /// The part of the segment from a start to an end inside a rectangle, as (from, to) fractions along it; empty (from > to) when it misses.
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

    /// The part of the segment from a start to an end inside the circle of a radius round a centre, as (from, to) fractions along it; empty (from > to) when it misses.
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

    /// Touching shapes facing the same way — two railing spans end to end, a deck over the house it stands on — hold a body back once, not twice; the deepest names what holds it. Merged in the list itself, which its asker made for the answer: those kept are its first ones, each direction's where its first contact stood, in their order.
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

    /// How far a point lies in from each side of a rectangle: -x, +x, -z, +z.
    fn depths(rect: Rect2, point: Vec2) -> [f64; 4] {
        let end = rect.end();
        [
            point.x - rect.position.x,
            end.x - point.x,
            point.y - rect.position.y,
            end.y - point.y,
        ]
    }

    /// A rectangle's corners, round it from its position.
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
