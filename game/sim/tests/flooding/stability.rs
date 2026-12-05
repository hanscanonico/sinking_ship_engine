//! StabilityTests (from the Godot tests/unit/core/test_stability.gd), §5b.4 layer 1: the ship's
//! motion against closed forms on box barges — her righting arm on the wall-sided formula —
//! and the rotation's promise to stay square through a full roll.
//!
//! Not here yet: BowRoomFloodedTrimsTheBargeTo741And370M, FreeSurfaceLossMatchesItsFormula,
//! NegativeStabilityFallsToTheLollAngleOnTheSeededSide and ACapsizeKeepsItsHistory step her
//! with SinkStepper (and the first bakes a SinkTimeline), which are not ported yet.

use crate::box_barge::BoxBarge;
use crate::common::flooding::sea;
use sim::sinking::ship_motion::Lift;
use sim::sinking::{Attitude, ShipMotion};
use sim::SimMath;

/// Lever arms within this.
const LEVER: f64 = 1e-3;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

#[test]
fn wall_sided_righting_arm() {
    // 40 by 10 by 6 m, 3 m deep, her weight 3.78 m over her keel: GM 0.5 m, BM 2.78 m.
    // Wall-sided, until her deck edge dips at 31°: GZ = sin φ (GM + BM tan² φ / 2).
    let barge = BoxBarge::new(40.0, 10.0, 6.0, 3.0, 3.78);
    let structure = barge.structure();
    let sea = sea();
    let mut motion = ShipMotion::new(&structure, &sea, 0.0, f64::INFINITY);
    let own = 40.0 * 10.0 * 3.0;
    let centre = motion.centre().to_vec();
    let bm = 10.0 * 10.0 / (12.0 * 3.0);
    let gm = 1.5 + bm - 3.78;
    for degrees in [5.0, 10.0, 15.0, 20.0, 25.0] {
        let rotation = Attitude::rolled(&Attitude::level(), degrees * SimMath::PI / 180.0);

        // The sea where she displaces her own weight at this list.
        let mut low = -10.0;
        let mut high = 10.0;
        for _ in 0..80 {
            let middle = (low + high) * 0.5;
            if motion.lift_under(&rotation, middle, None)[Lift::Volume as usize] < own {
                low = middle;
            } else {
                high = middle;
            }
        }

        let lift = motion.lift_under(&rotation, (low + high) * 0.5, None);
        let arm = Attitude::abeam(
            &rotation,
            lift[Lift::X as usize] - centre[0],
            lift[Lift::Y as usize] - centre[1],
            lift[Lift::Z as usize] - centre[2],
        );
        let phi = degrees * SimMath::PI / 180.0;
        let tan = SimMath::tan(phi);
        let expected = SimMath::sin(phi) * (gm + (bm * tan * tan * 0.5));
        within(arm, expected, LEVER, &format!("GZ at {degrees}°"));
    }
}

#[test]
fn rotation_stays_square_through_a_full_roll() {
    // Rolled right round in steps of a third of a degree with a pitch along the way, the
    // rotation is square to 10⁻¹² at every step and back where it started.
    let mut rotation = Attitude::level();
    let steps = 1080;
    let mut worst: f64 = 0.0;
    for step in 0..steps {
        rotation = Attitude::squared(&Attitude::rolled(
            &rotation,
            SimMath::TAU / f64::from(steps),
        ));
        if step < steps / 2 {
            rotation = Attitude::squared(&Attitude::pitched(&rotation, 0.001));
        } else {
            rotation = Attitude::squared(&Attitude::pitched(&rotation, -0.001));
        }

        worst = worst.max(Attitude::squareness(&rotation));
    }

    assert!(worst < 1e-12, "square at every step: {worst:?}");
    let level = Attitude::level();
    for index in 0..9 {
        within(
            rotation[index],
            level[index],
            1e-9,
            &format!("back upright, entry {index}"),
        );
    }

    assert_eq!(rotation[6], 0.0, "her bow never swings off its heading");

    // Each turn leaves her a hair off square, as rounding does; squaring brings her back:
    // skewed far past what rounding ever leaves, she is square again in one call.
    let mut skewed = Attitude::rolled(&Attitude::pitched(&Attitude::level(), 0.2), 0.3);
    skewed[1] += 1e-6;
    skewed[4] *= 1.0 + 1e-6;
    skewed[8] -= 1e-6;
    assert!(Attitude::squareness(&skewed) > 1e-7, "skewed off square");
    assert!(
        Attitude::squareness(&Attitude::squared(&skewed)) < 1e-15,
        "squared back"
    );
}
