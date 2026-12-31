//! The eye in water, and the water left on it once it is out (ADR 0161).

use glam::{Vec2, Vec3};
use shoal_render::{Immersion, Water, CLEAR_OF_FACE};

/// Seconds the lens takes to clear once out of the water, the sheet off it first.
const CLEARS: f32 = 6.0;
const SHEET_RUNS: f32 = 0.45;
/// How wet the lens is left by the sheet of water gone.
const BEADED: f32 = 0.82;
/// The murk as the eye is in it, of the body of water's as looked into from over it.
const THICK: f32 = 1.35;
/// Fouled water's: thinner than it looks from over it, or a brawler under it sees nobody near.
const FOUL_ABSORB: Vec3 = Vec3::new(0.64, 0.76, 1.04);
const FOUL_SCATTER: Vec3 = Vec3::new(0.025, 0.022, 0.014);

/// Metres the eye's waterline laps over her water as meshed: short of it, the dry room shows.
const LAPS_OVER: f32 = 0.01;

/// Metres her wash may heap the open sea over its waves: past it the face drawn is not asked for.
const SEA_SLACK: f32 = 1.2;

/// Metres of water over the eye, below 0 over its face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Over {
    /// Hers, in a room, and how its face leans along the world's x and z.
    Room(f32, Vec2),
    /// The open sea's, and its mean level.
    Sea(f32, f32),
    None,
}

impl Over {
    pub fn metres(self) -> f32 {
        match self {
            Over::Room(over, _) | Over::Sea(over, _) => over,
            Over::None => f32::NEG_INFINITY,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WetEye {
    lens: f32,
    under: bool,
}

impl WetEye {
    /// `over`: metres of water over the eye, below 0 over its face; a cut leaves it dry.
    pub fn step(&mut self, over: f32, seconds: f32, cut: bool) {
        if cut {
            *self = WetEye::default();
        }
        self.under = over > 0.0;
        if self.under {
            self.lens = 1.0;
        } else if self.lens > BEADED {
            self.lens -= seconds * (1.0 - BEADED) / SHEET_RUNS;
        } else {
            self.lens = (self.lens - seconds * BEADED / CLEARS).max(0.0);
        }
    }

    /// Splashed, by how much 0 to 1: a pour over it, a wave.
    pub fn splash(&mut self, wet: f32) {
        if !self.under {
            self.lens = self.lens.max(wet.clamp(0.0, 1.0));
        }
    }

    /// None while it is under: it looks through no drops.
    pub fn lens(&self) -> f32 {
        if self.under {
            0.0
        } else {
            self.lens
        }
    }
}

/// `height` the eye's over the world's level; `foul` where her bilges' oil and rust are in it.
pub fn immersion(over: Over, height: f32, foul: bool) -> Option<Immersion> {
    let (near, face, lean) = match over {
        Over::Room(over, lean) => {
            let over = over + LAPS_OVER;
            (over > -CLEAR_OF_FACE, height + over, Some(lean))
        }
        Over::Sea(over, level) => (over > -CLEAR_OF_FACE - SEA_SLACK, level, None),
        Over::None => return None,
    };
    let (absorb, scatter) = if foul {
        (FOUL_ABSORB, FOUL_SCATTER)
    } else {
        (Water::MURKY.absorb * THICK, Water::MURKY.scatter)
    };
    (near && face.is_finite()).then_some(Immersion {
        face,
        lean,
        absorb,
        scatter,
        silt: 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lens_is_wet_once_out_and_clears() {
        let mut eye = WetEye::default();
        eye.step(-1.0, 0.1, false);
        assert_eq!(eye.lens(), 0.0);
        eye.step(0.3, 0.1, false);
        assert_eq!(eye.lens(), 0.0, "under water it sees no drops");
        eye.step(-0.1, 0.0, false);
        assert_eq!(eye.lens(), 1.0);
        let mut last = 1.0;
        for _ in 0..70 {
            eye.step(-0.1, 0.1, false);
            assert!(eye.lens() <= last);
            last = eye.lens();
        }
        assert_eq!(last, 0.0);
        eye.step(0.3, 0.1, false);
        eye.step(-0.1, 0.1, true);
        assert_eq!(
            eye.lens(),
            0.0,
            "another eye is not wet by this one's water"
        );
    }

    #[test]
    fn the_water_is_drawn_from_just_over_its_face() {
        assert!(immersion(Over::Room(0.5, Vec2::ZERO), 3.0, false)
            .is_some_and(|water| water.face == 3.5 + LAPS_OVER));
        assert!(immersion(Over::Room(-0.1, Vec2::ZERO), 3.0, false).is_some());
        assert!(immersion(Over::Room(-0.5, Vec2::ZERO), 3.0, false).is_none());
        assert!(immersion(Over::Room(f32::NEG_INFINITY, Vec2::ZERO), 3.0, false).is_none());
        assert!(immersion(Over::None, 3.0, false).is_none());
    }

    #[test]
    fn the_seas_own_waves_are_asked_for_near_it() {
        let water = immersion(Over::Sea(-0.4, 1.0), 2.0, false).expect("a wave may reach it");
        assert!(water.lean.is_none() && water.face == 1.0);
        assert!(immersion(Over::Sea(-2.0, 1.0), 4.0, false).is_none());
    }
}
