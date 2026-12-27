//! Water, steam and spray thrown for a shot (ADR 0369): the match's own effects, cued by its reel.

use super::spaces::On;
use drawing::axes::to_sim;
use drawing::fx_cue::{FxCue, What};
use glam::{Mat4, Vec3};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gush {
    pub from: f64,
    pub seconds: f64,
    /// Seconds between its beats.
    #[serde(default = "beat")]
    pub every: f64,
    /// One end of the tear it comes through, and the other; the one alone is a point.
    pub at: [f32; 3],
    #[serde(default)]
    pub to: Option<[f32; 3]>,
    /// m/s both go.
    #[serde(default)]
    pub goes: [f32; 3],
    #[serde(default = "up")]
    pub toward: [f32; 3],
    #[serde(default = "whole")]
    pub strength: f64,
    #[serde(default)]
    pub inside: bool,
    pub throws: Throws,
}

/// Metres.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Throws {
    /// A sheet: how far it carries, how far it falls, how thick it comes.
    Jet {
        carries: f64,
        falls: f64,
        thick: f64,
    },
    Spray {
        rise: f64,
    },
    Spurt {
        rise: f64,
    },
    Mist {
        rise: f64,
    },
    Steam {
        lasts: f64,
    },
    Cloud,
    Debris,
}

fn beat() -> f64 {
    0.1
}

fn up() -> [f32; 3] {
    [0.0, 1.0, 0.0]
}

fn whole() -> f64 {
    1.0
}

impl Gush {
    /// Whether one of its beats falls after `was` and by `now`.
    fn beats(&self, was: f64, now: f64) -> bool {
        let every = self.every.max(1e-3);
        let beat = |seconds: f64| ((seconds - self.from) / every).floor();
        let now = now.min(self.from + self.seconds);
        now >= self.from && (was < self.from || beat(now) > beat(was))
    }

    fn cue(&self, seconds: f64) -> FxCue {
        let what = match self.throws {
            Throws::Jet { carries, falls, .. } => What::Jet {
                rise: carries,
                drop: falls,
                source: -1,
            },
            Throws::Spray { rise } => What::Spray { rise },
            Throws::Spurt { rise } => What::Spurt { rise },
            Throws::Mist { rise } => What::Mist { rise },
            Throws::Steam { lasts } => What::Steam { seconds: lasts },
            Throws::Cloud => What::Cloud,
            Throws::Debris => What::Debris,
        };
        let gone = Vec3::from(self.goes) * (seconds - self.from) as f32;
        let point = |at: [f32; 3]| to_sim(Vec3::from(at) + gone);
        let mut cue = FxCue::new(what, 0, point(self.at));
        cue.end = point(self.to.unwrap_or(self.at));
        cue.toward = to_sim(Vec3::from(self.toward).normalize_or(Vec3::Y));
        cue.strength = self.strength;
        cue.inside = self.inside;
        if let Throws::Jet { thick, .. } = self.throws {
            cue.radius = thick;
        }
        cue
    }
}

/// What these throw between two moments of a shot, each with the space it is told in.
pub fn thrown(gushes: &[Gush], (on, her): (On, Mat4), was: f64, now: f64) -> Vec<(FxCue, Mat4)> {
    let space = match on {
        On::Sea => Mat4::IDENTITY,
        On::Her => her,
    };
    let due = gushes.iter().filter(|gush| gush.beats(was, now));
    due.map(|gush| (gush.cue(now), space)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gush_beats_evenly_from_its_first_second_to_its_last() {
        let gushes: Vec<Gush> = serde_json::from_str(
            r#"[{"from": 1, "seconds": 2, "every": 0.25, "at": [0, 1, 2], "toward": [0, 0, -3],
                "throws": {"jet": {"carries": 6, "falls": 2, "thick": 0.4}}}]"#,
        )
        .expect("a jet");
        let space = (On::Her, Mat4::IDENTITY);
        let mut beats = Vec::new();
        for frame in 0..240 {
            let (was, now) = (f64::from(frame - 1) / 60.0, f64::from(frame) / 60.0);
            for (cue, _) in thrown(&gushes, space, was, now) {
                assert_eq!((cue.radius, cue.toward.z), (0.4, -1.0));
                beats.push(now);
            }
        }
        assert_eq!(beats.len(), 9, "{beats:?}");
        assert!(beats[0] >= 1.0 && beats[8] <= 3.02, "{beats:?}");
    }
}
