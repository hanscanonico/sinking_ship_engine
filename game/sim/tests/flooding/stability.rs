//! StabilityTests (from the Godot tests/unit/core/test_stability.gd), §5b.4 layer 1: the ship's
//! motion against closed forms on box barges (BoxBarge) — a slack tank costs her the GM its
//! free surface's formula says, her righting arm on the wall-sided formula, negative stability
//! falls to the loll angle on the side it was seeded toward — and the rotation's two promises:
//! it stays square through a full roll, and a capsize keeps its history, never snapping back.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::sea;
use sim::shared::Shared;
use sim::sinking::ship_motion::Lift;
use sim::sinking::sink_timeline::{SinkTimeline, TimelineEnd};
use sim::sinking::{Attitude, BakePiece, FloodState, HitDamage, ShipMotion, SinkStepper};
use sim::{ExactMath, SimMath, SimRng, Vec3};

const SEED: i64 = 27;

/// Draughts within 2% (the plan's band).
const DRAUGHT_SHARE: f64 = 0.02;

/// Lever arms and angles within these.
const LEVER: f64 = 1e-3;
const LOLL_DEG: f64 = 0.5;

/// Long enough for any barge here to come to rest, in physics seconds.
const SETTLE: f64 = 3600.0;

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

        worst = SimMath::max(worst, Attitude::squareness(&rotation));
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

#[test]
fn bow_room_flooded_trims_the_barge_to_741_and_370_m() {
    // 20 m long, 12 m wide, 10 m deep, floating 5 m deep with her weight 4 m over her keel;
    // the 1.5 m room at her bow holed at the keel, a hatch on deck letting its air out. The
    // wall-sided equilibrium — the lift of what stays dry under a trimmed waterline straight
    // over her weight — puts her bow 7.39 m and her stern 3.70 m deep (est. dimensions: the
    // plan names the answer, not the barge).
    let mut barge = BoxBarge::new(20.0, 12.0, 10.0, 5.0, 4.0);
    barge.section_length = 0.5;
    barge.cell(
        "bow_room",
        Vec3::new(8.5, -5.0, -6.0),
        Vec3::new(10.0, 5.0, 6.0),
        1.0,
    );
    barge.hole("bow_room", Vec3::new(9.25, -5.0, 0.0), 1.0, true);
    barge.vent("bow_room", Vec3::new(9.25, 5.0, 0.0), 1.0);
    let structure = Arc::new(barge.structure());
    let stepper = SinkStepper::new(structure, Arc::new(HitDamage::default()), Arc::new(sea()));
    let timeline = SinkTimeline::bake(Shared::new(stepper), &Arc::new(sea()), SETTLE);
    assert_eq!(
        timeline.end,
        TimelineEnd::Afloat,
        "she floats once the water stops"
    );
    let last = (timeline.count() - 1) as usize;
    let rotation = &timeline.rotations[last * 9..(last * 9) + 9];
    let sea = timeline.seas[last];
    let bow = BoxBarge::draught_at(rotation, sea, 10.0, barge.keel());
    let stern = BoxBarge::draught_at(rotation, sea, -10.0, barge.keel());
    within(bow, 7.41, 7.41 * DRAUGHT_SHARE, "her bow 7.41 m deep");
    within(stern, 3.70, 3.70 * DRAUGHT_SHARE, "her stern 3.70 m deep");
    within(BoxBarge::heel_deg(rotation), 0.0, 1e-6, "and no list");
}

#[test]
fn free_surface_loss_matches_its_formula() {
    // Two barges carrying the same 160 m³ of water 2 m deep in a tank 10 by 8 m: in one the
    // tank is 4 m tall and the water's surface is free, in the other it is 2 m tall and full.
    // Her GM differs by the surface's moment over her displacement: l b³ / 12 / V (Rawson &
    // Tupper).
    let mut gms = Vec::new();
    for tall in [4.0, 2.0] {
        let mut barge = BoxBarge::new(40.0, 12.0, 10.0, 4.0, 3.0);
        barge.section_length = 2.0;
        barge.cell(
            "tank",
            Vec3::new(-5.0, -3.5, -4.0),
            Vec3::new(5.0, -3.5 + tall, 4.0),
            1.0,
        );
        let mut stepper = SinkStepper::new(
            Arc::new(barge.structure()),
            Arc::new(HitDamage::default()),
            Arc::new(sea()),
        );
        let mut state = stepper.start();
        state.water[0] = 160.0;
        state.heads[0] = stepper.head(0, 160.0);
        state = settled(&mut stepper, state, None);
        let displaced = (40.0 * 12.0 * 4.0) + 160.0;
        gms.push(state.roll_stiffness / (sea().gravity * displaced));
    }

    let expected = 10.0 * 8.0 * 8.0 * 8.0 / 12.0 / ((40.0 * 12.0 * 4.0) + 160.0);
    within(
        gms[1] - gms[0],
        expected,
        expected * 0.01,
        "the loss: l b³ / 12 / V",
    );
}

#[test]
fn negative_stability_falls_to_the_loll_angle_on_the_seeded_side() {
    // 40 by 10 by 6 m, 3 m deep, her weight 4.5 m over her keel: GM -0.22 m. Upright she is
    // unstable; nudged either way she lolls to tan φ = √(-2 GM / BM), 21.7°, on that side — the
    // side a seeded stream picks first, then the other.
    let mut rng = SimRng::new(0);
    rng.set_seed(SEED);
    let bm = 10.0 * 10.0 / (12.0 * 3.0);
    let gm = 1.5 + bm - 4.5;
    let loll = ExactMath::atan(SimMath::sqrt(-2.0 * gm / bm)) * 180.0 / SimMath::PI;
    let first = if rng.randf() < 0.5 { 1.0 } else { -1.0 };
    for side in [first, -first] {
        let mut barge = BoxBarge::new(40.0, 10.0, 6.0, 3.0, 4.5);
        barge.section_length = 2.0;
        let mut stepper = SinkStepper::new(
            Arc::new(barge.structure()),
            Arc::new(HitDamage::default()),
            Arc::new(sea()),
        );
        let mut state = stepper.start();
        state.rotation = Attitude::rolled(&state.rotation, side * 1e-3);
        state = settled(&mut stepper, state, None);
        let heel = BoxBarge::heel_deg(&state.rotation);
        within(
            heel,
            side * loll,
            LOLL_DEG,
            &format!("she lolls to {loll}° to the seeded side"),
        );
        assert!(state.roll_stiffness > 0.0, "stable there");
    }
}

#[test]
fn a_capsize_keeps_its_history() {
    // 40 by 10 by 6 m, 3 m deep, her weight 6 m over her keel: past her deck edge she has
    // nothing left to right her and turns over. At a long step as at a short one the roll
    // carries on from where it was — a few degrees a step at most, never a jump to where a
    // balance solved afresh would put her — and once past her beam ends she never comes back
    // toward upright: she comes to rest far over, alike at both steps.
    let mut rests = Vec::new();
    for seconds in [0.05, 10.0] {
        let mut sea = sea();
        sea.step_max = seconds;
        let mut barge = BoxBarge::new(40.0, 10.0, 6.0, 3.0, 6.0);
        barge.section_length = 2.0;
        let mut stepper = SinkStepper::new(
            Arc::new(barge.structure()),
            Arc::new(HitDamage::default()),
            Arc::new(sea),
        );
        let mut state = stepper.start();
        state.rotation = Attitude::rolled(&state.rotation, 1e-3);
        let mut kept = Vec::new();
        state = settled(&mut stepper, state, Some(&mut kept));
        let mut turned = 0.0;
        let mut biggest: f64 = 0.0;
        let mut past = false;
        let mut least_past = f64::INFINITY;
        let mut since = 0.0;
        for kept_state in &kept {
            let rolled = kept_state.roll_rate * (kept_state.seconds - since);
            since = kept_state.seconds;
            turned += rolled;
            biggest = SimMath::max(biggest, SimMath::abs(rolled));
            past = past || turned > SimMath::PI * 0.5;
            if past {
                least_past = SimMath::min(least_past, turned);
            }
        }

        assert!(
            biggest * 180.0 / SimMath::PI <= 5.0,
            "step {seconds}: no jump"
        );
        assert!(
            least_past * 180.0 / SimMath::PI > 90.0,
            "step {seconds}: never back past her beam ends"
        );
        rests.push(SimMath::abs(BoxBarge::heel_deg(&state.rotation)));
    }

    assert!(rests[0] > 150.0, "at rest far over");
    within(rests[0], rests[1], 1.0, "alike at a long step");
}

/// A barge stepped from a state as the bake steps her until she lies still or SETTLE has
/// passed, every state kept in kept when it is given.
fn settled(
    stepper: &mut SinkStepper,
    mut state: FloodState,
    mut kept: Option<&mut Vec<FloodState>>,
) -> FloodState {
    while state.seconds < SETTLE {
        state = stepper.advance(&state);
        if let Some(kept) = kept.as_deref_mut() {
            kept.push(state.clone());
        }

        let still = SimMath::abs(state.heave_rate) < BakePiece::STILL_RISE
            && SimMath::abs(state.pitch_rate) < BakePiece::STILL_TURN
            && SimMath::abs(state.roll_rate) < BakePiece::STILL_TURN;
        if still && state.seconds > 60.0 {
            break;
        }
    }

    state
}
