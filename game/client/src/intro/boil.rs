//! The sea broken white round her as she goes under, and closing over her (ADR 0369).

use drawing::maths::Draws;
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use shoal_render::FoamPatch;
use std::f32::consts::TAU;

/// Seconds it takes to come up, and to lie down again.
const RISES: f64 = 1.2;
const LIES_DOWN: f64 = 3.0;
/// Patches of foam lying round its middle.
const ROUND: usize = 9;

/// What it throws up: `count` at once, each `lasts` s; `size` is of its reach, `high` of its leaps.
struct Kind {
    seed: u64,
    count: usize,
    lasts: f32,
    size: [f32; 2],
    high: f32,
    thick: f32,
    /// Water flung up and falling back; else a cloud that drifts.
    leaps: bool,
}

/// Of a clot's frames, the share it goes through: torn quite apart, far off it is a written sign.
const TEARS: f32 = 0.45;

const KINDS: [Kind; 4] = [
    Kind {
        seed: 11,
        count: 520,
        lasts: 1.2,
        size: [0.018, 0.055],
        high: 1.0,
        thick: 0.62,
        leaps: true,
    },
    Kind {
        seed: 23,
        count: 150,
        lasts: 2.2,
        size: [0.08, 0.18],
        high: 0.12,
        thick: 0.42,
        leaps: false,
    },
    Kind {
        seed: 37,
        count: 60,
        lasts: 3.0,
        size: [0.16, 0.30],
        high: 0.35,
        thick: 0.22,
        leaps: false,
    },
    Kind {
        seed: 53,
        count: 30,
        lasts: 4.5,
        size: [0.35, 0.70],
        high: 0.85,
        thick: 0.13,
        leaps: false,
    },
];

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boil {
    pub from: f64,
    pub seconds: f64,
    /// Its middle, world x and z, and metres to each side of it.
    pub at: [f32; 2],
    pub reach: [f32; 2],
    /// Metres its water leaps.
    pub leaps: f32,
    /// Times its own white: light from behind it does not come through a sprite.
    #[serde(default = "one")]
    pub bright: f32,
}

fn one() -> f32 {
    1.0
}

impl Boil {
    /// 0 to 1.
    fn full(&self, seconds: f64) -> f32 {
        let (gone, left) = (seconds - self.from, self.from + self.seconds - seconds);
        (gone / RISES).min(left / LIES_DOWN).clamp(0.0, 1.0) as f32
    }

    fn within(&self, turn: f32, out: f32) -> Vec2 {
        Vec2::from(self.at) + Vec2::from_angle(turn * TAU) * Vec2::from(self.reach) * out
    }
}

pub fn foam(boils: &[Boil], seconds: f64) -> Vec<FoamPatch> {
    let mut out = Vec::new();
    for boil in boils {
        let full = boil.full(seconds);
        if full <= 0.0 {
            continue;
        }
        let [along, across] = boil.reach;
        let size = along.max(across);
        let patch = |middle: Vec2, along: Vec2, size: Vec2, share: f32| FoamPatch {
            middle,
            along,
            size,
            surface: full * share,
            deep: full * share,
        };
        let whole = Vec2::new(across, along) * 1.5;
        out.push(patch(boil.at.into(), Vec2::X, whole, 1.0));
        for index in 0..ROUND {
            let turn = index as f32 / ROUND as f32 + seconds as f32 * 0.012;
            let along = Vec2::from_angle(turn * TAU).perp();
            // Its streamers, each its own length: a ring of them alike is a ruled one.
            let long = 0.7 + 0.5 * ((index * 5) % ROUND) as f32 / ROUND as f32;
            let lies = Vec2::new(size * 0.42, size * long);
            out.push(patch(boil.within(turn, 0.95), along, lies, 0.75));
        }
    }
    out
}

pub fn spray(boils: &[Boil], seconds: f64, out: &mut Vec<Sprite>) {
    for boil in boils {
        let full = boil.full(seconds);
        if full <= 0.0 {
            continue;
        }
        let reach = Vec2::from(boil.reach).max_element();
        for (index, kind) in KINDS
            .iter()
            .flat_map(|kind| (0..kind.count).map(move |i| (i, kind)))
        {
            let turns = seconds as f32 / kind.lasts + index as f32 * 0.618_034;
            let (life, share) = (turns.floor(), turns.fract());
            let mut draws = Draws::new(index as u64 * 6271 + life as u64 * 92_821 + kind.seed);
            let (turn, off, high) = (draws.share(), draws.share(), draws.share());
            let big = draws.share();
            let at = boil.within(turn, 0.45 + 0.6 * off.sqrt());
            // Few leap far: most of it seethes.
            let climbs = if kind.leaps {
                high.powi(3) * 4.0 * share * (1.0 - share)
            } else {
                0.1 + share * high
            };
            let spreads = if kind.leaps { 0.02 } else { 0.08 };
            let size =
                reach * (kind.size[0] + (kind.size[1] - kind.size[0]) * big + spreads * share);
            let frames = drawing::splash_picture::FRAMES * drawing::splash_picture::FRAMES;
            let shade = Vec3::new(0.88, 0.94, 1.0) * boil.bright;
            // A jet, the taller the higher it goes, leaning out from where she was.
            let leans = (at - Vec2::from(boil.at)).normalize_or_zero() * (0.15 + 0.5 * off);
            let jet = Vec3::new(leans.x, 1.0, leans.y) * (size * (1.3 + 1.6 * high));
            out.push(Sprite {
                at: Vec3::new(at.x, size * 0.2 + boil.leaps * kind.high * climbs, at.y),
                size,
                rotation: turn * TAU,
                colour: shade.extend(kind.thick),
                fade: (share / 0.15).min(1.0) * (1.0 - share).powf(1.2) * full,
                look: if kind.leaps {
                    SpriteLook::Splash
                } else {
                    SpriteLook::Dust
                },
                stretch: kind.leaps.then_some(jet),
                lying: None,
                frame: (kind.leaps).then_some((share * TEARS * frames as f32) as u32),
                inside: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_boils_where_she_goes_under_and_lies_down_after() {
        let boil: Boil = serde_json::from_str(
            r#"{"from": 2, "seconds": 10, "at": [-60, 5], "reach": [12, 18], "leaps": 6}"#,
        )
        .expect("a boil");
        let seen = |seconds: f64| {
            let mut grains = Vec::new();
            spray(&[boil], seconds, &mut grains);
            (foam(&[boil], seconds), grains)
        };
        for still in [1.9, 12.1] {
            assert!(seen(still).0.is_empty() && seen(still).1.is_empty());
        }
        let (foam, grains) = seen(6.0);
        assert!(foam.len() <= shoal_render::MAX_FOAM_PATCHES);
        assert!(foam.iter().all(|patch| patch.surface > 0.7));
        for grain in &grains {
            let off = (Vec2::new(grain.at.x, grain.at.z) - Vec2::new(-60.0, 5.0)).abs();
            assert!(off.x <= 13.0 && off.y <= 19.0, "{:?}", grain.at);
            assert!((0.0..9.0).contains(&grain.at.y), "{:?}", grain.at);
        }
        let faint = seen(11.7).0[0].surface;
        assert!(faint > 0.0 && faint < 0.2, "{faint}");
    }
}
