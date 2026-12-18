//! A night's listening: the mix held down above `over_db` (under full scale), and all of it lifted.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Squeeze {
    pub over_db: f32,
    pub ratio: f32,
    pub lift_db: f32,
}

/// dB round `over_db` in which the ratio comes in.
const KNEE: f32 = 10.0;
/// Seconds its reading of the level takes to rise to a louder mix, and to fall to a quieter one.
const ATTACK: f32 = 0.008;
const RELEASE: f32 = 0.35;
/// Seconds it takes to come in or go, so a setting changed does not jump.
const TURNED_IN: f32 = 0.4;
/// Linear: under it the mix is silence, lifted no further.
const FLOOR: f32 = 1e-5;

impl Squeeze {
    /// 40 dB of a match come out in 20: the sea still heard, a funnel's fall not waking the house.
    pub const NIGHT: Squeeze = Squeeze {
        over_db: -30.0,
        ratio: 3.0,
        lift_db: 12.0,
    };

    /// dB it adds to a mix at `db`.
    pub fn gain_db(&self, db: f32) -> f32 {
        let over = db - self.over_db;
        let held = if over <= -KNEE / 2.0 {
            0.0
        } else if over >= KNEE / 2.0 {
            over
        } else {
            (over + KNEE / 2.0).powi(2) / (2.0 * KNEE)
        };
        self.lift_db - held * (1.0 - 1.0 / self.ratio.max(1.0))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Squeezer {
    wanted: bool,
    /// The last asked for, kept while it goes.
    shape: Squeeze,
    /// 0 out, 1 in.
    share: f32,
    /// The louder side's level, linear, as it is read.
    level: f32,
    rate: f32,
}

impl Squeezer {
    pub fn new(sample_rate: u32) -> Squeezer {
        Squeezer {
            wanted: false,
            shape: Squeeze::NIGHT,
            share: 0.0,
            level: 0.0,
            rate: sample_rate.max(1) as f32,
        }
    }

    pub fn set(&mut self, squeeze: Option<Squeeze>) {
        self.wanted = squeeze.is_some();
        if let Some(squeeze) = squeeze {
            self.shape = squeeze;
        }
    }

    pub fn asked(&self) -> Option<Squeeze> {
        self.wanted.then_some(self.shape)
    }

    /// Interleaved stereo, both sides by the same gain; out and gone, the block is left as it is.
    pub fn render(&mut self, block: &mut [f32]) {
        if !self.wanted && self.share == 0.0 {
            self.level = 0.0;
            return;
        }
        let step = 1.0 / (TURNED_IN * self.rate);
        let rise = 1.0 - (-1.0 / (ATTACK * self.rate)).exp();
        let fall = 1.0 - (-1.0 / (RELEASE * self.rate)).exp();
        for frame in block.as_chunks_mut::<2>().0 {
            self.share = if self.wanted {
                (self.share + step).min(1.0)
            } else {
                (self.share - step).max(0.0)
            };
            let peak = frame[0].abs().max(frame[1].abs());
            let pace = if peak > self.level { rise } else { fall };
            self.level += (peak - self.level) * pace;
            let db = 20.0 * self.level.max(FLOOR).log10();
            let gain = 10f32.powf(self.share * self.shape.gain_db(db) / 20.0);
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn tone(level: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .flat_map(|i| {
                let s = level * (i as f32 * 0.05).sin();
                [s, s]
            })
            .collect()
    }

    fn peak(block: &[f32]) -> f32 {
        block.iter().fold(0.0, |most, s| most.max(s.abs()))
    }

    fn db(level: f32) -> f32 {
        20.0 * level.log10()
    }

    /// The peak of the last half second of two of a tone at `level`, squeezed for the night.
    fn settled(level: f32) -> f32 {
        let mut squeezer = Squeezer::new(RATE);
        squeezer.set(Some(Squeeze::NIGHT));
        let mut block = tone(level, 2.0);
        squeezer.render(&mut block);
        peak(&block[block.len() * 3 / 4..])
    }

    #[test]
    fn the_quiet_comes_up_and_the_loud_is_held() {
        let quiet = db(settled(0.01)) - db(0.01);
        assert!(
            (quiet - 12.0).abs() < 0.2,
            "a quiet mix lifted whole: {quiet}"
        );
        let loud = db(settled(1.0));
        assert!(
            (-9.0..-7.0).contains(&loud),
            "full scale held near -8 dB: {loud}"
        );
        let between = db(settled(1.0)) - db(settled(0.01));
        assert!(
            (between - 20.0).abs() < 1.0,
            "40 dB come out in 20: {between}"
        );
    }

    #[test]
    fn never_asked_for_it_leaves_the_mix_bit_for_bit() {
        let mut squeezer = Squeezer::new(RATE);
        let mut block = tone(0.7, 0.1);
        let before = block.clone();
        squeezer.render(&mut block);
        assert_eq!(block, before);
    }

    #[test]
    fn it_comes_in_and_goes_without_a_jump() {
        let mut squeezer = Squeezer::new(RATE);
        let mut block = tone(0.01, 1.0);
        let before = block.clone();
        squeezer.set(Some(Squeeze::NIGHT));
        squeezer.render(&mut block);
        let gain = |at: usize| block[at] / before[at];
        let first = (0..64).find(|i| before[*i].abs() > 1e-4).unwrap();
        assert!((gain(first) - 1.0).abs() < 0.01, "{}", gain(first));
        squeezer.set(None);
        let mut going = tone(0.01, 1.0);
        squeezer.render(&mut going);
        let mut gone = tone(0.01, 0.1);
        let same = gone.clone();
        squeezer.render(&mut gone);
        assert_eq!(gone, same, "gone, the mix as it is");
    }
}
