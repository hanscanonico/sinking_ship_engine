//! A distress rocket (ADR 0369): it climbs on its tail, bursts, and its stars light all under them.

use super::motion::wander;
use crate::glare::{glare, glow};
use drawing::billows::BILLOWS;
use drawing::maths::Draws;
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Vec3, Vec4};
use serde::Deserialize;

/// Sparks of its tail and puffs of its smoke, and the seconds each lasts.
const SPARKS: usize = 260;
const SPARK: f64 = 0.7;
const PUFFS: usize = 48;
const PUFF: f64 = 7.0;
/// Pieces a star's tail is drawn out in along the way it came, and the seconds each goes back.
const TAILS: usize = 5;
const TAIL: f64 = 0.05;
/// Seconds between two embers a star sheds, and the longest one glows.
const SHEDS: f64 = 0.055;
const EMBER: f64 = 1.1;
/// Puffs its burst leaves hanging, and the seconds they last.
const CLOUDS: usize = 26;
const CLOUD: f64 = 6.5;
/// The night's own drift, m/s.
const DRIFTS: Vec3 = Vec3::new(-0.9, 0.1, 0.15);
/// m/s the slowest of its stars leaves at, and the fastest.
const LEAVES: [f32; 2] = [9.0, 62.0];
/// How the air holds a star back (a second), how fast it falls once held, and its shell went (m/s).
const DRAG: f32 = 1.9;
const SINKS: f32 = 6.5;
const CARRIES: f32 = 7.0;
/// Seconds its burst flashes, and times its stars' own light.
const FLASH: f32 = 0.13;
const FLASHES: f32 = 2.6;
/// Metres across the flash itself, and how bright.
const GLARE: (f32, f32) = (3.2, 16.0);
/// Metres across a star and how bright, then its tail and an ember of it.
const STAR: (f32, f32) = (0.40, 26.0);
const TRAIL: (f32, f32) = (0.13, 5.0);
const EMBERS: (f32, f32) = (0.22, 8.0);
/// The colour and the cover of a puff of its burst, and where they lie thickest.
const CLOUDED: Vec4 = Vec4::new(0.42, 0.42, 0.46, 0.022);
const LEANS: Vec3 = Vec3::new(0.35, 0.3, 0.0);
const GOLD: Vec3 = Vec3::new(1.0, 0.56, 0.2);
const WHITE: Vec3 = Vec3::new(1.0, 0.97, 0.9);

/// Seconds are the shot's own, metres its space's.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rocket {
    pub from: f64,
    #[serde(default = "climbs")]
    pub climbs: f64,
    pub at: [f32; 3],
    pub bursts: [f32; 3],
    #[serde(default = "stars")]
    pub stars: usize,
    /// Seconds they burn.
    #[serde(default = "lasts")]
    pub lasts: f64,
    /// Of all its stars together.
    pub candela: f32,
    /// Times a star's own size, for one seen from far off.
    #[serde(default = "whole")]
    pub scale: f32,
}

fn climbs() -> f64 {
    1.7
}

fn stars() -> usize {
    130
}

fn lasts() -> f64 {
    3.8
}

fn whole() -> f32 {
    1.0
}

/// What it lights by, at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shines {
    pub at: Vec3,
    pub candela: f32,
    pub colour: Vec3,
}

impl Rocket {
    /// On its way up, `gone` seconds after it left.
    fn climbed(&self, gone: f64) -> Vec3 {
        let share = (gone / self.climbs.max(1e-3)).clamp(0.0, 1.0) as f32;
        Vec3::from(self.at).lerp(Vec3::from(self.bursts), 1.0 - (1.0 - share).powf(1.7))
    }

    /// One of its stars `gone` seconds after the burst, and how bright: none once it is burnt out.
    fn star(&self, index: usize, gone: f64) -> Option<(Vec3, f32)> {
        let mut draws = Draws::new(0xF1A5 + index as u64 * 6151);
        let (turn, up, fast, long) = (draws.share(), draws.share(), draws.share(), draws.share());
        let burns = self.lasts * (0.4 + 0.6 * f64::from(long));
        if !(0.0..burns).contains(&gone) {
            return None;
        }
        let up = up * 2.0 - 1.0;
        let (around, level) = (
            turn * std::f32::consts::TAU,
            (1.0 - up * up).max(0.0).sqrt(),
        );
        let way = Vec3::new(around.cos() * level, up, around.sin() * level);
        let age = gone as f32;
        let held = (1.0 - (-DRAG * age).exp()) / DRAG;
        // More of them far out than near, but never a shell of them alone, nor a round one.
        let leaves = LEAVES[0] + (LEAVES[1] - LEAVES[0]) * fast.powf(0.45);
        let lumps = 1.0 + 0.24 * (way.x * 1.9 + way.y * 0.7).sin() * (way.z * 2.3 + 0.6).cos();
        let at = Vec3::from(self.bursts)
            + way * (leaves * lumps * held * self.scale.sqrt())
            + Vec3::Y * (CARRIES * held)
            - Vec3::Y * (SINKS * (age - held));
        let left = 1.0 - (gone / burns) as f32;
        // They gutter as they burn out.
        let gutters = 0.25 + 0.5 * (1.0 - left);
        let bright = (left / 0.4).min(1.0).powf(1.4)
            * (1.0 - gutters * (0.5 + 0.5 * wander(age * 11.0, index as f32)))
            * (0.3 + 1.5 * long * long * long);
        Some((at, bright))
    }

    /// What a star has shed on its way, each going out by itself as it sinks.
    fn embers(&self, index: usize, gone: f64, out: &mut Vec<(Vec3, f32, f32)>) {
        let latest = (gone / SHEDS) as i64;
        for slot in (latest - (EMBER / SHEDS) as i64).max(0)..=latest {
            let born = slot as f64 * SHEDS;
            let mut draws = Draws::new(index as u64 * 7349 + slot as u64 * 104_729 + 11);
            let lasts = EMBER as f32 * (0.2 + 0.8 * draws.share().powi(2));
            let age = (gone - born) as f32;
            if age >= lasts {
                continue;
            }
            let Some((at, bright)) = self.star(index, born) else {
                continue;
            };
            let aside = Vec3::new(draws.share(), draws.share(), draws.share()) - 0.5;
            let at = at + (aside * 3.0 + DRIFTS) * age - Vec3::Y * (0.7 * age + 1.1 * age * age);
            let twinkles =
                (0.5 + 1.1 * wander(age * 21.0, (index * 31) as f32 + slot as f32)).max(0.0);
            let share = age / lasts;
            out.push((
                at,
                bright.sqrt() * twinkles * (1.0 - share).powf(1.6),
                share,
            ));
        }
    }

    /// None before it leaves or once its stars are out.
    pub fn shines(&self, seconds: f64) -> Option<Shines> {
        let gone = seconds - self.from;
        if gone < 0.0 {
            return None;
        }
        if gone < self.climbs {
            return Some(Shines {
                at: self.climbed(gone),
                candela: self.candela * 0.05,
                colour: GOLD,
            });
        }
        let gone = gone - self.climbs;
        let burning = (0..self.stars).filter_map(|index| self.star(index, gone));
        let (middle, bright) = burning.fold((Vec3::ZERO, 0.0), |(middle, all), (at, bright)| {
            (middle + at * bright, all + bright)
        });
        if bright <= 0.0 {
            return None;
        }
        let flash = FLASHES * (-(gone as f32) / FLASH).exp();
        Some(Shines {
            at: middle / bright,
            candela: self.candela * (bright / self.stars as f32 + flash),
            colour: WHITE,
        })
    }

    /// The smoke its burst leaves, lit by its stars, `gone` seconds after it.
    fn cloud(&self, gone: f64, place: impl Fn(Vec3) -> Vec3, out: &mut Vec<Sprite>) {
        if !(0.0..CLOUD).contains(&gone) {
            return;
        }
        let (age, share) = (gone as f32, (gone / CLOUD) as f32);
        for index in 0..CLOUDS {
            let mut draws = Draws::new(index as u64 * 1301 + 71);
            let way = Vec3::new(draws.share(), draws.share(), draws.share()) * 2.0 - 1.0;
            // Round the middle and not in it, where the one lamp that lights it hangs.
            let far = 5.0 + 17.0 * draws.share();
            let out_to = (way.normalize_or(Vec3::Y) + LEANS) * (far * (1.0 - (-DRAG * age).exp()));
            let thick = (0.3 + 1.4 * draws.share()) * (age / 1.1).min(1.0) * (1.0 - share).powi(2);
            let mut puff = grain(
                place(Vec3::from(self.bursts) + (out_to + DRIFTS * age) * self.scale.sqrt()),
                (4.0 + 9.0 * draws.share() + 12.0 * share.sqrt()) * self.scale.sqrt(),
                CLOUDED,
                thick.min(1.0),
                SpriteLook::Smoke,
            );
            puff.rotation = way.x * 3.0 + way.y * 0.2 * age;
            puff.frame = Some(index as u32 % (BILLOWS * BILLOWS));
            out.push(puff);
        }
    }

    /// Its tail, its smoke, its flash and its stars.
    pub fn grains(&self, seconds: f64, place: impl Fn(Vec3) -> Vec3, out: &mut Vec<Sprite>) {
        let gone = seconds - self.from;
        if gone < 0.0 {
            return;
        }
        for index in 0..SPARKS {
            let left = self.climbs * (index as f64 / SPARKS as f64);
            let age = gone - left;
            if !(0.0..SPARK).contains(&age) {
                continue;
            }
            let mut draws = Draws::new(index as u64 * 911 + 5);
            let aside = Vec3::new(draws.share(), draws.share(), draws.share()) - 0.5;
            let share = (age / SPARK) as f32;
            let at = self.climbed(left) + aside * (5.0 * share) - Vec3::Y * (7.0 * share * share);
            let size = 0.36 * (1.0 - 0.5 * share) * self.scale;
            let falls = place(self.climbed(left + 0.02)) - place(self.climbed(left));
            let bright = 9.0 * (0.25 + 1.5 * draws.share().powi(2)) * (1.0 - share).powi(3);
            let colour = WHITE.lerp(GOLD, (share * 2.6).min(1.0)) * bright;
            out.push(glow(place(at), size, colour, 0.7, Some(falls)));
        }
        if gone < self.climbs {
            let at = place(self.climbed(gone));
            glare(at, 0.8 * self.scale, WHITE.lerp(GOLD, 0.25) * 9.0, out);
        } else {
            let gone = gone - self.climbs;
            let flash = (-(gone as f32) / FLASH).exp();
            if flash > 0.01 {
                let (wide, bright) = GLARE;
                let at = place(self.bursts.into());
                glare(at, wide * self.scale, WHITE * (bright * flash), out);
            }
            let burnt = (gone / self.lasts) as f32;
            let hot = WHITE.lerp(GOLD, 0.75 * burnt * burnt);
            let mut shed = Vec::new();
            for index in 0..self.stars {
                self.embers(index, gone, &mut shed);
                let Some((mut at, bright)) = self.star(index, gone) else {
                    continue;
                };
                let (wide, shines) = STAR;
                let star = hot * (shines * bright);
                out.push(glow(place(at), wide * self.scale, star, 0.9, None));
                let halo = wide * self.scale * 7.0;
                out.push(glow(place(at), halo, star * 0.0008, 0.02, None));
                let (wide, shines) = TRAIL;
                for tail in 1..=TAILS {
                    let Some((before, _)) = self.star(index, gone - tail as f64 * TAIL) else {
                        break;
                    };
                    let left = 1.0 - (tail - 1) as f32 / TAILS as f32;
                    let colour = hot.lerp(GOLD, 1.0 - left) * (shines * bright * left.powi(2));
                    // Past its ends, or a tail in pieces is a string of beads.
                    let (from, to) = (place(before), place(at));
                    let along = Some((to - from) * 1.9);
                    out.push(glow(
                        from.lerp(to, 0.5),
                        wide * self.scale,
                        colour,
                        0.6,
                        along,
                    ));
                    at = before;
                }
            }
            let (wide, shines) = EMBERS;
            out.extend(shed.into_iter().map(|(at, bright, share)| {
                let colour = hot.lerp(GOLD, 0.3 + 0.7 * share) * (shines * bright);
                glow(place(at), wide * self.scale, colour, 0.5, None)
            }));
        }
        self.cloud(gone - self.climbs, &place, out);
        for index in 0..PUFFS {
            let left = self.climbs * ((index as f64 + 0.5) / PUFFS as f64);
            let age = gone - left;
            if !(0.0..PUFF).contains(&age) {
                continue;
            }
            let mut draws = Draws::new(index as u64 * 577 + 29);
            let aside = Vec3::new(draws.share(), 0.0, draws.share()) - Vec3::new(0.5, 0.0, 0.5);
            let share = (age / PUFF) as f32;
            let blown = (Vec3::new(-2.2, 0.5, 0.3) + aside * 1.6) * (share * PUFF as f32 * 0.4);
            let size = (0.8 + 5.0 * share.sqrt()) * self.scale.sqrt();
            // Its head is so near what lights it that it would be a white worm.
            let head = ((1.0 - (left / self.climbs) as f32) / 0.35).min(1.0);
            let fade = (age as f32 / 0.15).min(1.0) * (1.0 - share).powi(2) * head;
            let colour = Vec4::new(0.6, 0.6, 0.62, 0.085);
            // Drawn out along its way past the next ones, so the trail is one line of smoke.
            let next = self.climbed(left + self.climbs / PUFFS as f64);
            let (from, to) = (self.climbed(left), next);
            let mut puff = grain(
                place(from.lerp(to, 0.5) + blown),
                size,
                colour,
                fade,
                SpriteLook::Dust,
            );
            puff.stretch = Some(place(to) - place(from)).map(|way| way * 3.2 + way * share * 2.0);
            out.push(puff);
        }
    }
}

fn grain(at: Vec3, size: f32, colour: Vec4, fade: f32, look: SpriteLook) -> Sprite {
    Sprite {
        at,
        size,
        rotation: 0.0,
        colour,
        fade,
        look,
        stretch: None,
        lying: None,
        frame: None,
        inside: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rocket() -> Rocket {
        let text = r#"{"from": 1, "at": [0, 10, 0], "bursts": [4, 110, 0], "candela": 5000}"#;
        serde_json::from_str(text).expect("a rocket")
    }

    #[test]
    fn a_rocket_climbs_bursts_and_burns_out() {
        let rocket = rocket();
        assert_eq!(rocket.shines(0.9), None);
        let climbing = rocket.shines(2.0).expect("on its way");
        assert!((40.0..110.0).contains(&climbing.at.y), "{climbing:?}");
        let burst = rocket.shines(2.72).expect("bursting");
        let later = rocket.shines(4.0).expect("burning");
        assert!(burst.candela > later.candela * 2.0 && later.candela > climbing.candela);
        assert!(later.at.y < burst.at.y, "its stars fall");
        assert_eq!(rocket.shines(1.0 + 1.7 + 3.9), None);
    }

    #[test]
    fn its_stars_spread_and_none_is_drawn_before_it_leaves() {
        let rocket = rocket();
        let drawn = |seconds| {
            let mut grains = Vec::new();
            rocket.grains(seconds, |at| at, &mut grains);
            grains.retain(|grain: &Sprite| grain.look == SpriteLook::Glow);
            grains
        };
        assert!(drawn(0.5).is_empty());
        let stars = drawn(3.6);
        let far = stars.iter().map(|star| star.at.x.abs()).fold(0.0, f32::max);
        assert!(stars.len() >= rocket.stars && far > 8.0, "{far}");
        assert!(drawn(8.0).is_empty());
    }
}
