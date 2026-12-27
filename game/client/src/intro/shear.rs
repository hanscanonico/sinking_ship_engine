//! What is torn off along a line (ADR 0369): powder that hangs and is blown away, chips that fall.

use drawing::billows::BILLOWS;
use drawing::maths::Draws;
use drawing::splash_picture::FRAMES;
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Vec3, Vec4};
use serde::Deserialize;

const GRAVITY: f32 = 9.81;
/// Seconds every other puff of ice is seen torn into sheets of grains, too.
const TORN: f32 = 0.5;
/// Seconds a puff is seen, and a chip.
const HANGS: f32 = 1.5;
const FALLS: f32 = 1.6;
/// Of its own speed over the air's, the share the air takes from a puff in a second.
const SLOWED: f32 = 3.2;
/// m/s it settles at.
const SETTLES: f32 = 0.7;
/// Metres across as it leaves the ice, as a share of its whole width.
const SMALL: f32 = 0.16;
/// Seconds of its flight a chip is drawn along.
const DRAWN: f32 = 0.012;

/// What the line runs through.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Stuff {
    #[default]
    Ice,
    /// A deck of hers: pale splinters, and the dust of all that was over and under it.
    Deck,
}

impl Stuff {
    /// Of its powder and of its chips.
    fn colours(self) -> [Vec4; 2] {
        match self {
            Stuff::Ice => [
                Vec4::new(0.84, 0.92, 1.0, 0.38),
                Vec4::new(0.86, 0.94, 1.0, 0.95),
            ],
            Stuff::Deck => [
                Vec4::new(0.46, 0.40, 0.34, 0.13),
                Vec4::new(0.66, 0.53, 0.38, 0.95),
            ],
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shear {
    #[serde(default)]
    pub of: Stuff,
    pub from: f64,
    pub seconds: f64,
    /// The line it comes off, end to end, and how that line moves (m/s).
    pub at: [f32; 3],
    pub to: [f32; 3],
    #[serde(default)]
    pub goes: [f32; 3],
    /// It lies along her starboard side, its z the metres off it.
    #[serde(default)]
    pub hugs: bool,
    /// m/s it is flung at, and the most aside of that.
    pub flung: [f32; 3],
    #[serde(default = "aside")]
    pub aside: f32,
    /// m/s of the air it is flung into.
    #[serde(default)]
    pub air: [f32; 3],
    /// Of each, a second.
    #[serde(default)]
    pub puffs: f32,
    #[serde(default)]
    pub chips: f32,
    /// Metres across a puff comes to be, and the largest chip.
    #[serde(default = "wide")]
    pub wide: f32,
    #[serde(default = "chip")]
    pub chip: f32,
    /// Times its own colour: by her warm lamps alone, ice ground to powder is sand.
    #[serde(default = "plain")]
    pub lit: [f32; 3],
}

fn plain() -> [f32; 3] {
    [1.0; 3]
}

fn aside() -> f32 {
    2.0
}

fn wide() -> f32 {
    2.2
}

fn chip() -> f32 {
    0.09
}

/// One of either, as it left the ice.
struct Loose {
    age: f32,
    at: Vec3,
    going: Vec3,
    draws: Draws,
}

impl Shear {
    /// Those of a kind that left so lately that they may be seen, `a_second` of them.
    fn loose(
        &self,
        (a_second, lasts, kind): (f32, f32, u64),
        seconds: f64,
        side: &mut impl FnMut(f32, f32) -> f32,
    ) -> Vec<(u64, Loose)> {
        if a_second <= 0.0 {
            return Vec::new();
        }
        let rate = f64::from(a_second);
        let gone = seconds - self.from;
        let first = ((gone - f64::from(lasts)) * rate).floor().max(0.0) as u64;
        let last = (gone.min(self.seconds) * rate).floor().max(-1.0) as i64;
        let made = (first as i64..=last).filter_map(|index| {
            let mut draws = Draws::new(index as u64 * 7919 + kind * 104_729 + 0x1912);
            let born = (index as f64 + f64::from(draws.share())) / rate;
            let age = (gone - born) as f32;
            if !(0.0..lasts).contains(&age) {
                return None;
            }
            let along = Vec3::from(self.at).lerp(Vec3::from(self.to), draws.share());
            let mut at = along + Vec3::from(self.goes) * born as f32;
            if self.hugs {
                at.z += side(at.x, at.y);
            }
            let mut either = || draws.share() * 2.0 - 1.0;
            let thrown = Vec3::new(either(), either(), either()) * self.aside;
            let hard = 0.35 + 0.85 * draws.share();
            let loose = Loose {
                age,
                at,
                going: Vec3::from(self.goes) + Vec3::from(self.flung) * hard + thrown,
                draws,
            };
            Some((index as u64, loose))
        });
        made.collect()
    }

    /// `side` is how far out her starboard side is, along her and up: asked the same all its life.
    pub fn draw(
        &self,
        seconds: f64,
        out: &mut Vec<Sprite>,
        place: impl Fn(Vec3) -> Vec3,
        mut side: impl FnMut(f32, f32) -> f32,
    ) {
        let air = Vec3::from(self.air);
        let lit = Vec3::from(self.lit).extend(1.0);
        let [powder, chipped] = self.of.colours().map(|colour| colour * lit);
        for (index, mut puff) in self.loose((self.puffs, HANGS, 1), seconds, &mut side) {
            let share = puff.age / HANGS;
            let slowed = (1.0 - (-SLOWED * puff.age).exp()) / SLOWED;
            let at = puff.at + air * puff.age + (puff.going - air) * slowed;
            let turn = puff.draws.share();
            let wide = self.wide * (0.5 + 0.8 * puff.draws.share());
            let billow = Sprite {
                at: place(at - Vec3::Y * (SETTLES * puff.age)),
                size: wide * (SMALL + (1.0 - SMALL) * share.sqrt()),
                rotation: turn * 6.0 + (turn - 0.5) * 1.4 * puff.age,
                colour: powder,
                // It thins as it spreads, and is not there at once as it leaves the ice.
                fade: (1.0 - share).powf(1.6) * (puff.age / 0.05).min(1.0),
                look: SpriteLook::Smoke,
                stretch: None,
                lying: None,
                frame: Some(index as u32 % (BILLOWS * BILLOWS)),
                inside: false,
            };
            out.push(billow);
            let torn = puff.age / TORN;
            if self.of == Stuff::Ice && index % 2 == 0 && torn < 1.0 {
                let frames = FRAMES * FRAMES;
                out.push(Sprite {
                    size: billow.size * 1.25,
                    colour: chipped,
                    fade: 1.0 - torn * torn,
                    look: SpriteLook::Splash,
                    frame: Some(((torn * frames as f32) as u32).min(frames - 1)),
                    ..billow
                });
            }
        }
        for (_, mut chip) in self.loose((self.chips, FALLS, 2), seconds, &mut side) {
            let slowed = (1.0 - (-0.35 * chip.age).exp()) / 0.35;
            let fell = 0.5 * GRAVITY * chip.age * chip.age;
            let at = chip.at + chip.going * slowed - Vec3::Y * fell;
            let goes = chip.going - Vec3::Y * (GRAVITY * chip.age);
            let size = self.chip * (0.15 + 0.85 * chip.draws.share().powi(3));
            let turn = chip.draws.share() * 6.0 + chip.age * 9.0;
            let along = (goes * DRAWN).clamp_length_min(size);
            out.push(Sprite {
                at: place(at),
                size,
                rotation: turn,
                colour: chipped,
                // Its faces catch the light as it turns.
                fade: (0.35 + 0.65 * (turn * 2.3).sin().abs()) * (1.0 - chip.age / FALLS).sqrt(),
                look: SpriteLook::Splinter,
                stretch: Some(place(at + along) - place(at)),
                lying: None,
                frame: None,
                inside: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shear() -> Shear {
        let text = r#"{"from": 1, "seconds": 2, "at": [80, 0, 14], "to": [100, -6, 13],
            "goes": [-11, 0, 0], "flung": [0, 3, 5], "air": [-11, 0, 0], "puffs": 40,
            "chips": 100}"#;
        serde_json::from_str(text).expect("a shear")
    }

    fn drawn(seconds: f64) -> Vec<Sprite> {
        let mut out = Vec::new();
        shear().draw(seconds, &mut out, |at| at, |_, _| 0.0);
        out
    }

    #[test]
    fn what_it_is_lit_by_is_over_its_colour_and_leaves_it_as_thick() {
        let lit = Shear {
            lit: [0.5, 1.0, 2.0],
            ..shear()
        };
        let mut out = Vec::new();
        lit.draw(1.6, &mut out, |at| at, |_, _| 0.0);
        for (one, plain) in out.iter().zip(drawn(1.6)) {
            assert_eq!(one.colour, plain.colour * Vec4::new(0.5, 1.0, 2.0, 1.0));
        }
        assert!(!out.is_empty());
    }

    #[test]
    fn a_line_that_hugs_her_lies_off_her_side_wherever_that_is() {
        let hugs = Shear {
            hugs: true,
            at: [80.0, 0.0, 0.2],
            to: [100.0, 0.0, 0.2],
            flung: [0.0; 3],
            aside: 0.0,
            ..shear()
        };
        let mut out = Vec::new();
        hugs.draw(1.6, &mut out, |at| at, |x, _| 20.0 - 0.1 * x);
        let puffs = out.iter().filter(|one| one.look == SpriteLook::Smoke);
        let off = puffs.map(|puff| puff.at.z - (20.0 - 0.1 * puff.at.x));
        // Drawn as it goes aft with the ice, each keeps the place across her it was torn off at.
        let off: Vec<f32> = off.collect();
        assert!(off.len() > 10 && off.iter().all(|off| (-1.0..=0.3).contains(off)));
    }

    #[test]
    fn it_comes_off_its_line_while_it_grinds_and_is_gone_soon_after() {
        assert!(drawn(0.99).is_empty());
        let count = |of: &[Sprite], look| of.iter().filter(|one| one.look == look).count();
        let mid = drawn(2.6);
        assert!((50..=62).contains(&count(&mid, SpriteLook::Smoke)));
        assert!((8..=12).contains(&count(&mid, SpriteLook::Splash)));
        assert!((140..=162).contains(&count(&mid, SpriteLook::Splinter)));
        assert!(drawn(3.0 + f64::from(FALLS) + 0.05).is_empty());
        // Its line has gone aft with the ice, and nothing of it is ahead of that.
        assert!(mid.iter().all(|one| one.at.x < 100.0 && one.at.is_finite()));
    }

    #[test]
    fn a_puff_goes_on_its_way_from_frame_to_frame() {
        let (one, next) = (drawn(2.0), drawn(2.0 + 1.0 / 60.0));
        let near = |sprite: &Sprite| {
            let gaps = next.iter().map(|other| other.at.distance(sprite.at));
            gaps.fold(f32::MAX, f32::min)
        };
        let young = one.iter().filter(|one| one.look == SpriteLook::Smoke);
        assert!(young
            .filter(|puff| puff.fade > 0.1)
            .all(|puff| near(puff) < 0.5));
    }
}
