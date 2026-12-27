//! How far a match strays from the reference's, body by body.

use sim::sim_math::SimMath;
use sim::vec3::Vec3;

#[derive(Default)]
pub struct Tally {
    pub strays: i32,
    pub asked: i32,
    pub farthest: f64,
    pub strayed: Vec<String>,
}

/// A body in another state than the reference's, or over `near` off, is a stray.
pub fn count(what: &str, same: bool, far: f64, near: f64, tally: &mut Tally) {
    tally.asked += 1;
    if !same || far > near {
        tally.strays += 1;
        tally.strayed.push(format!(
            "{what}{}{far:.3e} off",
            if same { " " } else { " in another state, " }
        ));
        return;
    }

    tally.farthest = SimMath::max(tally.farthest, far);
}

/// On its worst axis.
pub fn farthest(actual: Vec3, expected: &[f64]) -> f64 {
    SimMath::max(
        SimMath::max(
            (actual.x - expected[0]).abs(),
            (actual.y - expected[1]).abs(),
        ),
        (actual.z - expected[2]).abs(),
    )
}

pub fn same_until(one: &[String], other: &[String]) -> usize {
    one.iter().zip(other).take_while(|(a, b)| a == b).count()
}
