//! Presentation only; where a sum is the sim's own (unclamped lerp), use `SimMath`.

use glam::Vec4;
use sim::sim_math::SimMath;

/// The sim's (`data/physics/sea.json`), m/s².
pub const GRAVITY_F64: f64 = 9.81;
pub(crate) const GRAVITY: f32 = GRAVITY_F64 as f32;

/// splitmix64's last steps.
fn stirred(mut mixed: u64) -> u64 {
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

/// xorshift64*, presentation only.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draws(u64);

impl Draws {
    pub fn new(seed: u64) -> Draws {
        // splitmix64 of the seed: never zero, and near seeds far apart.
        Draws::from_state(stirred(seed.wrapping_add(0x9E37_79B9_7F4A_7C15)))
    }

    /// Unmixed; a zero state, which would draw zeros for ever, is replaced.
    pub fn from_state(state: u64) -> Draws {
        Draws(if state == 0 {
            0x2545_F491_4F6C_DD1D
        } else {
            state
        })
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// [0, 1), as .NET's `NextDouble` as a float.
    pub fn share(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn share_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// [0, 1), the same on every machine (splitmix64, where a sine hung on the platform's `sin`).
pub fn unit(stream: u32, index: i64) -> f64 {
    let mixed = (index as u64)
        ^ (stream as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ 0x9E37_79B9_7F4A_7C15;
    (stirred(mixed) >> 11) as f64 / (1u64 << 53) as f64
}

pub(crate) fn fnv1a(values: &[u64]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for value in values {
        for byte in value.to_le_bytes() {
            hash ^= byte as u32;
            hash = hash.wrapping_mul(0x0100_0193);
        }
    }
    hash
}

/// The first `most` as a full sort would put them; the rest are left unordered behind.
pub(crate) fn first_of<T>(
    items: &mut [T],
    most: usize,
    order: impl Fn(&T, &T) -> std::cmp::Ordering + Copy,
) -> &[T] {
    if items.len() > most {
        items.select_nth_unstable_by(most, order);
    }
    let kept = items.len().min(most);
    items[..kept].sort_unstable_by(order);
    &items[..kept]
}

/// Unity's `Mathf.Lerp`: the share clamped.
pub fn lerp(from: f32, to: f32, share: f32) -> f32 {
    from + ((to - from) * share.clamp(0.0, 1.0))
}

pub fn clamp01(value: f64) -> f64 {
    value.clamp(0.0, 1.0)
}

/// `to` under `from` eases down.
pub fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    ease(((x - from) / (to - from)).clamp(0.0, 1.0))
}

/// From 0 to 1 and still at both, as a smoothstep goes.
pub fn ease(t: f32) -> f32 {
    t * t * (3.0 - (2.0 * t))
}

/// The first of those joined with `at`, each telling one nearer it; shortens the way it went.
pub fn root(of: &mut [usize], mut at: usize) -> usize {
    while of[at] != at {
        of[at] = of[of[at]];
        at = of[at];
    }
    at
}

pub(crate) fn smoothstep_f64(from: f64, to: f64, x: f64) -> f64 {
    SimMath::ease(((x - from) / (to - from)).clamp(0.0, 1.0))
}

/// Unity's `Mathf.GammaToLinearSpace`: the sRGB curve.
pub(crate) fn gamma_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else if value < 1.0 {
        ((value + 0.055) / 1.055).powf(2.4)
    } else {
        value.powf(2.2)
    }
}

/// Unity's `Mathf.LinearToGammaSpace`.
pub(crate) fn linear_to_gamma(value: f32) -> f32 {
    if value <= 0.0 {
        0.0
    } else if value <= 0.003_130_8 {
        12.92 * value
    } else if value < 1.0 {
        (1.055 * value.powf(1.0 / 2.4)) - 0.055
    } else {
        value.powf(1.0 / 2.2)
    }
}

/// Unity's `Color.linear`: alpha kept.
pub fn linear(colour: Vec4) -> Vec4 {
    Vec4::new(
        gamma_to_linear(colour.x),
        gamma_to_linear(colour.y),
        gamma_to_linear(colour.z),
        colour.w,
    )
}

/// Unity's `Color.gamma`.
pub(crate) fn gamma(colour: Vec4) -> Vec4 {
    Vec4::new(
        linear_to_gamma(colour.x),
        linear_to_gamma(colour.y),
        linear_to_gamma(colour.z),
        colour.w,
    )
}

/// Unity's `Color.Lerp`: the share clamped, every channel.
pub(crate) fn lerp_colour(from: Vec4, to: Vec4, share: f32) -> Vec4 {
    from.lerp(to, share.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_is_under_one_and_even() {
        for stream in 0..4 {
            let units: Vec<f64> = (-500..500).map(|index| unit(stream, index)).collect();
            assert!(units.iter().all(|u| (0.0..1.0).contains(u)));
            for tenth in 0..10 {
                let low = tenth as f64 / 10.0;
                let within = units
                    .iter()
                    .filter(|&&u| (low..low + 0.1).contains(&u))
                    .count();
                assert!((70..130).contains(&within), "{stream}: {within} in {low}");
            }
        }
        assert_ne!(unit(0, 1), unit(1, 1), "each stream its own");
    }

    #[test]
    fn a_stream_from_a_state_draws_xorshift64_star() {
        let mut draws = Draws::from_state(1912);
        let mut state: u64 = 1912;
        for _ in 0..8 {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            assert_eq!(draws.next_u64(), state.wrapping_mul(0x2545_F491_4F6C_DD1D));
        }
    }
}
