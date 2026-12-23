//! A bot takes no lift: put in one it walks out, and it waits at the gate for a seat in one.

use crate::ship_pose::ShipPose;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

pub struct BotLifts;

impl BotLifts {
    /// Of a body on that surface: out by the gate of the car it is in, nowhere till that is open.
    pub fn way_out(surfaces: &Surfaces, pose: &ShipPose, surface: i32, at: Vec3) -> Option<Vec2> {
        let lift = surfaces.lift_of(surface)?;
        let before = surfaces.before_lift(surface)?;
        let open = pose.lifts.get(lift).is_some_and(|car| car.lets_through());
        Some(if open {
            Vec2::new(before.x - at.x, before.z - at.z).normalized()
        } else {
            Vec2::ZERO
        })
    }

    /// Before the gate of the car a target is in, for who is not in it nor yet by its open gate.
    pub fn waits_at(
        surfaces: &Surfaces,
        pose: &ShipPose,
        (mine, marks): (i32, i32),
        at: Vec3,
        near: f64,
    ) -> Option<Vec3> {
        let lift = surfaces.lift_of(marks)?;
        if surfaces.lift_of(mine) == Some(lift) {
            return None;
        }

        let before = surfaces.before_lift(marks)?;
        let open = pose.lifts.get(lift).is_some_and(|car| car.lets_through());
        let by_it = Vec2::new(before.x - at.x, before.z - at.z).length() < near;
        (!open || !by_it).then_some(before)
    }
}
