//! A furnace seen through its open mouth (ADR 0422): tongues of flame over its coals.

use super::glare::glow;
use drawing::maths::Draws;
use drawing::sprites::Sprite;
use glam::Vec3;
use serde::Deserialize;

const TONGUES: usize = 70;
/// Seconds one is seen, the shortest and the longest.
const LASTS: [f32; 2] = [0.22, 0.5];
/// Of its height, how wide a tongue is at its foot and at its tip.
const WIDE: [f32; 2] = [0.34, 0.10];
/// How far it wanders aside as it climbs, of its height.
const WANDERS: f32 = 0.22;
const COVERS: f32 = 0.28;
const WHITE: Vec3 = Vec3::new(1.0, 0.62, 0.22);
const RED: Vec3 = Vec3::new(1.0, 0.16, 0.025);

/// Metres are its shot's space's, seconds the shot's own.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blaze {
    /// The middle of its bed, and metres to each side of that.
    pub at: [f32; 3],
    pub reach: [f32; 3],
    /// Metres its tongues climb.
    pub high: f32,
    pub bright: f32,
}

impl Blaze {
    /// `fires`, 0 to 1: how much of it the water has left.
    pub fn grains(
        &self,
        (seconds, fires): (f64, f32),
        place: impl Fn(Vec3) -> Vec3,
        out: &mut Vec<Sprite>,
    ) {
        if fires <= 0.01 {
            return;
        }
        for index in 0..TONGUES {
            let mut own = Draws::new(index as u64 * 7331 + 5);
            let lasts = LASTS[0] + (LASTS[1] - LASTS[0]) * own.share();
            let turns = seconds as f32 / lasts + own.share();
            let (life, share) = (turns.floor(), turns.fract());
            let mut draws = Draws::new(index as u64 * 7331 + life as u64 * 104_729);
            let mut either = || draws.share() * 2.0 - 1.0;
            let off = Vec3::new(either(), either(), either());
            let (tall, sways) = (0.35 + 0.65 * either().abs(), either());
            let foot = Vec3::from(self.at) + off * Vec3::from(self.reach);
            let climbs = self.high * tall * fires;
            let aside = Vec3::new(0.0, 0.0, sways * WANDERS * climbs * share);
            let long = climbs * (0.9 - 0.5 * share);
            let size = long * (WIDE[0] + (WIDE[1] - WIDE[0]) * share);
            let at = foot + aside + Vec3::Y * (climbs * share + long * 0.5);
            let colour = WHITE.lerp(RED, (share * 1.3).min(1.0));
            let full = (6.0 * share).min(1.0) * (1.0 - share).powf(0.8);
            let up = place(at + Vec3::Y * long) - place(at);
            let light = colour * (self.bright * full * fires * COVERS);
            out.push(glow(place(at), size, light, COVERS * full, Some(up)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_tongues_stand_over_its_bed_and_go_out_with_the_fire() {
        let blaze: Blaze = serde_json::from_str(
            r#"{"at": [5, 1, 2], "reach": [0.1, 0.02, 0.3], "high": 0.4, "bright": 9}"#,
        )
        .expect("a blaze");
        let seen = |fires: f32| {
            let mut out = Vec::new();
            blaze.grains((3.3, fires), |at| at, &mut out);
            out
        };
        assert!(seen(0.0).is_empty());
        let whole = seen(1.0);
        assert_eq!(whole.len(), TONGUES);
        for tongue in &whole {
            assert!((1.0..1.9).contains(&tongue.at.y), "{:?}", tongue.at);
            assert!((tongue.at.z - 2.0).abs() < 0.45, "{:?}", tongue.at);
        }
        let light = |grains: &[Sprite]| -> f32 { grains.iter().map(|g| g.colour.x * g.size).sum() };
        assert!(light(&seen(0.3)) < 0.5 * light(&whole));
    }
}
