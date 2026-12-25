//! Something great strikes the sea (ADR 0369): its walls of water, their mist and its foam.

use drawing::maths::Draws;
use drawing::sprites::{clot_frame, Sprite, SpriteLook};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use shoal_render::FoamPatch;

const GRAVITY: f32 = 9.81;
/// Seconds its foam comes up in, and lies till it is gone.
const FOAMS: f32 = 0.7;
const LIES: f32 = 14.0;
/// Of what strikes, how far past its ends water is thrown too, lower and lower.
const PAST: f32 = 0.3;
/// Times its size a clot is drawn: its picture does not fill its card.
const CLOT_DRAWN: f32 = 1.5;
/// Of how high it leaps, how far about one point its water leaves the sea: all at it, it is a post.
const ABOUT: f32 = 0.55;
/// Of its size, how much longer a fine drop is for each metre a second it flies at.
const STREAKS: f32 = 0.16;

/// What it throws, sizes and heights in shares of how high it `leaps`.
struct Kind {
    seed: u64,
    /// For each metre it strikes along, and at least.
    each: f32,
    least: f32,
    size: [f32; 2],
    high: [f32; 2],
    /// Times its rise that it goes aside, and along.
    aside: [f32; 2],
    along: f32,
    thick: f32,
    /// None is thrown and falls back; else a cloud, the seconds it hangs.
    hangs: Option<f32>,
}

const KINDS: [Kind; 5] = [
    // The walls.
    Kind {
        seed: 3,
        each: 9.0,
        least: 90.0,
        size: [0.14, 0.30],
        high: [0.25, 1.0],
        aside: [0.10, 0.42],
        along: 0.12,
        thick: 0.62,
        hangs: None,
    },
    // Their feet, thrown low and wide.
    Kind {
        seed: 7,
        each: 4.0,
        least: 50.0,
        size: [0.12, 0.26],
        high: [0.05, 0.28],
        aside: [0.5, 1.6],
        along: 0.3,
        thick: 0.6,
        hangs: None,
    },
    // Drops over their heads.
    Kind {
        seed: 13,
        each: 5.0,
        least: 60.0,
        size: [0.03, 0.09],
        high: [0.5, 1.35],
        aside: [0.05, 0.6],
        along: 0.25,
        thick: 0.7,
        hangs: None,
    },
    Kind {
        seed: 19,
        each: 2.4,
        least: 30.0,
        size: [0.30, 0.62],
        high: [0.05, 0.75],
        aside: [0.05, 0.5],
        along: 0.2,
        thick: 0.07,
        hangs: Some(4.2),
    },
    Kind {
        seed: 29,
        each: 2.4,
        least: 30.0,
        size: [0.22, 0.45],
        high: [0.0, 0.10],
        aside: [0.3, 1.1],
        along: 0.3,
        thick: 0.14,
        hangs: Some(3.0),
    },
];

/// Seconds are the shot's own, metres the world's.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plunge {
    pub from: f64,
    /// World x and z of one end of what strikes, and of the other.
    pub at: [f32; 2],
    #[serde(default)]
    pub to: Option<[f32; 2]>,
    /// Seconds the other end strikes after.
    #[serde(default)]
    pub runs: f32,
    /// Metres its water leaps.
    pub leaps: f32,
    /// Times its own white: light from behind it does not come through a sprite.
    #[serde(default = "one")]
    pub bright: f32,
    /// Of its clouds, the share that hangs: what one body throws up is water, and no mist.
    #[serde(default = "one")]
    pub mist: f32,
    /// Times their size its clots and drops are.
    #[serde(default = "one")]
    pub grains: f32,
}

fn one() -> f32 {
    1.0
}

impl Plunge {
    fn line(&self) -> (Vec2, Vec2) {
        let at = Vec2::from(self.at);
        (at, self.to.map_or(at, Vec2::from))
    }

    /// How high its water goes a share of the way along, of `leaps`: a wall alike all along is a box.
    fn crest(&self, share: f32) -> f32 {
        if self.to.is_none() {
            return 1.0;
        }
        let along = (share + PAST) / (1.0 + 2.0 * PAST);
        let ends = (4.0 * along * (1.0 - along)).max(0.0);
        let jets = 0.5 + 0.5 * (share * 13.0 + 1.1).sin() * (share * 7.3 + 0.5).cos();
        ends * (0.5 + 0.5 * jets) * (1.15 - 0.35 * share)
    }

    pub fn spray(&self, seconds: f64, out: &mut Vec<Sprite>) {
        let gone = (seconds - self.from) as f32;
        if gone < 0.0 {
            return;
        }
        let (from, to) = self.line();
        let way = (to - from).normalize_or(Vec2::X);
        let point = self.to.is_none();
        for kind in &KINDS {
            let count = (kind.each * from.distance(to)).max(kind.least) as u64;
            for index in 0..count {
                let mut draws = Draws::new(index * 6151 + kind.seed);
                let mut between = |[least, most]: [f32; 2]| least + (most - least) * draws.share();
                let (share, late, side) = (
                    between([-PAST, 1.0 + PAST]),
                    between([0.0, 0.22]),
                    between([-1.0, 1.0]).signum(),
                );
                let since = gone - self.runs * share.max(0.0) - late;
                let high = between([0.0, 1.0]);
                let high = if point { high * high } else { high };
                let [least, most] = kind.high;
                let crest = self.crest(share);
                let leaps = self.leaps * (least + (most - least) * high) * crest;
                let rises = (2.0 * GRAVITY * leaps).sqrt();
                let lasts = kind.hangs.map_or(2.0 * rises / GRAVITY, |hangs| {
                    hangs * between([0.6, 1.0]) * (self.leaps / 14.0).sqrt()
                });
                // What goes highest goes straightest.
                let aside = side * between(kind.aside) * (1.0 - 0.6 * high);
                let along = between([-1.0, 1.0]) * kind.along;
                let (big, turn) = (between(kind.size), between([-1.0, 1.0]));
                let round = Vec2::from_angle(between([0.0, std::f32::consts::TAU]));
                let about = if point {
                    round * (ABOUT * self.leaps * (1.0 - high) * between([0.0, 1.0]).sqrt())
                } else {
                    Vec2::ZERO
                };
                if !(0.0..lasts).contains(&since) {
                    continue;
                }
                let share_gone = since / lasts;
                let (up, blown) = match kind.hangs {
                    None => (rises * since - 0.5 * GRAVITY * since * since, since),
                    // It is flung up with the rest, then stays about where it was flung.
                    Some(_) => {
                        let eased = 1.0 - (1.0 - share_gone).powi(4);
                        (leaps * eased, 0.55 * eased * (leaps / GRAVITY).sqrt())
                    }
                };
                let pace = if kind.hangs.is_some() {
                    self.leaps
                } else {
                    rises
                };
                let off = way.perp() * (aside * pace * blown) + way * (along * pace * blown);
                let at = from.lerp(to, share) + about + off;
                let thrown = kind.hangs.is_none();
                let (drawn, thick) = if thrown {
                    (CLOT_DRAWN * self.grains, kind.thick)
                } else {
                    (1.0, kind.thick * crest * self.mist)
                };
                if thick <= 0.0 {
                    continue;
                }
                let size = self.leaps * big * (0.45 + 0.75 * share_gone.sqrt()) * drawn;
                let flies = (way.perp() * aside + way * along) * pace;
                let flies = Vec3::new(flies.x, rises - GRAVITY * since, flies.y);
                let streaks = 1.0 + STREAKS * flies.length();
                out.push(Sprite {
                    at: Vec3::new(at.x, up + size * 0.22, at.y),
                    size,
                    rotation: if thrown { turn * 0.5 } else { turn * 3.1 },
                    colour: (Vec3::new(0.88, 0.94, 1.0) * self.bright).extend(thick),
                    fade: (since / 0.08).min(1.0) * (1.0 - share_gone).powf(0.9),
                    look: if thrown {
                        SpriteLook::Clot
                    } else {
                        SpriteLook::Dust
                    },
                    stretch: (thrown && self.grains < 1.0)
                        .then(|| flies.normalize_or(Vec3::Y) * (size * streaks)),
                    lying: None,
                    frame: thrown.then(|| clot_frame(index as usize, share_gone)),
                    inside: false,
                });
            }
        }
    }

    /// The white it leaves on the sea, spreading.
    pub fn foam(&self, seconds: f64) -> Option<FoamPatch> {
        let gone = (seconds - self.from) as f32;
        if !(0.0..LIES).contains(&gone) {
            return None;
        }
        let (from, to) = self.line();
        let spreads = self.leaps * (0.35 + 0.9 * (1.0 - (-gone / 1.8).exp()));
        let full = (gone / FOAMS).min(1.0) * (1.0 - gone / LIES);
        Some(FoamPatch {
            middle: from.lerp(to, 0.5),
            along: (to - from).normalize_or(Vec2::X),
            size: Vec2::new(spreads * 2.0, from.distance(to) + spreads * 2.0),
            surface: full,
            deep: full,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_water_goes_up_along_what_struck_and_comes_down_again() {
        let plunge: Plunge = serde_json::from_str(
            r#"{"from": 2, "at": [60, 0], "to": [80, 0], "runs": 0.4, "leaps": 14}"#,
        )
        .expect("a plunge");
        let seen = |seconds: f64| {
            let mut grains = Vec::new();
            plunge.spray(seconds, &mut grains);
            grains
        };
        assert!(seen(1.99).is_empty() && plunge.foam(1.99).is_none());
        let high = |grains: &[Sprite]| grains.iter().fold(0.0, |most: f32, g| most.max(g.at.y));
        let (rising, whole) = (seen(2.3), seen(3.4));
        assert!(
            high(&rising) < high(&whole),
            "{} {}",
            high(&rising),
            high(&whole)
        );
        assert!((9.0..24.0).contains(&high(&whole)), "{}", high(&whole));
        assert!(whole.iter().all(|g| (30.0..110.0).contains(&g.at.x)));
        assert!(whole.iter().any(|g| g.at.z > 4.0) && whole.iter().any(|g| g.at.z < -4.0));
        assert!(seen(9.0).is_empty());
        let foam = plunge.foam(4.0).expect("foam");
        assert!(foam.surface > 0.7 && foam.middle == Vec2::new(70.0, 0.0));
        assert!(plunge.foam(2.0 + f64::from(LIES)).is_none());
    }

    #[test]
    fn one_body_throws_up_drops_and_no_cloud() {
        let of = |told: &str| {
            let plunge: Plunge = serde_json::from_str(told).expect("a plunge");
            let mut grains = Vec::new();
            plunge.spray(0.4, &mut grains);
            grains
        };
        let whole = of(r#"{"from": 0, "at": [0, 0], "leaps": 3}"#);
        let body = of(r#"{"from": 0, "at": [0, 0], "leaps": 3, "mist": 0, "grains": 0.5}"#);
        let clots = |grains: &[Sprite]| -> Vec<f32> {
            let thrown = grains.iter().filter(|g| g.look == SpriteLook::Clot);
            thrown.map(|g| g.size).collect()
        };
        assert!(whole.len() > body.len());
        assert_eq!(clots(&body).len(), body.len());
        let halved: Vec<f32> = clots(&whole).iter().map(|size| size * 0.5).collect();
        for (is, told) in clots(&body).iter().zip(&halved) {
            assert!((is - told).abs() < 1e-5);
        }
    }
}
