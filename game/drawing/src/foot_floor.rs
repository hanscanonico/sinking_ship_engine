//! Her floor under a drawn foot: a stair's by the step drawn under it (ADR 0293).

use crate::axes;
use crate::grand_stair::Grand;
use crate::stair_steps::StairSteps;
use sim::ship_ramp::ShipRamp;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;

/// Metres over the body's feet a stride ahead up her steepest stair still finds its step.
pub const STRIDE_UP: f64 = 0.65;

/// `None` where nothing lies under the foot within a step of the body's feet, a stair's stride.
pub fn under(surfaces: &Surfaces, grand: &Grand, feet: Vec3, foot: Vec3, step: f64) -> Option<f64> {
    let at = |over: f64| Vec3::new(foot.x, feet.y + over, foot.z);
    let stair = surfaces.landing(at(STRIDE_UP), Surfaces::NONE);
    if let Some(ramp) = surfaces.ramp(stair) {
        let slope = ramp.height_at(foot.x, foot.z);
        let on = Vec3::new(foot.x, slope, foot.z);
        let drawn = grand.step(on).or_else(|| tread(ramp, foot.x, foot.z));
        return Some(drawn.unwrap_or(slope));
    }

    let floor = surfaces.landing(at(step), Surfaces::NONE);
    if floor == Surfaces::NONE {
        return None;
    }
    let height = surfaces.height_at(floor, at(step));
    let on = Vec3::new(foot.x, height, foot.z);
    let platform = surfaces.layout().platforms.get(floor as usize);
    let stepped = platform.is_some_and(|platform| platform.in_a_stair());
    Some(stepped.then(|| grand.step(on)).flatten().unwrap_or(height))
}

/// The top of the step drawn under a place on a stair; `None` on one too small for steps.
pub fn tread(ramp: &ShipRamp, x: f64, z: f64) -> Option<f64> {
    let steps = StairSteps::of(ramp)?;
    let low = ramp.start_height.min(ramp.end_height);
    let along = (axes::point_of(x, low, z) - steps.corner).dot(steps.uphill);
    let index = ((along / steps.going).floor() as i64).clamp(0, steps.count as i64 - 1);
    Some(low + f64::from(steps.top(index as usize)))
}
