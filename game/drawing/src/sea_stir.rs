//! What moves in the sea's face near the eye, which the drawn sea answers (ADR 0167).

use glam::Vec3;

/// Seconds a blow is felt over: some steps of the sea's, at any frame rate.
pub const BLOW: f32 = 0.16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stir {
    pub at: Vec3,
    /// Metres.
    pub radius: f32,
    /// m/s; only its way over the sea is felt.
    pub going: Vec3,
    /// m/s it drives the face down; under 0, up.
    pub plunge: f32,
    /// Foam a second, 1 white at once.
    pub foam: f32,
}

/// Blows struck, each felt for `BLOW` seconds.
#[derive(Clone, Debug, Default)]
pub struct Blows(Vec<(Stir, f32)>);

impl Blows {
    /// Past this many the oldest goes.
    const MOST: usize = 16;

    pub fn strike(&mut self, stir: Stir) {
        if self.0.len() == Self::MOST {
            self.0.remove(0);
        }
        self.0.push((stir, BLOW));
    }

    pub fn advance(&mut self, seconds: f32) {
        self.0.retain_mut(|(_, left)| {
            *left -= seconds;
            *left > 0.0
        });
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn stirs(&self) -> impl Iterator<Item = Stir> + '_ {
        self.0.iter().map(|(stir, _)| *stir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STIR: Stir = Stir {
        at: Vec3::ZERO,
        radius: 0.5,
        going: Vec3::ZERO,
        plunge: 1.0,
        foam: 1.0,
    };

    #[test]
    fn a_blow_is_felt_for_its_while_and_the_oldest_gives_way() {
        let mut blows = Blows::default();
        blows.strike(STIR);
        blows.advance(BLOW * 0.5);
        assert_eq!(blows.stirs().count(), 1);
        blows.advance(BLOW * 0.6);
        assert_eq!(blows.stirs().count(), 0);

        for k in 0..20 {
            let at = Vec3::X * k as f32;
            blows.strike(Stir { at, ..STIR });
        }
        assert_eq!(blows.stirs().count(), Blows::MOST);
        assert_eq!(blows.stirs().next().map(|s| s.at.x), Some(4.0));
    }
}
