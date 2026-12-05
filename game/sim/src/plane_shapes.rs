//! The flat shapes Surfaces' questions are made of, in the ship's x/z plane: where a circle
//! meets a rectangle, another circle or a stair too steep for it, where a segment crosses one,
//! and how contacts facing one way merge. Pure functions, nothing kept.
//!
//! Ported from the C# `PlaneShapes.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::rect2::Rect2;
use crate::ship_ramp::ShipRamp;
use crate::surfaces;
use crate::vec2::Vec2;

/// The flat shapes Surfaces' questions are made of, in the ship's x/z plane: where a circle meets a rectangle, another circle or a stair too steep for it, where a segment crosses one, and how contacts facing one way merge. Pure functions, nothing kept.
pub struct PlaneShapes;

impl PlaneShapes {
    /// How far under a step's reach a body slammed up a ramp is held, so that its feet still find the ramp within a step.
    pub const CLIMB_MARGIN: f64 = 0.001;

    /// How far apart two pieces' faces may stand and still be one face (CarriesOn).
    pub const SEAM: f64 = 0.001;

    /// Whether a body so tall with its feet at a height meets something between a bottom and a top — it cannot step up onto it, and it is not clear overhead.
    pub fn overlaps(feet: f64, body_height: f64, step: f64, bottom: f64, top: f64) -> bool {
        todo!()
    }

    pub fn rect_contact(rect: Rect2, point: Vec2, radius: f64) -> Option<surfaces::Contact> {
        todo!()
    }

    /// Whether a circle of a radius centred on a point lies wholly inside a rectangle: its middle the radius or more in from every side, at none of its edges.
    pub fn inside(rect: Rect2, point: Vec2, radius: f64) -> bool {
        todo!()
    }

    /// Whether a rectangle carries on toward a point one of the two faces that meet at a corner, another rectangle's corner nearest a circle centred there: it stands over the corner, within Seam, and on past it along one of those faces toward the circle. The two rectangles' edges are then one edge, and the corner a seam in it (#566).
    pub fn carries_on(rect: Rect2, corner: Vec2, point: Vec2) -> bool {
        todo!()
    }

    pub fn circle_contact(
        centre: Vec2,
        circle_radius: f64,
        point: Vec2,
        radius: f64,
    ) -> Option<surfaces::Contact> {
        todo!()
    }

    /// What holds back a circle of a radius whose centre at a point stands on a ramp where it rises above a reach, the highest its feet can step this tick — carried up a steep stair faster than a step a tick, or onto its side: the least move of back down the ramp to where the rise runs out, or out through a side or the low end. Never out through the high end: past a stair's head is the deck it climbs to, standing over a wall or the hull.
    pub fn climb_contact(
        ramp: &ShipRamp,
        point: Vec2,
        radius: f64,
        reach: f64,
    ) -> surfaces::Contact {
        todo!()
    }

    pub fn segment_meets_rect(start: Vec2, end: Vec2, rect: Rect2) -> bool {
        todo!()
    }

    /// The part of the segment from a start to an end inside a rectangle, as (from, to) fractions along it; empty (from > to) when it misses.
    pub fn segment_in_rect(start: Vec2, end: Vec2, rect: Rect2) -> Vec2 {
        todo!()
    }

    /// The part of the segment from a start to an end inside the circle of a radius round a centre, as (from, to) fractions along it; empty (from > to) when it misses.
    pub fn segment_in_circle(start: Vec2, end: Vec2, centre: Vec2, radius: f64) -> Vec2 {
        todo!()
    }

    /// Touching shapes facing the same way — two railing spans end to end, a deck over the house it stands on — hold a body back once, not twice; the deepest names what holds it. Merged in the list itself, which its asker made for the answer: those kept are its first ones, each direction's where its first contact stood, in their order.
    pub fn deepest_per_direction(contacts: &mut Vec<surfaces::Contact>) -> Vec<surfaces::Contact> {
        todo!()
    }
}
