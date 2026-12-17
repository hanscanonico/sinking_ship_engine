//! The space the ears are in: early reflections, then two feedback tanks, a closet's and a hall's.

use crate::spatial::one_pole_coefficient;

/// Lines a tank's feedback runs through; a power of two, for the Hadamard mix.
const LINES: usize = 8;

/// Samples at 48 kHz, no two sharing a factor, so the tail rings on no one note.
const SMALL: [usize; LINES] = [347, 421, 503, 587, 661, 743, 829, 919];
const LARGE: [usize; LINES] = [1559, 1823, 2099, 2371, 2689, 2999, 3343, 3697];

/// All-passes that smear the input before the tanks, samples at 48 kHz.
const SMEAR: [usize; 4] = [113, 162, 241, 399];
const SMEAR_GAIN: f32 = 0.62;

/// The first walls heard from, as shares of `Space::reach`, with their level and side.
const EARLY: [(f32, f32, f32); 6] = [
    (0.31, 0.82, -0.6),
    (0.47, 0.71, 0.7),
    (0.62, 0.60, -0.3),
    (0.79, 0.49, 0.4),
    (0.93, 0.41, -0.8),
    (1.00, 0.36, 0.9),
];
const EARLY_LEVEL: f32 = 0.5;

/// Seconds, the longest first reflection: a hold 40 m long.
pub const REACH_MOST: f32 = 0.12;

/// Keeps the tanks' tails off denormals, far under hearing.
const FLOOR: f32 = 1e-18;
/// Under this the tail is over and the tanks rest.
const SILENT: f32 = 1e-6;
/// Seconds of silence before they rest: longer than the longest way through a tank.
const REST_AFTER: f32 = 0.5;

/// How a room answers; [`Space::OPEN`] answers nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// Linear, the answer's level against the sound's.
    pub level: f32,
    /// Seconds to fall by 60 dB.
    pub decay: f32,
    /// Hz from which the linings swallow the tail.
    pub damping_hz: f32,
    /// Seconds to the farthest wall and back, to [`REACH_MOST`].
    pub reach: f32,
    /// 0 a closet, 1 a hall.
    pub size: f32,
}

impl Space {
    pub const OPEN: Space = Space {
        level: 0.0,
        decay: 0.3,
        damping_hz: 6_000.0,
        reach: 0.02,
        size: 0.5,
    };

    fn toward(self, goal: Space, share: f32) -> Space {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Space {
            level: mix(self.level, goal.level),
            decay: mix(self.decay, goal.decay),
            damping_hz: mix(self.damping_hz, goal.damping_hz),
            reach: mix(self.reach, goal.reach),
            size: mix(self.size, goal.size),
        }
    }

    fn sane(self) -> Space {
        let held = |v: f32, low: f32, high: f32, or: f32| {
            if v.is_finite() {
                v.clamp(low, high)
            } else {
                or
            }
        };
        Space {
            level: held(self.level, 0.0, 2.0, 0.0),
            decay: held(self.decay, 0.05, 12.0, 0.3),
            damping_hz: held(self.damping_hz, 200.0, 20_000.0, 6_000.0),
            reach: held(self.reach, 0.0, REACH_MOST, 0.02),
            size: held(self.size, 0.0, 1.0, 0.5),
        }
    }
}

struct Line {
    ring: Box<[f32]>,
    at: usize,
}

impl Line {
    fn new(samples: usize) -> Line {
        Line {
            ring: vec![0.0; samples.max(1)].into_boxed_slice(),
            at: 0,
        }
    }

    fn oldest(&self) -> f32 {
        self.ring[self.at]
    }

    fn push(&mut self, value: f32) {
        self.ring[self.at] = value;
        self.at += 1;
        if self.at == self.ring.len() {
            self.at = 0;
        }
    }

    /// `back` whole samples ago, under the ring's length.
    fn back(&self, back: usize) -> f32 {
        let length = self.ring.len();
        self.ring[(self.at + length - 1 - back.min(length - 1)) % length]
    }

    fn clear(&mut self) {
        self.ring.fill(0.0);
    }
}

struct Tank {
    lines: [Line; LINES],
    damped: [f32; LINES],
    keep: [f32; LINES],
    damp: f32,
    /// Holds the tail's loudness the same however long it lasts.
    even: f32,
}

impl Tank {
    fn new(lengths: [usize; LINES], scale: f32) -> Tank {
        Tank {
            lines: lengths.map(|n| Line::new((n as f32 * scale) as usize)),
            damped: [0.0; LINES],
            keep: [0.0; LINES],
            damp: 1.0,
            even: 0.0,
        }
    }

    fn tune(&mut self, space: &Space, rate: u32) {
        let frames = space.decay * rate as f32;
        let mut lost = 0.0;
        for (keep, line) in self.keep.iter_mut().zip(&self.lines) {
            *keep = 10f32.powf(-3.0 * line.ring.len() as f32 / frames);
            lost += 1.0 - *keep * *keep;
        }
        self.even = (lost / LINES as f32).sqrt();
        self.damp = one_pole_coefficient(space.damping_hz, rate);
    }

    fn frame(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut v = [0.0f32; LINES];
        for (i, v) in v.iter_mut().enumerate() {
            self.damped[i] += self.damp * (self.lines[i].oldest() - self.damped[i]);
            *v = self.damped[i] * self.keep[i];
        }
        let left = v[0] - v[2] + v[4] - v[6];
        let right = v[1] - v[3] + v[5] - v[7];
        hadamard(&mut v);
        for (i, line) in self.lines.iter_mut().enumerate() {
            let into = if i % 2 == 0 { l } else { r };
            line.push(v[i] + into + FLOOR);
        }
        (left * self.even, right * self.even)
    }

    fn clear(&mut self) {
        self.lines.iter_mut().for_each(Line::clear);
        self.damped = [0.0; LINES];
    }
}

/// Orthonormal: what goes round loses only what `keep` takes.
fn hadamard(v: &mut [f32; LINES]) {
    let mut half = LINES / 2;
    while half > 0 {
        for start in (0..LINES).step_by(half * 2) {
            for i in start..start + half {
                let (a, b) = (v[i], v[i + half]);
                v[i] = a + b;
                v[i + half] = a - b;
            }
        }
        half /= 2;
    }
    let even = 1.0 / (LINES as f32).sqrt();
    v.iter_mut().for_each(|v| *v *= even);
}

pub(crate) struct Reverb {
    rate: u32,
    now: Space,
    goal: Space,
    /// Seconds left of the way to `goal`.
    left: f32,
    before: Line,
    early: [usize; EARLY.len()],
    smear: [[Line; SMEAR.len()]; 2],
    small: Tank,
    large: Tank,
    /// Seconds of silence in and out.
    quiet: f32,
    resting: bool,
}

impl Reverb {
    pub fn new(rate: u32) -> Reverb {
        let rate = rate.max(8_000);
        let scale = rate as f32 / 48_000.0;
        let smear = || SMEAR.map(|n| Line::new((n as f32 * scale) as usize));
        let mut made = Reverb {
            rate,
            now: Space::OPEN,
            goal: Space::OPEN,
            left: 0.0,
            before: Line::new((REACH_MOST * rate as f32) as usize + 2),
            early: [0; EARLY.len()],
            smear: [smear(), smear()],
            small: Tank::new(SMALL, scale),
            large: Tank::new(LARGE, scale),
            quiet: 0.0,
            resting: true,
        };
        made.tune();
        made
    }

    /// Over `ramp` seconds, so a doorway walked through is heard as one.
    pub fn set(&mut self, space: Space, ramp: f32) {
        self.goal = space.sane();
        self.left = ramp.max(0.0);
        if self.left == 0.0 {
            self.now = self.goal;
            self.tune();
        }
    }

    pub fn space(&self) -> Space {
        self.goal
    }

    fn tune(&mut self) {
        self.small.tune(&self.now, self.rate);
        self.large.tune(&self.now, self.rate);
        for (at, (share, _, _)) in self.early.iter_mut().zip(EARLY) {
            *at = (share * self.now.reach * self.rate as f32) as usize;
        }
    }

    /// Adds the room's answer to `sent` into `out`, both interleaved stereo.
    pub fn render(&mut self, sent: &[f32], out: &mut [f32]) {
        let seconds = (sent.len() / 2) as f32 / self.rate as f32;
        if self.left > 0.0 {
            self.now = self
                .now
                .toward(self.goal, (seconds / self.left).clamp(0.0, 1.0));
            self.left = (self.left - seconds).max(0.0);
            self.tune();
        }
        let quiet = sent.iter().all(|s| s.abs() < SILENT);
        if self.resting && quiet {
            return;
        }
        self.resting = false;
        let level = self.now.level;
        let (near, wide) = (
            (1.0 - self.now.size).max(0.0).sqrt(),
            self.now.size.max(0.0).sqrt(),
        );
        let mut loudest = 0.0f32;
        for (sent, out) in sent
            .as_chunks::<2>()
            .0
            .iter()
            .zip(out.as_chunks_mut::<2>().0)
        {
            self.before.push(0.5 * (sent[0] + sent[1]));
            let (mut l, mut r) = (0.0, 0.0);
            for (&back, (_, level, side)) in self.early.iter().zip(EARLY) {
                let s = self.before.back(back) * level;
                l += s * (1.0 - side.max(0.0));
                r += s * (1.0 + side.min(0.0));
            }
            let mut into = [0.6 * sent[0] + 0.3 * l, 0.6 * sent[1] + 0.3 * r];
            for (into, smear) in into.iter_mut().zip(&mut self.smear) {
                for line in smear {
                    let old = line.oldest();
                    let fresh = *into + SMEAR_GAIN * old;
                    *into = old - SMEAR_GAIN * fresh;
                    line.push(fresh + FLOOR);
                }
            }
            let (sl, sr) = self.small.frame(into[0], into[1]);
            let (ll, lr) = self.large.frame(into[0], into[1]);
            let wet = [
                EARLY_LEVEL * l + near * sl + wide * ll,
                EARLY_LEVEL * r + near * sr + wide * lr,
            ];
            loudest = loudest.max(wet[0].abs()).max(wet[1].abs());
            out[0] += wet[0] * level;
            out[1] += wet[1] * level;
        }
        self.quiet = if quiet && loudest < SILENT {
            self.quiet + seconds
        } else {
            0.0
        };
        if self.quiet > REST_AFTER || !loudest.is_finite() {
            self.clear();
        }
    }

    fn clear(&mut self) {
        self.before.clear();
        self.smear.iter_mut().flatten().for_each(Line::clear);
        self.small.clear();
        self.large.clear();
        self.quiet = 0.0;
        self.resting = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn room(decay: f32, damping_hz: f32, size: f32) -> Space {
        Space {
            level: 1.0,
            decay,
            damping_hz,
            reach: 0.03,
            size,
        }
    }

    /// The answer to a click, mono.
    fn answer(space: Space, seconds: f32) -> Vec<f32> {
        let mut reverb = Reverb::new(RATE);
        reverb.set(space, 0.0);
        let frames = (seconds * RATE as f32) as usize;
        let mut sent = vec![0.0; frames * 2];
        (sent[0], sent[1]) = (1.0, 1.0);
        let mut out = vec![0.0; frames * 2];
        for (sent, out) in sent.chunks(256).zip(out.chunks_mut(256)) {
            reverb.render(sent, out);
        }
        out.as_chunks::<2>()
            .0
            .iter()
            .map(|[l, r]| 0.5 * (l + r))
            .collect()
    }

    /// Schroeder's: the seconds between the energy left falling 5 and 35 dB, doubled to 60.
    fn fall(answer: &[f32]) -> f32 {
        let mut left: Vec<f32> = answer.iter().map(|s| s * s).collect();
        for i in (0..left.len() - 1).rev() {
            left[i] += left[i + 1];
        }
        let under = |db: f32| {
            let line = left[0] * 10f32.powf(db / 10.0);
            left.iter().position(|&e| e < line).unwrap() as f32 / RATE as f32
        };
        2.0 * (under(-35.0) - under(-5.0))
    }

    #[test]
    fn the_tail_lasts_as_long_as_the_room_says() {
        for (decay, size) in [(0.4, 0.0), (1.2, 0.5), (3.0, 1.0)] {
            let heard = fall(&answer(room(decay, 20_000.0, size), decay * 2.0));
            assert!(
                (heard / decay - 1.0).abs() < 0.15,
                "asked {decay} s at size {size}, heard {heard}"
            );
        }
    }

    #[test]
    fn linings_that_swallow_the_highs_dull_the_tail() {
        let rough = |damping: f32| {
            let tail = answer(room(1.0, damping, 0.5), 0.5);
            let late = &tail[RATE as usize / 5..];
            let steps: f32 = late.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
            steps / late.iter().map(|s| s * s).sum::<f32>()
        };
        assert!(rough(1_500.0) < 0.2 * rough(18_000.0));
    }

    #[test]
    fn the_tail_rings_on_no_one_note() {
        let tail = answer(room(1.5, 20_000.0, 0.5), 1.0);
        let late = &tail[RATE as usize / 10..RATE as usize / 2];
        let energy: f32 = late.iter().map(|s| s * s).sum();
        for lag in 40..4_000 {
            let alike: f32 = late.iter().zip(&late[lag..]).map(|(a, b)| a * b).sum();
            assert!(
                alike.abs() < 0.5 * energy,
                "repeats every {lag} samples: {}",
                alike / energy
            );
        }
    }

    #[test]
    fn the_open_air_answers_nothing_and_a_room_left_dies_away() {
        assert!(answer(Space::OPEN, 0.5).iter().all(|&s| s == 0.0));
        let mut reverb = Reverb::new(RATE);
        reverb.set(room(0.3, 8_000.0, 0.3), 0.0);
        let mut out = vec![0.0; 256];
        reverb.render(&[0.5; 256], &mut out);
        assert!(!reverb.resting);
        for _ in 0..2 * RATE / 128 {
            reverb.render(&[0.0; 256], &mut out);
        }
        assert!(reverb.resting, "the tanks rest once the tail is over");
    }

    #[test]
    fn a_held_sound_never_grows() {
        let mut reverb = Reverb::new(RATE);
        reverb.set(room(8.0, 20_000.0, 1.0), 0.0);
        let mut seed = 1u32;
        let mut loudest = 0.0f32;
        for _ in 0..(RATE * 10 / 128) {
            let sent: Vec<f32> = (0..256)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 16) as f32 / 32_768.0 - 1.0
                })
                .collect();
            let mut out = vec![0.0; 256];
            reverb.render(&sent, &mut out);
            loudest = out.iter().fold(loudest, |m, s| m.max(s.abs()));
        }
        assert!(loudest < 8.0, "{loudest}");
    }

    #[test]
    fn a_space_that_makes_no_sense_is_held_to_one_that_does() {
        let mut reverb = Reverb::new(RATE);
        let wild = Space {
            level: f32::NAN,
            decay: f32::INFINITY,
            damping_hz: -3.0,
            reach: 9.0,
            size: f32::NAN,
        };
        reverb.set(wild, 0.1);
        let mut out = vec![0.0; 9_600];
        reverb.render(&vec![0.3; 9_600], &mut out);
        assert!(out.iter().all(|s| s.is_finite()));
    }
}
