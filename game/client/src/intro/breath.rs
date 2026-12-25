//! Breath in the cold, close to: wisps by the shot's clock, torn aft while she steams (ADR 0369).

use super::reel::Shot;
use crate::extras::Grip;
use drawing::maths::Draws;
use drawing::plumes::BILLOWS;
use drawing::sprites::{spread, Sprite, SpriteLook};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Seconds from one calm breath to the next, and how many of them it goes out.
const EVERY: f64 = 3.4;
const OUT: f64 = 1.15;
/// Wisps let go in a second.
const WISPS: f64 = 84.0;
/// Seconds one is seen: hanging in still air, and torn apart in the wind she makes at sea.
const HANGS: f32 = 1.7;
const TORN: f32 = 0.62;
/// m/s at which it lasts no longer than `TORN`.
const TEARS: f32 = 2.4;
/// m/s it leaves the mouth at, calm and as a word is shouted.
const CALM: f32 = 1.15;
const SHOUTED: f32 = 2.1;
/// Of its own speed, the share the air takes from it in a second: stopped sooner, it is a ball.
const SLOWED: f32 = 2.8;
/// Of the wind her way makes, what is felt in the lee of what they stand behind.
const LEE: f32 = 0.21;
/// Radians that wind is off her bow: a breath goes by a face, not back over it.
const OFF_HER_BOW: f32 = 0.7;
/// Of the wind's strength, how far it veers and falls off: a breath leaves in curls, not in a band.
const VEERS: f32 = 0.55;
/// Seconds of its flight a wisp is drawn out along by the wind.
const DRAWN_OUT: f32 = 0.035;
/// Seconds from the lips to where it shows.
const SHOWS: f32 = 0.09;
/// m/s it climbs.
const CLIMBS: f32 = 0.09;
/// Metres across as it is let go, and spent: in still air, and in the wind.
const SMALL: f32 = 0.035;
const WIDE: f32 = 0.30;
const WISPY: f32 = 0.17;
const THICK: f32 = 0.105;
/// Metres past which nobody's is seen.
const SEEN: f32 = 16.0;

/// Where one had its mouth, and which way it breathed.
#[derive(Clone, Copy, Debug)]
struct Mouth {
    seconds: f64,
    at: Vec3,
    ahead: Vec3,
}

/// The mouths of a shot's extras since it opened: a wisp hangs where it was let go.
#[derive(Default)]
pub struct Breaths {
    mouths: Vec<Vec<Mouth>>,
}

impl Breaths {
    pub fn mark(&mut self, seconds: f64, grips: &[Grip]) {
        self.mouths.resize_with(grips.len(), Vec::new);
        for (kept, grip) in self.mouths.iter_mut().zip(grips) {
            if kept.last().is_some_and(|last| last.seconds > seconds) {
                kept.clear();
            }
            kept.push(Mouth {
                seconds,
                at: grip.mouth,
                ahead: grip.breathes,
            });
        }
    }

    /// `makes`: her way through the sea, m/s in the world.
    pub fn draw(
        &self,
        shot: &Shot,
        (eye, makes): (Vec3, Vec3),
        seconds: f64,
        out: &mut Vec<Sprite>,
    ) {
        let wind = Quat::from_rotation_y(-OFF_HER_BOW) * -makes * LEE;
        let torn = (wind.length() / TEARS).min(1.0);
        let lasts = HANGS + (TORN - HANGS) * torn;
        for (index, (extra, kept)) in shot.extras.iter().zip(&self.mouths).enumerate() {
            let thick = extra
                .breath
                .unwrap_or(if extra.inside == Some(true) { 0.0 } else { 1.0 });
            let near = kept.last().is_some_and(|last| last.at.distance(eye) < SEEN);
            if thick <= 0.0 || !near {
                continue;
            }
            for (blown, [from, to]) in blows(&extra.blows, index, seconds).enumerate() {
                let shouted = !extra.blows.is_empty();
                let wisps = ((to - from) * WISPS).ceil() as u64;
                for wisp in 0..wisps {
                    let share = wisp as f32 / wisps as f32;
                    let born = from + (to - from) * f64::from(share);
                    let age = (seconds - born) as f32;
                    if !(0.0..lasts).contains(&age) {
                        continue;
                    }
                    let from = mouth_at(kept, born);
                    let gust = |stream: f32| gust(born as f32, index as f32 * 3.0 + stream);
                    let veered = Quat::from_rotation_y(VEERS * gust(0.0)) * wind;
                    let wind = veered * (1.0 + 0.5 * VEERS * gust(1.0))
                        + Vec3::Y * (0.4 * VEERS * gust(2.0) * wind.length());
                    let told = Told {
                        seed: wisp + 1009 * blown as u64 + 100_003 * (index as u64 + 1),
                        speed: if shouted { SHOUTED } else { CALM },
                        // It swells and dies away, in heads that come one after another.
                        thick: thick
                            * THICK
                            * (0.35 + 0.65 * (share * PI).sin())
                            * (0.6 + 0.6 * torn * gust(3.0)).max(0.1),
                        lasts,
                        wide: WIDE + (WISPY - WIDE) * torn,
                    };
                    out.push(told.wisp(from, wind, age));
                }
            }
        }
    }
}

/// The breaths out that may still hang: those told, or its own calm ones.
fn blows(told: &[[f64; 2]], index: usize, seconds: f64) -> impl Iterator<Item = [f64; 2]> + '_ {
    let own = (index as f64 * 0.618_034 + 0.35).fract();
    let last = (seconds / EVERY - own).floor();
    let calm = [last - 1.0, last]
        .into_iter()
        .filter(|_| told.is_empty())
        .map(move |at| {
            let from = (at + own) * EVERY;
            [from, from + OUT]
        });
    told.iter().copied().chain(calm)
}

fn mouth_at(kept: &[Mouth], seconds: f64) -> Mouth {
    let after = kept.partition_point(|mouth| mouth.seconds <= seconds);
    let (Some(before), next) = (kept.get(after.saturating_sub(1)), kept.get(after)) else {
        return Mouth {
            seconds,
            at: Vec3::ZERO,
            ahead: Vec3::X,
        };
    };
    let next = next.unwrap_or(before);
    let apart = next.seconds - before.seconds;
    let share = if apart > 0.0 {
        ((seconds - before.seconds) / apart).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    Mouth {
        seconds,
        at: before.at.lerp(next.at, share),
        ahead: before.ahead.lerp(next.ahead, share),
    }
}

/// About -1 to 1, the same for all let go at once.
fn gust(born: f32, stream: f32) -> f32 {
    0.6 * (born * 11.0 + stream * 2.4).sin() + 0.4 * (born * 27.0 + stream * 5.1).sin()
}

struct Told {
    seed: u64,
    speed: f32,
    thick: f32,
    lasts: f32,
    wide: f32,
}

impl Told {
    fn wisp(&self, from: Mouth, wind: Vec3, age: f32) -> Sprite {
        let mut draws = Draws::new(self.seed);
        let slack = (1.0 - (-SLOWED * age).exp()) / SLOWED;
        let way = spread(from.ahead - Vec3::Y * 0.12, 11.0, &mut draws);
        let speed = self.speed * (0.6 + 0.6 * draws.share());
        let (turn, big, curls) = (draws.share(), draws.share(), draws.share());
        let spent = age / self.lasts;
        let round = (turn + age * (0.4 + 0.5 * curls)) * TAU;
        // It curls on itself as it goes, and is shaken where the wind has it.
        let curl = Vec3::new(round.sin(), 0.6 * round.cos(), (round * 0.7 + 2.0).sin());
        let wind = wind * (0.75 + 0.5 * big);
        let at = from.at
            + way * (speed * slack)
            + wind * (age - slack)
            + Vec3::Y * (CLIMBS * age)
            + curl * (0.035 * age * (1.0 + 0.4 * wind.length()));
        let size = (SMALL + (self.wide - SMALL) * spent.powf(0.7)) * (0.7 + 0.6 * big);
        let slowed = (-SLOWED * age).exp();
        let goes = way * (speed * slowed) + wind * (1.0 - slowed);
        let shows = (age / SHOWS).min(1.0);
        Sprite {
            at,
            size,
            rotation: round,
            colour: Vec3::new(0.86, 0.92, 1.0).extend(self.thick),
            fade: shows * shows * (1.0 - spent).powf(1.5),
            // Ragged heads with folds in them, lit by what lights the face.
            look: SpriteLook::Smoke,
            stretch: Some(goes.normalize_or(Vec3::X) * (size + goes.length() * DRAWN_OUT)),
            lying: None,
            frame: Some((self.seed % u64::from(BILLOWS * BILLOWS)) as u32),
            inside: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(at: Vec3) -> Breaths {
        let mouth = |seconds: f64| Mouth {
            seconds,
            at: at + Vec3::Z * seconds as f32,
            ahead: Vec3::X,
        };
        Breaths {
            mouths: vec![vec![mouth(0.0), mouth(4.0)]],
        }
    }

    fn shot(extra: &str) -> Shot {
        let told = format!(
            r#"{{"name": "a", "seconds": 4, "eye": [[0,0,0]], "look": [[1,0,0]], "fov": [40, 40],
                "extras": [{{"who": "a", "at": [0, 0, 0], "faces": 0{extra}}}]}}"#
        );
        serde_json::from_str(&told).expect("a shot")
    }

    fn seen(extra: &str, makes: Vec3, seconds: f64) -> Vec<Sprite> {
        let mut out = Vec::new();
        kept(Vec3::Y).draw(&shot(extra), (Vec3::ZERO, makes), seconds, &mut out);
        out
    }

    #[test]
    fn a_word_goes_out_with_breath_that_hangs_where_it_was_let_go() {
        let blows = r#", "blows": [[1.0, 1.6]]"#;
        assert!(seen(blows, Vec3::ZERO, 0.9).is_empty());
        let hung = seen(blows, Vec3::ZERO, 2.2);
        assert!(hung.len() > 10);
        for wisp in &hung {
            // Its mouth has gone on along z since.
            assert!((0.8..1.9).contains(&wisp.at.z), "{:?}", wisp.at);
            assert!((0.05..0.9).contains(&wisp.at.x), "{:?}", wisp.at);
        }
        assert!(seen(blows, Vec3::ZERO, 3.4).is_empty());
    }

    #[test]
    fn her_way_carries_it_aft_and_tears_it_apart() {
        let blows = r#", "blows": [[1.0, 1.6]]"#;
        let ahead = |makes: Vec3| {
            let wisps = seen(blows, makes, 1.7);
            let ahead: Vec<f32> = wisps.iter().map(|wisp| wisp.at.x).collect();
            assert!(!ahead.is_empty());
            let least = ahead.iter().copied().fold(f32::MAX, f32::min);
            (least, ahead.iter().sum::<f32>() / ahead.len() as f32)
        };
        let (still, torn) = (ahead(Vec3::ZERO), ahead(Vec3::X * 11.4));
        assert!(still.0 > 0.0 && torn.0 < 0.0, "{still:?} {torn:?}");
        assert!(torn.1 < still.1 - 0.1, "{still:?} {torn:?}");
        assert!(!seen(blows, Vec3::ZERO, 2.8).is_empty());
        assert!(seen(blows, Vec3::X * 11.4, 2.8).is_empty());
    }

    #[test]
    fn none_is_seen_indoors_unless_told() {
        let any =
            |extra: &str| (0..40).any(|i| !seen(extra, Vec3::ZERO, 0.1 * f64::from(i)).is_empty());
        assert!(any("") && !any(r#", "inside": true"#));
        assert!(any(r#", "inside": true, "breath": 0.5"#));
    }
}
