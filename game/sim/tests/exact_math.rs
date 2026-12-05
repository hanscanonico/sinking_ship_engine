//! The sim's own trigonometry, power and rounding (`ExactMath`, `SimMath`), three ways
//! (ExactMathTests.cs): to the bit against the table every platform is held to
//! (`tests/golden/exact_math.txt`), within a unit in the last place of this platform's own
//! library over seeded numbers, and at the edges — zeros and their signs, the infinities,
//! NaN, the quarter turns.
//!
//! The platform's functions are called here, and only here, to measure the sim's against.
//! The numbers asked are written as the C# test writes them, π's neighbours too.

#![allow(
    clippy::disallowed_methods,
    clippy::approx_constant,
    clippy::manual_is_multiple_of
)]

mod common;

use common::hex;
use sim::{ExactMath, SimMath};

const SAMPLED: usize = 200_000;

/// C#'s `double.NaN`: the quiet NaN with its sign set, as x86-64 makes 0/0. Rust's
/// `f64::NAN` has it clear, and the table writes an asked NaN's bits.
const CS_NAN: f64 = f64::from_bits(0xFFF8000000000000);

/// C#'s `double.Epsilon`: the least subnormal, not Rust's `f64::EPSILON`.
const CS_EPSILON: f64 = f64::from_bits(1);

const EDGES: [f64; 54] = [
    0.0,
    -0.0,
    CS_EPSILON,
    -CS_EPSILON,
    2.2250738585072014e-308,
    1e-300,
    -1e-300,
    1e-20,
    7.450580596923828e-09,
    3.725290298461914e-09,
    1e-5,
    0.1,
    0.25,
    0.4375,
    0.5,
    -0.5,
    0.6744,
    0.6875,
    0.7853981633974483,
    0.7853981633974484,
    0.975,
    0.9999999999999999,
    1.0,
    -1.0,
    1.0000000000000002,
    1.1875,
    1.5,
    1.5707963267948966,
    -1.5707963267948966,
    2.0,
    2.4375,
    2.356194490192345,
    3.0,
    3.141592653589793,
    -3.141592653589793,
    4.71238898038469,
    6.283185307179586,
    10.0,
    100.0,
    1e5,
    1647099.3291652855,
    1647099.3291652858,
    1e10,
    1e15,
    9007199254740992.0,
    1e22,
    7.378697629483821e19,
    1e100,
    1e300,
    f64::MAX,
    -f64::MAX,
    f64::INFINITY,
    f64::NEG_INFINITY,
    CS_NAN,
];

const OF_ONE: [&str; 8] = [
    "sin", "cos", "tan", "atan", "asin", "round", "even", "single",
];

const OF_TWO: [&str; 2] = ["atan2", "pow"];

/// A function of the table's by its name there.
fn worked(name: &str, a: f64, b: f64) -> f64 {
    match name {
        "sin" => SimMath::sin(a),
        "cos" => SimMath::cos(a),
        "tan" => SimMath::tan(a),
        "atan" => SimMath::atan(a),
        "asin" => ExactMath::asin(a),
        "round" => SimMath::round_half_away(a),
        "even" => SimMath::round_half_even(a),
        "single" => SimMath::round_to_single(a),
        "atan2" => SimMath::atan2(a, b),
        "pow" => SimMath::pow(a, b),
        _ => panic!("{name}"),
    }
}

/// Seeded numbers from whole-number arithmetic alone (splitmix64), so every machine draws the same.
struct Numbers {
    state: u64,
}

impl Numbers {
    fn new(seed: usize) -> Self {
        Numbers { state: seed as u64 }
    }

    /// A number within a span either side of nothing.
    fn within(&mut self, span: f64) -> f64 {
        ((((self.next() >> 11) as f64) * (1.0 / 9007199254740992.0) * 2.0) - 1.0) * span
    }

    /// Any finite double: its bits drawn, so every size comes as often.
    fn any(&mut self) -> f64 {
        loop {
            let drawn = f64::from_bits(self.next());
            if drawn.is_finite() {
                return drawn;
            }
        }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
}

fn pair(name: &str, numbers: &mut Numbers, i: usize) -> (f64, f64) {
    if name == "atan2" {
        return if i % 3 == 0 {
            let a = numbers.any();
            (a, numbers.any())
        } else {
            let a = numbers.within(10.0);
            (a, numbers.within(10.0))
        };
    }

    match i % 5 {
        0 => {
            let a = numbers.within(50.0).abs();
            (a, numbers.within(8.0))
        }
        1 => {
            let a = numbers.any().abs();
            (a, numbers.within(3.0))
        }
        2 => {
            // A number near one to a great power, past 2^31 as often as not: fdlibm's
            // own constants are a hundred units in the last place out here.
            let a = 1.0 + (numbers.within(1.0) * (if i % 2 == 0 { 1e-6 } else { 3e-10 }));
            (a, numbers.within(if i % 2 == 0 { 1e10 } else { 1e13 }))
        }
        3 => {
            let a = numbers.within(20.0);
            (a, SimMath::floor(numbers.within(40.0)))
        }
        _ => {
            let a = numbers.within(4.0).abs();
            (a, numbers.within(700.0))
        }
    }
}

#[test]
fn every_platform_works_the_table_to_the_bit() {
    let mut text = String::new();
    for name in OF_ONE {
        let mut numbers = Numbers::new(name.len() + 77);
        let mut asked: Vec<f64> = EDGES.to_vec();
        for i in 0..100 {
            asked.push(if i % 2 == 0 {
                numbers.within(if name == "asin" { 1.0 } else { 12.0 })
            } else {
                numbers.any()
            });
        }

        for a in asked {
            text.push_str(&format!(
                "{name} {} {}\n",
                hex(a),
                hex(worked(name, a, 0.0))
            ));
        }
    }

    for name in OF_TWO {
        let mut numbers = Numbers::new(name.len() + 78);
        let mut asked: Vec<(f64, f64)> = Vec::new();
        for edge in (0..EDGES.len()).step_by(4) {
            for b in [
                0.0,
                -0.0,
                0.5,
                -1.0,
                3.0,
                1.0 / 3.0,
                4294967297.0,
                f64::NEG_INFINITY,
                CS_NAN,
            ] {
                asked.push((EDGES[edge], b));
                asked.push((b, EDGES[edge]));
            }
        }

        for i in 0..250 {
            asked.push(pair(name, &mut numbers, i));
        }

        for (a, b) in asked {
            text.push_str(&format!(
                "{name} {} {} {}\n",
                hex(a),
                hex(b),
                hex(worked(name, a, b))
            ));
        }
    }

    common::check_golden("exact_math", &text);
}

/// A double's place in their order, so two neighbours are one apart.
fn place(value: f64) -> i64 {
    let bits = value.to_bits() as i64;
    if bits < 0 {
        i64::MIN.wrapping_sub(bits)
    } else {
        bits
    }
}

/// How many doubles apart the sim's answer and the platform's are, nothing when both are
/// NaN: none or one, and more fails.
fn apart(name: &str, a: f64, b: f64, platforms: f64) -> u64 {
    let ours = worked(name, a, b);
    if ours.is_nan() || platforms.is_nan() {
        assert_eq!(
            ours.is_nan(),
            platforms.is_nan(),
            "{name} {} {}: NaN for one alone",
            hex(a),
            hex(b)
        );
        return 0;
    }

    let apart = place(ours).wrapping_sub(place(platforms)).unsigned_abs();
    assert!(
        apart <= 1,
        "{name} {} {}: {}, the platform's {}",
        hex(a),
        hex(b),
        hex(ours),
        hex(platforms)
    );
    apart
}

/// A function of one number against the platform's, over seeded numbers of every size.
fn held(name: &str, platforms: fn(f64) -> f64, asked: fn(f64) -> f64) {
    let mut numbers = Numbers::new(name.len());
    let mut off = 0;
    for edge in EDGES {
        off += apart(name, asked(edge), 0.0, platforms(asked(edge)));
    }

    for i in 0..SAMPLED {
        let drawn = if i % 4 == 3 {
            numbers.any()
        } else {
            numbers.within(match i % 4 {
                0 => 1.0,
                1 => 12.0,
                _ => 1e6,
            })
        };
        let a = asked(drawn);
        off += apart(name, a, 0.0, platforms(a));
    }

    println!(
        "{name}: one ulp from the platform's at {off} of {}, never more",
        SAMPLED + EDGES.len()
    );
}

fn same_number(x: f64) -> f64 {
    x
}

#[test]
fn the_sine_cosine_and_tangent_are_the_platforms_within_a_unit_in_the_last_place() {
    held("sin", f64::sin, same_number);
    held("cos", f64::cos, same_number);
    held("tan", f64::tan, same_number);
}

/// The doubles nearest a whole count of quarter turns, where what is left of the angle
/// is all cancellation, and those nearest a great count, past where π/2 in three parts
/// is enough (2^20 quarter turns).
#[test]
fn the_quarter_turns_are_the_platforms_within_a_unit_in_the_last_place() {
    let mut off = 0;
    let mut asked = 0;
    for turn in 1..=40000 {
        let turn = turn as f64;
        for angle in [
            turn * 1.5707963267948966,
            -turn * 1.5707963267948966,
            turn * 1048576.0 * 1.5707963267948966,
        ] {
            off += apart("sin", angle, 0.0, angle.sin());
            off += apart("cos", angle, 0.0, angle.cos());
            off += apart("tan", angle, 0.0, angle.tan());
            asked += 3;
        }
    }

    println!("quarter turns: one ulp from the platform's at {off} of {asked}, never more");
}

#[test]
fn the_arcs_are_the_platforms_within_a_unit_in_the_last_place() {
    held("atan", f64::atan, same_number);
    held("asin", f64::asin, |x| SimMath::clamp(x, -1.0, 1.0));
    let mut numbers = Numbers::new(5);
    let mut off = 0;
    for i in 0..SAMPLED {
        let (a, b) = pair("atan2", &mut numbers, i);
        off += apart("atan2", a, b, a.atan2(b));
    }

    println!("atan2: one ulp from the platform's at {off} of {SAMPLED}, never more");
}

#[test]
fn the_power_is_the_platforms_within_a_unit_in_the_last_place() {
    let mut numbers = Numbers::new(6);
    let mut off = 0;
    for i in 0..SAMPLED {
        let (a, b) = pair("pow", &mut numbers, i);
        off += apart("pow", a, b, a.powf(b));
    }

    println!("pow: one ulp from the platform's at {off} of {SAMPLED}, never more");
}

/// The cast is the test's own, not the sim's: it tells what a 32-bit float is.
fn as_single(value: f64) -> f64 {
    value as f32 as f64
}

#[test]
fn the_rounding_is_the_runtimes_to_the_bit() {
    let mut numbers = Numbers::new(7);
    let mut asked: Vec<f64> = EDGES.to_vec();
    asked.extend_from_slice(&[
        0.49999999999999994,
        -0.49999999999999994,
        0.5,
        1.5,
        2.5,
        -2.5,
        4503599627370495.5,
        4503599627370496.5,
        -0.3,
    ]);
    for i in 0..SAMPLED {
        let any = numbers.any();
        asked.push(match i % 3 {
            0 => any,
            1 => numbers.within(1e6),
            _ => SimMath::floor(numbers.within(1e6)) + 0.5,
        });
    }

    for a in asked {
        assert_eq!(
            hex(SimMath::round_half_away(a)),
            hex(a.round()),
            "half away, {}",
            hex(a)
        );
        assert_eq!(
            hex(SimMath::round_half_even(a)),
            hex(a.round_ties_even()),
            "half to even, {}",
            hex(a)
        );
        if !a.is_nan() {
            assert_eq!(
                hex(SimMath::round_to_single(a)),
                hex(as_single(a)),
                "to a 32-bit float, {}",
                hex(a)
            );
        }
    }
}

/// Every place a double can round to a 32-bit float awkwardly — a float, the halfway
/// point between it and the next, a double's last place either side of both — at every
/// exponent a float has, through its subnormals, to the edge of its overflow and under
/// its least step, rounds as a cast to a float rounds it.
#[test]
fn every_floats_edges_round_as_a_cast_rounds_them() {
    let mut numbers = Numbers::new(11);
    let mut asked = vec![
        SimMath::power_of_two(-150),
        SimMath::power_of_two(-151),
        SimMath::power_of_two(-149) * 1.5,
        SimMath::power_of_two(-1022),
        SimMath::power_of_two(-1074),
        f32::MAX as f64,
        SimMath::power_of_two(128) - SimMath::power_of_two(103),
        SimMath::power_of_two(128) - SimMath::power_of_two(104),
        SimMath::power_of_two(128),
        SimMath::power_of_two(1023),
        f64::MAX,
        CS_EPSILON,
    ];
    for exponent in -150..=128 {
        for _ in 0..64 {
            // A float of that exponent, or a subnormal one under 2^-126.
            let step = SimMath::power_of_two(SimMath::max_i32(exponent, -126) - 23);
            let whole = SimMath::floor(numbers.within(1.0) * 8388608.0) + 8388608.0;
            let near = if exponent < -126 {
                SimMath::floor(numbers.within(1.0) * 8388608.0) * step
            } else {
                whole * step
            };
            let halfway = near + (step * 0.5);
            for at in [near, halfway] {
                let bits = at.to_bits() as i64;
                asked.push(at);
                asked.push(f64::from_bits(bits.wrapping_add(1) as u64));
                asked.push(f64::from_bits(bits.wrapping_sub(1) as u64));
            }
        }
    }

    for a in asked {
        for signed in [a, -a] {
            assert_eq!(
                hex(SimMath::round_to_single(signed)),
                hex(as_single(signed)),
                "to a 32-bit float, {}",
                hex(signed)
            );
        }
    }
}

/// Two to every whole power is what doubling or halving one that many times comes to,
/// written in its bits or not: down through the subnormals to nothing, up to infinity.
#[test]
fn the_powers_of_two_are_the_doublings_and_halvings() {
    for exponent in -1100..=1100 {
        let mut halved = 1.0;
        for _ in 0..exponent.max(0) {
            halved *= 2.0;
        }

        for _ in exponent.min(0)..0 {
            halved *= 0.5;
        }

        assert_eq!(
            hex(SimMath::power_of_two(exponent)),
            hex(halved),
            "two to the {exponent}"
        );
    }
}

#[inline(never)]
fn times_plus(a: f64, b: f64, c: f64) -> f64 {
    (a * b) + c
}

/// The sim counts on a * b + c being a product rounded and then a sum rounded. A compiler
/// that fuses the two answers 2^-54 here, and every digest with it. This is the test's own
/// code, not the sim's: it tells of the compiler it was built by.
#[test]
fn a_product_is_rounded_before_it_is_added_to() {
    let a = std::hint::black_box(1.0 + 7.450580596923828e-09);
    let c = std::hint::black_box(-(1.0 + 1.4901161193847656e-08));
    assert_eq!(
        times_plus(a, a, c),
        0.0,
        "(1 + 2^-27)² − (1 + 2^-26), the square rounded first"
    );
}

fn same(worked: f64, expected: f64) {
    assert_eq!(hex(worked), hex(expected));
}

#[test]
fn the_edges_are_c99s() {
    let inf = f64::INFINITY;
    let nan = CS_NAN;
    let half_pi = 1.5707963267948966;
    let pi = 3.141592653589793;

    same(SimMath::sin(0.0), 0.0);
    same(SimMath::sin(-0.0), -0.0);
    same(SimMath::sin(CS_EPSILON), CS_EPSILON);
    same(SimMath::cos(0.0), 1.0);
    same(SimMath::cos(-0.0), 1.0);
    same(SimMath::tan(-0.0), -0.0);
    same(SimMath::atan(-0.0), -0.0);
    same(SimMath::atan(inf), half_pi);
    same(SimMath::atan(-inf), -half_pi);
    same(ExactMath::asin(-0.0), -0.0);
    same(ExactMath::asin(1.0), half_pi);
    same(ExactMath::asin(-1.0), -half_pi);
    same(SimMath::asin(2.0), SimMath::PI / 2.0);
    same(SimMath::asin(-2.0), -SimMath::PI / 2.0);
    for none in [
        SimMath::sin(inf),
        SimMath::cos(-inf),
        SimMath::tan(inf),
        SimMath::sin(nan),
        SimMath::atan(nan),
        ExactMath::asin(1.0000000000000002),
        ExactMath::asin(nan),
        SimMath::atan2(nan, 1.0),
        SimMath::atan2(1.0, nan),
        SimMath::pow(-8.0, 1.0 / 3.0),
        SimMath::pow(nan, 2.0),
        SimMath::pow(2.0, nan),
        SimMath::pow(-1.0, 0.5),
        SimMath::sin(f64::NAN),
    ] {
        assert_eq!(hex(none), "fff8000000000000", "the one NaN");
    }

    same(SimMath::atan2(0.0, 1.0), 0.0);
    same(SimMath::atan2(-0.0, 1.0), -0.0);
    same(SimMath::atan2(0.0, -1.0), pi);
    same(SimMath::atan2(-0.0, -1.0), -pi);
    same(SimMath::atan2(0.0, 0.0), 0.0);
    same(SimMath::atan2(-0.0, 0.0), -0.0);
    same(SimMath::atan2(0.0, -0.0), pi);
    same(SimMath::atan2(-0.0, -0.0), -pi);
    same(SimMath::atan2(1.0, 0.0), half_pi);
    same(SimMath::atan2(-1.0, -0.0), -half_pi);
    same(SimMath::atan2(inf, inf), pi / 4.0);
    same(SimMath::atan2(-inf, inf), -pi / 4.0);
    same(SimMath::atan2(inf, -inf), 3.0 * (pi / 4.0));
    same(SimMath::atan2(1.0, inf), 0.0);
    same(SimMath::atan2(-1.0, inf), -0.0);
    same(SimMath::atan2(1.0, -inf), pi);
    same(SimMath::atan2(-1.0, -inf), -pi);
    same(SimMath::atan2(inf, 1.0), half_pi);
    same(SimMath::atan2(1e300, -1e-300), half_pi);
    same(SimMath::atan2(-1e300, -1e-300), -half_pi);
    same(SimMath::atan2(1e-300, -1e300), pi);

    same(SimMath::pow(0.0, 0.0), 1.0);
    same(SimMath::pow(nan, 0.0), 1.0);
    same(SimMath::pow(1.0, nan), 1.0);
    same(SimMath::pow(-1.0, inf), 1.0);
    same(SimMath::pow(-1.0, -inf), 1.0);
    same(SimMath::pow(0.5, inf), 0.0);
    same(SimMath::pow(0.5, -inf), inf);
    same(SimMath::pow(2.0, inf), inf);
    same(SimMath::pow(2.0, -inf), 0.0);
    same(SimMath::pow(0.0, -1.0), inf);
    same(SimMath::pow(-0.0, -1.0), -inf);
    same(SimMath::pow(-0.0, -2.0), inf);
    same(SimMath::pow(-0.0, 3.0), -0.0);
    same(SimMath::pow(-0.0, 2.0), 0.0);
    same(SimMath::pow(-inf, 3.0), -inf);
    same(SimMath::pow(-inf, -3.0), -0.0);
    same(SimMath::pow(inf, -1.0), 0.0);
    same(SimMath::pow(-2.0, 3.0), -8.0);
    same(SimMath::pow(-2.0, 4.0), 16.0);
    same(SimMath::pow(-2.0, -1.0), -0.5);
    same(SimMath::pow(2.0, 10.0), 1024.0);
    same(SimMath::pow(2.0, -1074.0), CS_EPSILON);
    same(SimMath::pow(2.0, -1075.0), 0.0);
    same(SimMath::pow(2.0, 1023.0), 8.98846567431158e307);
    same(SimMath::pow(2.0, 1024.0), inf);
    same(SimMath::pow(-2.0, 1025.0), -inf);
    same(SimMath::pow(10.0, 2.0), 100.0);
    same(SimMath::pow(9.0, 0.5), 3.0);
    same(SimMath::pow(8.0, 1.0 / 3.0), 2.0);
    same(SimMath::pow(1e-320, 0.5), 1e-320f64.sqrt());
    same(SimMath::pow(0.999999, 1e15), 0.0);
    same(SimMath::pow(1.000001, 1e15), inf);
    same(SimMath::pow(-1.000001, 4294967297.0), -inf);
    assert!(
        apart(
            "pow",
            -1.0000000001,
            4294967297.0,
            (-1.0000000001f64).powf(4294967297.0)
        ) <= 1
    );
}
