//! HydrostaticsTests: the box and section cuts against Monte Carlo and exact answers, a box
//! barge afloat and at rest, a section upside down, and TiltedBox against the cut.

use sim::sinking::hydrostatics::{Cut, Sea};
use sim::sinking::{FloodCell, HullSection, Hydrostatics, TiltedBox};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::{SimMath, SimRng};

const SEED: i64 = 24;
const ATTITUDES: i32 = 6;
const SAMPLES: i32 = 60000;
const ERRORS: f64 = 4.0;
const EXACT: f64 = 1e-9;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

fn cut_box(low: Vec3, high: Vec3, sea: &Sea) -> Cut {
    Hydrostatics::cut_box(low.x, high.x, low.y, high.y, low.z, high.z, sea)
}

#[test]
fn box_cut_matches_monte_carlo_at_random_attitudes() {
    let mut rng = SimRng::new(SEED);
    let low = Vec3::new(2.0, -1.0, -0.5);
    let high = Vec3::new(6.0, 1.5, 3.0);
    let box_volume = (high.x - low.x) * (high.y - low.y) * (high.z - low.z);
    for attitude in 0..ATTITUDES {
        let mut up = [0.0f64; 3];
        while ((up[0] * up[0]) + (up[1] * up[1]) + (up[2] * up[2])).sqrt() < 0.2 {
            up[0] = rng.randf_range(-1.0, 1.0);
            up[1] = rng.randf_range(-1.0, 1.0);
            up[2] = rng.randf_range(-1.0, 1.0);
        }

        let mut sea = Sea::new(up[0], up[1], up[2], 0.0);
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for corner in 0..8 {
            let at = Vec3::new(
                if corner & 1 != 0 { high.x } else { low.x },
                if corner & 2 != 0 { high.y } else { low.y },
                if corner & 4 != 0 { high.z } else { low.z },
            );
            let height = -sea.depth(at.x, at.y, at.z);
            lowest = SimMath::min(lowest, height);
            highest = SimMath::max(highest, height);
        }

        sea.height = lowest + ((highest - lowest) * rng.randf_range(0.2, 0.8));
        let cut = cut_box(low, high, &sea);
        let mut under = 0;
        let mut sums = [0.0; 3];
        let mut squares = [0.0; 3];
        for _ in 0..SAMPLES {
            let point = [
                rng.randf_range(low.x, high.x),
                rng.randf_range(low.y, high.y),
                rng.randf_range(low.z, high.z),
            ];
            if sea.depth(point[0], point[1], point[2]) > 0.0 {
                under += 1;
                for axis in 0..3 {
                    sums[axis] += point[axis];
                    squares[axis] += point[axis] * point[axis];
                }
            }
        }

        let share = f64::from(under) / f64::from(SAMPLES);
        let share_error = (share * (1.0 - share) / f64::from(SAMPLES)).sqrt();
        let what = format!("attitude {attitude}");
        within(
            cut.volume / box_volume,
            share,
            ERRORS * share_error,
            &format!("{what}: volume"),
        );
        let centre = [cut.x, cut.y, cut.z];
        for axis in 0..3 {
            let under = f64::from(under);
            let mean = sums[axis] / under;
            let error = (SimMath::max((squares[axis] / under) - (mean * mean), 0.0) / under).sqrt();
            within(
                centre[axis],
                mean,
                ERRORS * error,
                &format!("{what}: centre"),
            );
        }

        // The waterplane is how fast the volume grows as the sea rises, and lies on it.
        let step = 1e-5;
        let above = cut_box(low, high, &sea.at_height(sea.height + step));
        let below = cut_box(low, high, &sea.at_height(sea.height - step));
        let growth = (above.volume - below.volume) / (2.0 * step);
        within(
            cut.waterplane,
            growth,
            1e-4 * growth,
            &format!("{what}: waterplane"),
        );
        within(
            sea.depth(cut.plane_x, cut.plane_y, cut.plane_z),
            0.0,
            1e-9,
            &what,
        );
    }
}

#[test]
fn box_cut_is_exact_upright() {
    let low = Vec3::new(0.0, -2.0, -1.0);
    let high = Vec3::new(4.0, 1.0, 2.0);
    let cut = cut_box(low, high, &Hydrostatics::level(0.25));
    within(cut.volume, 4.0 * 2.25 * 3.0, EXACT, "volume");
    within(cut.x, 2.0, EXACT, "x");
    within(cut.y, -0.875, EXACT, "y");
    within(cut.z, 0.5, EXACT, "z");
    within(cut.waterplane, 12.0, EXACT, "waterplane");
    within(cut.plane_x, 2.0, EXACT, "plane x");
    within(cut.plane_y, 0.25, EXACT, "plane y");
    within(cut.plane_z, 0.5, EXACT, "plane z");
    let drowned = cut_box(low, high, &Hydrostatics::level(5.0));
    within(drowned.volume, 36.0, EXACT, "wholly under");
    assert_eq!(drowned.waterplane, 0.0, "no waterplane wholly under");
    let dry = cut_box(low, high, &Hydrostatics::level(-3.0));
    assert_eq!(dry.volume, 0.0, "nothing under wholly above");
}

#[test]
fn box_barge_floats_at_its_draught() {
    let sections = barge(10, 20.0, 3.0, -2.0, 1.0);
    let draught = 1.2;
    let volume = 20.0 * 6.0 * draught;
    let level = Hydrostatics::float_at(&sections, &Hydrostatics::level(0.0), volume);
    within(level.height, -2.0 + draught, EXACT, "afloat at her draught");
    let mut weight = [0.0, -1.0, 0.0];
    let rest = Hydrostatics::rest(&sections, volume, &weight);
    within(rest.trim(), 0.0, EXACT, "no trim");
    within(rest.list(), 0.0, EXACT, "no list");
    within(rest.height, -2.0 + draught, EXACT, "at rest at her draught");

    // A box's GM: KB = draught / 2, BM = beam² / (12 draught); listed a little, the wall-sided
    // lever adds BM / 2 · tan² of the list.
    let gm = (draught * 0.5) + (36.0 / (12.0 * draught)) - (-1.0 + 2.0);
    let heel = Hydrostatics::HEEL;
    let expected = gm + (36.0 / (12.0 * draught) * 0.5 * heel * heel);
    let measured = Hydrostatics::metacentric_height(&sections, volume, &weight, &rest);
    within(measured, expected, 1e-6, "GM of a box barge");

    // Weight off the centreline: she lists toward it until her lift stands under it.
    weight[2] = 0.1;
    let listed = Hydrostatics::rest(&sections, volume, &weight);
    assert!(
        listed.list() > 0.0,
        "weight to starboard lists her to starboard"
    );
    let cut = Hydrostatics::cut_hull(&sections, &listed);
    let lever = Hydrostatics::lever(&cut, &weight, &listed);
    within(lever[1], 0.0, 1e-8, "her lift under her weight");
    within(cut.volume, volume, 1e-6, "displacing her weight");
}

#[test]
fn section_cut_works_upside_down() {
    let house = [
        Vec2::new(-2.0, -2.0),
        Vec2::new(2.0, -2.0),
        Vec2::new(2.0, 0.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(-1.0, 1.0),
        Vec2::new(-1.0, 0.0),
        Vec2::new(-2.0, 0.0),
    ];
    let section = section(3.0, 2.0, &house);

    // Upside down, the world's up her down: the sea takes what stands above y = 0.5 on her —
    // the top of the deckhouse, which now hangs lowest.
    let inverted = Sea::new(0.0, -1.0, 0.0, -0.5);
    let cut = Hydrostatics::cut_section(&section, &inverted);
    within(cut.volume, 1.0 * 2.0, EXACT, "the house's top half under");
    within(cut.x, 3.0, EXACT, "x");
    within(cut.y, 0.75, EXACT, "y");
    within(cut.z, 0.0, EXACT, "z");
    within(
        cut.waterplane,
        2.0 * 2.0,
        EXACT,
        "the house's breadth, her length",
    );
    within(cut.plane_y, 0.5, EXACT, "plane y");

    // Deeper, the sea takes the hull's deck and the house: two shapes, one cut.
    let deeper = Hydrostatics::cut_section(&section, &inverted.at_height(0.5));
    within(
        deeper.volume,
        ((4.0 * 0.5) + (2.0 * 1.0)) * 2.0,
        EXACT,
        "deck and house under",
    );

    // Half her area on the deck's band at y -0.25, half in the house at 0.5.
    within(deeper.y, 0.125, EXACT, "y");
    within(deeper.waterplane, 4.0 * 2.0, EXACT, "waterplane");

    // On her side, starboard up: the sea takes her port side to the centreline.
    let on_side = Hydrostatics::cut_section(&section, &Sea::new(0.0, 0.0, 1.0, 0.0));
    within(
        on_side.volume,
        ((2.0 * 2.0) + 1.0) * 2.0,
        EXACT,
        "her port half",
    );
    assert!(on_side.z < 0.0, "to port");
}

#[test]
fn tilted_box_water_matches_the_cut_at_random_attitudes() {
    // A cell's water (TiltedBox) at random attitudes, and near level where its spreads grow
    // narrow: the volume under a surface and its centre as the box cut by that surface has
    // them, and the height for that volume back where it was.
    let mut rng = SimRng::new(SEED);
    let low = Vec3::new(4.0, -2.5, -3.75);
    let high = Vec3::new(15.0, 0.0, 3.75);
    let capacity = 11.0 * 2.5 * 7.5;
    let mut held = TiltedBox::new(low, high, capacity, 1.0, 1.0);
    let spreads = [1.0, 0.2, 1e-4, 1e-7];
    for attitude in 0..300 {
        let spread = spreads[attitude % 4];
        let mut up_x = rng.randf_range(-spread, spread);
        let mut up_y = 1.0;
        let mut up_z = rng.randf_range(-spread, spread);
        if attitude % 4 == 0 {
            up_x = rng.randf_range(-1.0, 1.0);
            up_y = rng.randf_range(-1.0, 1.0);
            up_z = rng.randf_range(-1.0, 1.0);
        }

        let length = ((up_x * up_x) + (up_y * up_y) + (up_z * up_z)).sqrt();
        let ux = up_x / length;
        let uy = up_y / length;
        let uz = up_z / length;
        held.turn(ux, uy, uz);
        let height = rng.randf_range(held.bottom(), held.top());
        let cut = cut_box(low, high, &Sea::new(ux, uy, uz, height));
        let water = held.volume(height);
        within(
            water,
            cut.volume,
            capacity * 1e-9,
            &format!("volume, attitude {attitude}"),
        );
        within(
            held.height(water),
            height,
            1e-7,
            &format!("height back, attitude {attitude}"),
        );
        if cut.volume > capacity * 1e-3 {
            let centre = held.centre(height);
            let off_x = centre[0] - cut.x;
            let off_y = centre[1] - cut.y;
            let off_z = centre[2] - cut.z;
            assert!(
                ((off_x * off_x) + (off_y * off_y) + (off_z * off_z)).sqrt() < 1e-6,
                "centre, attitude {attitude}"
            );
        }
    }
}

#[test]
fn tilted_box_height_follows_its_turns() {
    // The same water asked of one box at one attitude after another, and turned back: at each
    // the height a box only ever turned there gives it, to the last bit.
    let low = Vec3::new(4.0, -2.5, -3.75);
    let high = Vec3::new(15.0, 0.0, 3.75);
    let capacity = 11.0 * 2.5 * 7.5;
    let mut held = TiltedBox::new(low, high, capacity, 1.0, 1.0);
    let water = capacity * 0.3;
    let ups: [[f64; 3]; 5] = [
        [0.0, 1.0, 0.0],
        [0.28, 0.95, 0.14],
        [-0.6, 0.7, 0.39],
        [0.28, 0.95, 0.14],
        [0.0, 1.0, 0.0],
    ];
    for (at, up) in ups.iter().enumerate() {
        let length = ((up[0] * up[0]) + (up[1] * up[1]) + (up[2] * up[2])).sqrt();
        held.turn(up[0] / length, up[1] / length, up[2] / length);
        let mut fresh = TiltedBox::new(low, high, capacity, 1.0, 1.0);
        fresh.turn(up[0] / length, up[1] / length, up[2] / length);
        assert_eq!(
            held.height(water).to_bits(),
            fresh.height(water).to_bits(),
            "attitude {at}"
        );
    }
}

#[test]
fn tilted_box_sideways_share_scales_its_water_shift_across() {
    let low = Vec3::new(-40.0, -3.0, -14.0);
    let high = Vec3::new(40.0, 0.0, 14.0);
    let capacity = 80.0 * 3.0 * 28.0 * 0.95;
    let heel = 12.0 * std::f64::consts::PI / 180.0;
    let mut whole = TiltedBox::new(low, high, capacity, 1.0, 1.0);
    let mut quarter = TiltedBox::new(low, high, capacity, 1.0, 0.25);
    let water = capacity * 0.3;
    for held in [&mut whole, &mut quarter] {
        held.turn(0.0, SimMath::cos(heel), SimMath::sin(heel));
    }

    let full_height = whole.height(water);
    let full = whole.centre(full_height);
    let cut_height = quarter.height(water);
    let cut = quarter.centre(cut_height);
    assert!(
        full[2].abs() > 1.0,
        "the whole shift moves her water across"
    );
    within(cut[2], full[2] * 0.25, 1e-9, "a quarter as far across");
    assert_eq!(cut[0], full[0], "along her as the whole box");
    assert_eq!(cut[1], full[1], "up as the whole box");
}

#[test]
fn a_cell_shifts_its_water_wholly_unless_told() {
    assert_eq!(
        FloodCell::default().sideways,
        1.0,
        "a cell's water shifts wholly by default"
    );
    let low = Vec3::new(4.0, -2.5, -3.75);
    let high = Vec3::new(15.0, 0.0, 3.75);
    let capacity = 11.0 * 2.5 * 7.5;
    let mut plain = TiltedBox::new(low, high, capacity, 1.0, 1.0);
    let mut whole = TiltedBox::new(low, high, capacity, 1.0, 1.0);
    for held in [&mut plain, &mut whole] {
        held.turn(0.28, 0.95, 0.14);
    }

    let water = capacity * 0.4;
    let whole_height = whole.height(water);
    let plain_height = plain.height(water);
    assert_eq!(whole.centre(whole_height), plain.centre(plain_height));
}

pub fn section(x: f64, length: f64, outline: &[Vec2]) -> HullSection {
    HullSection {
        x,
        length,
        outline: outline.to_vec(),
    }
}

pub fn barge(count: i32, length: f64, half_beam: f64, keel: f64, deck: f64) -> Vec<HullSection> {
    let rectangle = [
        Vec2::new(-half_beam, keel),
        Vec2::new(half_beam, keel),
        Vec2::new(half_beam, deck),
        Vec2::new(-half_beam, deck),
    ];
    (0..count)
        .map(|index| {
            let x = (-length * 0.5) + (length * (f64::from(index) + 0.5) / f64::from(count));
            section(x, length / f64::from(count), &rectangle)
        })
        .collect()
}
