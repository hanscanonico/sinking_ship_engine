//! Arcs where her wires part and steel tears, and the sparks they throw (ADR 0369).

use super::rocket::Shines;
use super::spaces::{placed, turned, Hers, On};
use crate::glare::{glare, glow};
use drawing::maths::Draws;
use drawing::sprites::Sprite;
use glam::{Mat4, Vec3};
use serde::Deserialize;

/// Sparks an arc throws, and the seconds the longest of them glows.
const SPARKS: usize = 80;
const LASTS: f32 = 1.7;
/// Seconds an arc's flash dies away in, and those after which it strikes again.
const FLASH: f32 = 0.05;
const STRIKES: [(f32, f32); 3] = [(0.0, 1.0), (0.085, 0.65), (0.21, 0.4)];
/// How the air holds a spark back (a second), and what draws it down.
const DRAG: f32 = 1.1;
const GRAVITY: f32 = 9.81;
/// Seconds of its way a spark is drawn along.
const STREAK: f32 = 0.05;
/// The flash itself: metres across, and how bright.
const GLARE: (f32, f32) = (0.42, 30.0);
const ARC: Vec3 = Vec3::new(0.72, 0.86, 1.0);
const HOT: Vec3 = Vec3::new(1.0, 0.74, 0.40);
const COOL: Vec3 = Vec3::new(1.0, 0.30, 0.07);

/// Seconds are the shot's own, metres its space's.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sparks {
    pub from: f64,
    /// Over which its arcs strike.
    pub seconds: f64,
    pub arcs: usize,
    /// One end of what tears, and the other.
    pub at: [f32; 3],
    pub to: [f32; 3],
    #[serde(default)]
    pub piece: Option<usize>,
    /// The way most of them fly.
    pub toward: [f32; 3],
    /// m/s the fastest leaves at.
    pub speed: f32,
    /// Of a flash.
    pub candela: f32,
    /// Times a spark's own size, for one seen from far off.
    #[serde(default = "whole")]
    pub scale: f32,
}

fn whole() -> f32 {
    1.0
}

/// One arc: when it strikes, where along the tear, and how hard.
struct Arc {
    at: f64,
    along: f32,
    hard: f32,
}

impl Sparks {
    fn arc(&self, index: usize) -> Arc {
        let mut draws = Draws::new(0xA2C + index as u64 * 5381 + self.arcs as u64);
        // The first strikes as it begins to tear.
        let late = if index == 0 { 0.0 } else { draws.share() };
        Arc {
            at: self.from + self.seconds * f64::from(late),
            along: draws.share(),
            hard: 0.35 + 0.65 * draws.share(),
        }
    }

    fn start(&self, arc: &Arc, (on, her): (On, Mat4)) -> Vec3 {
        let at = Vec3::from(self.at).lerp(self.to.into(), arc.along);
        placed(on, at.to_array(), her)
    }

    /// How bright an arc burns so long after it struck, 1 at its strike.
    fn burns(gone: f32) -> f32 {
        let strikes = STRIKES.into_iter().filter(|(late, _)| gone >= *late);
        strikes
            .map(|(late, hard)| hard * (-(gone - late) / FLASH).exp())
            .sum()
    }

    /// All its arcs burning now as one light; none between them.
    pub fn shines(&self, hers: &Hers, on: On, seconds: f64) -> Option<Shines> {
        let space = hers.space(on, self.piece, None);
        let (mut middle, mut all) = (Vec3::ZERO, 0.0);
        for arc in (0..self.arcs).map(|index| self.arc(index)) {
            let gone = (seconds - arc.at) as f32;
            if (0.0..0.6).contains(&gone) {
                let burns = Self::burns(gone) * arc.hard;
                middle += self.start(&arc, space) * burns;
                all += burns;
            }
        }
        (all > 0.02).then(|| Shines {
            at: middle / all,
            candela: self.candela * all.min(1.6),
            colour: ARC,
        })
    }

    pub fn grains(&self, hers: &Hers, on: On, seconds: f64, out: &mut Vec<Sprite>) {
        let space = hers.space(on, self.piece, None);
        let toward = turned(space.0, self.toward, space.1);
        for index in 0..self.arcs {
            let arc = self.arc(index);
            let gone = (seconds - arc.at) as f32;
            if !(0.0..LASTS).contains(&gone) {
                continue;
            }
            let start = self.start(&arc, space);
            let burns = Self::burns(gone) * arc.hard;
            if burns > 0.03 {
                let (wide, bright) = GLARE;
                glare(start, wide * self.scale.sqrt(), ARC * (bright * burns), out);
            }
            let mut draws = Draws::new(index as u64 * 3079 + 11);
            for _ in 0..(SPARKS as f32 * arc.hard) as usize {
                let mut either = || draws.share() * 2.0 - 1.0;
                let aside = Vec3::new(either(), either(), either());
                let fast = self.speed * (0.2 + 0.8 * draws.share().powi(2)) * arc.hard.sqrt();
                let lasts = LASTS * (0.3 + 0.7 * draws.share());
                if gone >= lasts {
                    continue;
                }
                let way = (toward * 0.75 + aside).normalize_or(toward) * fast;
                let slows = (-DRAG * gone).exp();
                let at = start + way * ((1.0 - slows) / DRAG)
                    - Vec3::Y * (0.5 * GRAVITY * gone * gone * (1.0 - 0.25 * gone));
                let going = way * slows - Vec3::Y * (GRAVITY * gone);
                let left = 1.0 - gone / lasts;
                let colour = COOL.lerp(HOT, left) * (34.0 * left.powf(1.3));
                let wide = 0.085 * self.scale * (0.5 + 0.5 * left);
                out.push(glow(at, wide, colour, 0.9, Some(going * STREAK * 1.5)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arcs_strike_along_the_tear_and_their_sparks_fall_and_go_out() {
        let sparks: Sparks = serde_json::from_str(
            r#"{"from": 1, "seconds": 2, "arcs": 9, "at": [-7, 8, 14], "to": [-7, -6, 14],
                "piece": 2, "toward": [0, 0.4, 1], "speed": 12, "candela": 900}"#,
        )
        .expect("sparks");
        let moved = Mat4::from_translation(Vec3::new(0.0, 100.0, 0.0));
        let hers = Hers {
            her: Mat4::IDENTITY,
            pieces: [Mat4::IDENTITY, Mat4::IDENTITY, moved],
            boats: [Mat4::IDENTITY; _],
        };
        let seen = |seconds: f64| {
            let mut grains = Vec::new();
            sparks.grains(&hers, On::Sea, seconds, &mut grains);
            grains
        };
        assert!(seen(0.99).is_empty() && sparks.shines(&hers, On::Sea, 0.99).is_none());
        let first = sparks
            .shines(&hers, On::Sea, 1.0)
            .expect("its first strike");
        assert!((94.0..=108.0).contains(&first.at.y), "{first:?}");
        assert!(first.candela > 300.0);
        let young = seen(1.02);
        assert!(young.len() > SPARKS / 4);
        let lowest = |grains: &[Sprite]| grains.iter().fold(f32::MAX, |low, g| low.min(g.at.y));
        assert!(lowest(&seen(1.9)) < lowest(&young));
        assert!(seen(3.0 + f64::from(LASTS) + 0.01).is_empty());
    }
}
