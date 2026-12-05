//! The sim's random numbers (`SimRng.cs`): PCG32, draw for draw what Godot's
//! RandomNumberGenerator gives for the same seed, so a stream derived as the Godot game
//! derives it deals the same spawns, hits and bonuses. State is the whole generator (D5).

use crate::sim_math::SimMath;

const MULTIPLIER: u64 = 6364136223846793005;
const INCREMENT: u64 = (1442695040888963407u64 << 1) | 1;

/// A PCG32 stream (C# `SimRng`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SimRng {
    state: u64,
    seed: u64,
}

impl Default for SimRng {
    fn default() -> Self {
        SimRng::new(0)
    }
}

impl SimRng {
    pub fn new(seed: i64) -> Self {
        let mut rng = SimRng { state: 0, seed: 0 };
        rng.set_seed(seed);
        rng
    }

    pub fn seed(&self) -> i64 {
        self.seed as i64
    }

    /// Seeds the stream as Godot's `seed = …` does.
    pub fn set_seed(&mut self, value: i64) {
        self.seed = value as u64;
        self.state = 0;
        self.randi();
        self.state = self.state.wrapping_add(self.seed);
        self.randi();
    }

    pub fn state(&self) -> i64 {
        self.state as i64
    }

    pub fn set_state(&mut self, value: i64) {
        self.state = value as u64;
    }

    /// The next 32 bits.
    pub fn randi(&mut self) -> u32 {
        let old = self.state;
        self.state = old.wrapping_mul(MULTIPLIER).wrapping_add(INCREMENT);
        let xorshifted = (((old >> 18) ^ old) >> 27) as u32;
        let rot = (old >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// A number in 0…1, the value Godot's randf answers (a 32-bit float there, held
    /// exactly here). Two draws.
    pub fn randf(&mut self) -> f64 {
        let exponent_source = self.randi();
        if exponent_source == 0 {
            return 0.0;
        }

        // Godot: ldexp((float)(rand() | 0x80000001), -32 - clz(exponentSource)). The
        // cast to a 32-bit float keeps 24 bits, rounding to nearest; the low bit is
        // always set, so a tie cannot happen. Done in whole numbers so every machine
        // agrees.
        let mantissa_source = self.randi() | 0x80000001;
        let mantissa = (mantissa_source >> 8) + u32::from((mantissa_source & 0xFF) > 0x80);
        let shift = 8 - 32 - exponent_source.leading_zeros() as i32;
        mantissa as f64 * SimMath::power_of_two(shift)
    }

    /// A number in from…to, as Godot's randf_range: one `randf`, scaled. Godot takes both
    /// ends as 32-bit floats and scales in them — the difference, the product and the sum
    /// each rounded to one — so the answer is a 32-bit float's, held exactly here.
    pub fn randf_range(&mut self, from: f64, to: f64) -> f64 {
        let least = SimMath::round_to_single(from);
        let span = SimMath::round_to_single(SimMath::round_to_single(to) - least);
        SimMath::round_to_single(SimMath::round_to_single(self.randf() * span) + least)
    }

    /// A whole number in from…to, both ends included, in either order.
    pub fn randi_range(&mut self, from: i32, to: i32) -> i32 {
        if from == to {
            return from;
        }

        let min = if from < to { from as i64 } else { to as i64 };
        let max = if from < to { to as i64 } else { from as i64 };
        let span = (max - min) as u32;
        if span == u32::MAX {
            return (self.randi() as i64 + min) as i32;
        }

        (self.bounded(span + 1) as i64 + min) as i32
    }

    fn bounded(&mut self, bound: u32) -> u32 {
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let draw = self.randi();
            if draw >= threshold {
                return draw % bound;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SimRng;
    use crate::sim_math::SimMath;

    struct Stream {
        seed: i64,
        seeded_state: i64,
        ints: [u32; 4],
        state_after_ints: i64,
        floats: [f32; 4],
        ranged: [i32; 6],
        float_range_a: f64,
        float_range_b: f64,
        final_state: i64,
    }

    /// What Godot 4.7.1's RandomNumberGenerator printed for the same calls in the same
    /// order (SimRngTests.DrawsWhatGodotDraws).
    const STREAMS: [Stream; 5] = [
        Stream {
            seed: 0,
            seeded_state: -8330585842245805678,
            ints: [881477183, 1327520283, 692503688, 2153658078],
            state_after_ints: 5735713945700390950,
            floats: [0.35858086, 0.16886616, 0.8592844, 0.4720523],
            ranged: [0, 2, -3, 3, 78826807, -1722911972],
            float_range_a: -0.9336209,
            float_range_b: 0.0007100023,
            final_state: 7507558396522538461,
        },
        Stream {
            seed: 1,
            seeded_state: -1966449618399012673,
            ints: [1811587497, 683407368, 2033395789, 2375931748],
            state_after_ints: -5114255963836862429,
            floats: [0.5098096, 0.7420217, 0.5238704, 0.047453605],
            ranged: [0, 3, -1, 5, 1007932533, -1794889190],
            float_range_a: 3.3896546,
            float_range_b: 0.0002960723,
            final_state: -6687483403167069034,
        },
        Stream {
            seed: 1701,
            seeded_state: 7273103727351848851,
            ints: [3955875504, 4277695469, 767740247, 4183601152],
            state_after_ints: -3319028467615990729,
            floats: [0.5694602, 0.5756972, 0.61385804, 0.16884331],
            ranged: [0, 5, 0, 8, 1519161240, -1295992676],
            float_range_a: -1.1542428,
            float_range_b: 0.0007882468,
            final_state: 8529449610303254810,
        },
        Stream {
            seed: -5,
            seeded_state: -3257778814060667471,
            ints: [1375664790, 3233470852, 2332301320, 430745047],
            state_after_ints: 4645331272258002997,
            floats: [0.289787, 0.7223472, 0.8806126, 0.13117953],
            ranged: [0, 1, 0, 7, 2126523628, 2076102018],
            float_range_a: 5.6856165,
            float_range_b: 0.0007223099,
            final_state: 4695791100132369472,
        },
        Stream {
            seed: 9223372036854775807,
            seeded_state: -5471350029237822875,
            ints: [4170432008, 1676574689, 3789296211, 17063833],
            state_after_ints: 7362311818382868521,
            floats: [0.19421153, 0.01731948, 0.82946455, 0.5758367],
            ranged: [0, 4, 2, 2, 1177520406, -75901255],
            float_range_a: 1.5368915,
            float_range_b: 0.000515881,
            final_state: -5967515914352181468,
        },
    ];

    const RANGES: [[i32; 2]; 6] = [
        [0, 0],
        [1, 6],
        [-3, 3],
        [10, 2],
        [0, i32::MAX],
        [i32::MIN, i32::MAX],
    ];

    #[test]
    fn draws_what_godot_draws() {
        for stream in &STREAMS {
            let mut rng = SimRng::new(stream.seed);
            assert_eq!(rng.seed(), stream.seed);
            assert_eq!(rng.state(), stream.seeded_state);
            for expected in stream.ints {
                assert_eq!(rng.randi(), expected);
            }

            assert_eq!(rng.state(), stream.state_after_ints);
            for expected in stream.floats {
                // Godot printed the shortest text that reads back as its 32-bit float.
                assert_eq!(rng.randf() as f32, expected);
            }

            for (index, range) in RANGES.iter().enumerate() {
                assert_eq!(
                    rng.randi_range(range[0], range[1]),
                    stream.ranged[index],
                    "range {index}"
                );
            }

            // Godot scales in 32-bit floats and printed the shortest text that reads back as its answer.
            assert_eq!(
                rng.randf_range(-2.5, 7.25),
                stream.float_range_a as f32 as f64
            );
            assert_eq!(
                rng.randf_range(0.0, 1e-3),
                stream.float_range_b as f32 as f64
            );
            assert_eq!(rng.state(), stream.final_state);
        }
    }

    /// The cast is the test's own, not the sim's: it tells what a 32-bit float is.
    fn as_single(value: f64) -> f64 {
        value as f32 as f64
    }

    #[test]
    fn round_to_single_rounds_as_a_cast_to_a_thirty_two_bit_float() {
        let mut rng = SimRng::new(7);
        let edges = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            0.1,
            16777217.0,
            16777219.0,
            1.0000000596046448,
            1.0000001788139343,
            1e-40,
            -1e-40,
            1.4e-45,
            7e-46,
            3.4028234663852886e38,
            3.4028235677973366e38,
            1e39,
            -1e39,
            f64::INFINITY,
            f64::NEG_INFINITY,
            4.9e-324,
        ];
        for edge in edges {
            assert_eq!(
                SimMath::round_to_single(edge).to_bits(),
                as_single(edge).to_bits(),
                "{edge:e}"
            );
        }

        assert!(SimMath::round_to_single(f64::NAN).is_nan());
        for _ in 0..20000 {
            // Any bits at all, then numbers of every size a float holds.
            let high = rng.randi() as u64;
            let bits = (high << 32) | rng.randi() as u64;
            let any = f64::from_bits(bits);
            let sized = (rng.randf() - 0.5) * SimMath::power_of_two(rng.randi_range(-160, 130));
            for value in [any, sized] {
                if value.is_nan() {
                    continue;
                }

                assert_eq!(
                    SimMath::round_to_single(value).to_bits(),
                    as_single(value).to_bits(),
                    "{value:e}"
                );
            }
        }
    }

    #[test]
    fn randf_is_exactly_a_thirty_two_bit_float() {
        let mut rng = SimRng::new(42);
        for _ in 0..10000 {
            let value = rng.randf();
            assert!((0.0..=1.0).contains(&value));
            assert_eq!(as_single(value), value);
        }
    }

    #[test]
    fn state_is_the_whole_generator() {
        let mut rng = SimRng::default();
        rng.set_state(123456789);
        assert_eq!(rng.randi(), 0);
        assert_eq!(rng.state(), 1188550798228355664);
        assert_eq!(rng.randf() as f32, 0.67291796f32);

        let mut first = SimRng::new(1701);
        first.randi();
        let mut second = SimRng::new(9);
        second.set_state(first.state());
        for _ in 0..20 {
            assert_eq!(second.randi(), first.randi());
        }
    }
}
