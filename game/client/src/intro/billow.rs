//! Soot, steam and coal dust rolling out of a wound of hers (ADR 0449), told by the shot's second.

use drawing::billows::BILLOWS;
use drawing::maths::Draws;
use drawing::sprites::{Sprite, SpriteLook};
use glam::{Mat4, Vec3, Vec4};
use serde::Deserialize;

/// Of its speed, the share the air takes from it a second.
const SLOWS: f32 = 1.9;
/// Seconds till it has the lift of the air it is in, and in which it comes to be seen.
const LIFTS_IN: f32 = 0.6;
const SEEN_IN: f32 = 0.10;
/// Seconds in which it is out of the light of where it came from.
const DARKENS: f32 = 1.1;
/// How far aside of its way it may go, of its own speed.
const STRAYS: f32 = 0.34;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Of {
    /// Seen only before a light or the sky.
    Soot,
    Steam,
    Dust,
}

impl Of {
    fn colour(self) -> Vec4 {
        match self {
            Of::Soot => Vec4::new(0.020, 0.018, 0.017, 0.66),
            Of::Steam => Vec4::new(0.80, 0.86, 0.90, 0.36),
            Of::Dust => Vec4::new(0.15, 0.135, 0.12, 0.40),
        }
    }
}

/// Seconds are the shot's, metres its space's.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Billow {
    pub of: Of,
    pub from: f64,
    /// It pours out so long, hardest at first.
    pub seconds: f64,
    /// One end of the wound, and the other.
    pub at: [f32; 3],
    #[serde(default)]
    pub to: Option<[f32; 3]>,
    /// m/s it is blown out at.
    pub blows: [f32; 3],
    /// m/s it goes up at by its own heat.
    #[serde(default)]
    pub rises: f32,
    /// How wide a puff is as it comes, and as the last of it goes.
    pub wide: [f32; 2],
    /// Puffs a second, and the seconds each is seen.
    pub puffs: f32,
    pub lasts: f32,
    /// Times as thick as such smoke is.
    #[serde(default = "whole")]
    pub thick: f32,
    /// Times its own colour as it leaves the wound: what the lamps still lit in there make of it.
    #[serde(default = "unlit")]
    pub lit: [f32; 3],
    #[serde(default)]
    pub piece: Option<usize>,
    #[serde(default)]
    pub inside: bool,
}

fn whole() -> f32 {
    1.0
}

fn unlit() -> [f32; 3] {
    [1.0; 3]
}

impl Billow {
    /// `space` is the one it is told in; `air` how the world's air goes, m/s.
    pub fn draw(&self, seconds: f64, space: Mat4, air: Vec3, out: &mut Vec<Sprite>) {
        let gone = (seconds - self.from) as f32;
        let (pours, rate) = (self.seconds as f32, self.puffs.max(0.1));
        if gone < 0.0 || gone > pours + self.lasts {
            return;
        }
        let blows = Vec3::from(self.blows);
        let first = ((gone - self.lasts) * rate).floor().max(0.0) as u64;
        let last = (gone.min(pours) * rate).ceil() as u64;
        for index in first..last {
            let mut draws = Draws::new(index * 6263 + 0x1912);
            let born = (index as f32 + draws.share()) / rate;
            let age = gone - born;
            if born > pours || !(0.0..self.lasts).contains(&age) {
                continue;
            }
            let spent = 0.55 * born / pours.max(0.01);
            let [least, most] = self.wide;
            let ends = Vec3::from(self.to.unwrap_or(self.at));
            let from = Vec3::from(self.at).lerp(ends, draws.share());
            let hard = (0.45 + 0.85 * draws.share()) * (1.0 - spent);
            let mut either = || draws.share() * 2.0 - 1.0;
            let strays = Vec3::new(either(), either(), either()) * (STRAYS * blows.length());
            let (turn, spins) = (either(), either());
            let carried = (1.0 - (-SLOWS * age).exp()) / SLOWS;
            let lofted = age - LIFTS_IN * (1.0 - (-age / LIFTS_IN).exp());
            let share = age / self.lasts;
            let wound = space.transform_point3(from);
            let blown = space.transform_vector3(blows * hard + strays);
            let thins = (1.0 - share).powf(1.5) * (age / SEEN_IN).min(1.0);
            let colour = self.of.colour();
            let lit = Vec3::ONE.lerp(Vec3::from(self.lit), (-age / DARKENS).exp());
            out.push(Sprite {
                at: wound + blown * carried + (Vec3::Y * self.rises + air) * lofted,
                size: least + (most - least) * share.sqrt(),
                rotation: turn * std::f32::consts::PI + spins * 0.7 * age,
                colour: (colour.truncate() * lit).extend(colour.w * self.thick),
                fade: thins * (1.0 - spent),
                look: SpriteLook::Smoke,
                stretch: None,
                lying: None,
                frame: Some(index as u32 % (BILLOWS * BILLOWS)),
                inside: self.inside,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_pours_out_of_its_wound_goes_up_and_is_gone() {
        let billow: Billow = serde_json::from_str(
            r#"{"of": "steam", "from": 2, "seconds": 1, "at": [0, 5, 0], "to": [4, 5, 0],
                "blows": [0, 0, -6], "rises": 2, "wide": [1, 6], "puffs": 40, "lasts": 3}"#,
        )
        .expect("a billow");
        let seen = |seconds: f64| {
            let mut puffs = Vec::new();
            billow.draw(seconds, Mat4::IDENTITY, Vec3::ZERO, &mut puffs);
            puffs
        };
        assert!(seen(1.99).is_empty() && seen(6.1).is_empty());
        let (young, old) = (seen(2.5), seen(4.5));
        assert!((15..=21).contains(&young.len()) && old.len() == 40);
        let middle =
            |puffs: &[Sprite]| puffs.iter().map(|puff| puff.at).sum::<Vec3>() / puffs.len() as f32;
        let (was, is) = (middle(&young), middle(&old));
        assert!(is.y > was.y + 1.5 && is.z < was.z - 0.5, "{was} {is}");
        let widest = |puffs: &[Sprite]| puffs.iter().fold(0.0f32, |most, puff| most.max(puff.size));
        assert!(widest(&old) > 2.0 * widest(&young).min(2.4));
        let covers = |puffs: &[Sprite]| puffs.iter().map(|p| p.fade).sum::<f32>() / 40.0;
        assert!(covers(&seen(5.5)) < 0.3 * covers(&seen(3.1)));
    }
}
