//! The intro's shots as data (`assets/film/intro.json`): moments of her sinking, an eye, a cast.

use glam::{Mat4, Vec3};
use serde::Deserialize;
use shoal_render::Camera;
use std::path::Path;

pub const FILE: &str = "film/intro.json";

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reel {
    #[serde(rename = "about")]
    _about: String,
    pub ship: String,
    pub seed: u64,
    /// Seconds of match at which she is struck, by her own `sure_hit`.
    pub struck: f64,
    /// On black while the first shot is made, `seconds` at least.
    pub card: Card,
    pub shots: Vec<Shot>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub words: String,
    pub under: String,
    pub seconds: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    pub name: String,
    /// Seconds of match it opens at; none goes on with the match of the shot before it.
    pub at: Option<f64>,
    pub seconds: f64,
    /// Times the match's own pace.
    #[serde(default = "one")]
    pub pace: f64,
    /// Seconds of match its cast and her loose furniture are let settle before it opens.
    #[serde(default = "settles")]
    pub settle: f64,
    #[serde(default)]
    pub on: On,
    /// Points the eye goes through, and what it looks at meanwhile.
    pub eye: Vec<[f32; 3]>,
    pub look: Vec<[f32; 3]>,
    /// Degrees top to bottom, at its start and its end.
    pub fov: [f32; 2],
    /// Seconds from black and to black; 0 cuts.
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    /// It comes to rest rather than cut away moving.
    #[serde(default)]
    pub rests: bool,
    #[serde(default)]
    pub shakes: Vec<Shake>,
    #[serde(default)]
    pub cast: Vec<Part>,
    #[serde(default)]
    pub says: Vec<Said>,
    #[serde(default)]
    pub sounds: Vec<Sounded>,
    /// The film's own light, on faces her lamps leave dark.
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    /// How far in the match's score is, 0 to 1.
    #[serde(default)]
    pub tension: f32,
}

/// What a shot's points are measured from.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum On {
    /// The sea's face under where she floats, her bow along +x as she is struck.
    #[default]
    Sea,
    /// Her own space, going down with her.
    Her,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shake {
    pub at: f64,
    pub degrees: f32,
    /// Until it has all but died away.
    pub seconds: f32,
}

/// A seat put at a mark; its feet's place in her space.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Which of the match's seats, so which figure (`figure_look`).
    pub seat: usize,
    pub at: [f64; 3],
    /// Degrees from her bow toward starboard.
    pub faces: f64,
    #[serde(default)]
    pub acts: Vec<Act>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Act {
    /// Seconds of match after the shot opens; below 0, as it settles.
    pub from: f64,
    /// Along her and across, walked to in a straight line; none stands still.
    #[serde(default)]
    pub to: Option<[f64; 2]>,
    /// Of a brawler's full run.
    #[serde(default = "one")]
    pub pace: f64,
    /// None looks the way it goes, or stays as it faced.
    #[serde(default)]
    pub faces: Option<f64>,
    #[serde(default)]
    pub braced: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    pub at: f64,
    pub seconds: f64,
    /// In English, translated as the menus' words are.
    pub words: String,
    #[serde(default)]
    pub under: String,
    pub how: How,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Where and when, small in the middle.
    Card,
    /// A shout, large under the middle.
    Shout,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sounded {
    pub at: f64,
    /// A name of the sound kit's `film`.
    pub sound: String,
    /// In the shot's own space; none is heard in the head.
    #[serde(default)]
    pub from: Option<[f32; 3]>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    pub at: [f32; 3],
    pub kelvin: f32,
    pub candela: f32,
    /// Metres.
    pub range: f32,
}

fn one() -> f64 {
    1.0
}

fn settles() -> f64 {
    2.0
}

impl Reel {
    pub fn load() -> Result<Reel, String> {
        Reel::read(&crate::asset_path(FILE))
    }

    pub fn read(path: &Path) -> Result<Reel, String> {
        let text =
            std::fs::read_to_string(path).map_err(|why| format!("{}: {why}", path.display()))?;
        let reel: Reel =
            serde_json::from_str(&text).map_err(|why| format!("{}: {why}", path.display()))?;
        let problems = reel.problems();
        if problems.is_empty() {
            Ok(reel)
        } else {
            Err(format!("{}: {}", path.display(), problems.join("; ")))
        }
    }

    fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        match self.shots.first() {
            None => found.push("no shots".to_string()),
            Some(first) if first.at.is_none() => {
                found.push(format!("{}: the first shot opens at no moment", first.name));
            }
            Some(_) => {}
        }
        for shot in &self.shots {
            if shot.seconds <= 0.0 || shot.pace <= 0.0 {
                found.push(format!("{}: lasts no time", shot.name));
            }
            if shot.eye.is_empty() || shot.look.is_empty() {
                found.push(format!("{}: no eye, or nothing looked at", shot.name));
            }
            if shot.at.is_none() && !shot.cast.is_empty() {
                found.push(format!("{}: a cast in a match gone on with", shot.name));
            }
        }
        found
    }

    /// Its shots' seconds, one after another.
    #[cfg(test)]
    pub fn seconds(&self) -> f64 {
        self.shots.iter().map(|shot| shot.seconds).sum()
    }

    /// Seats enough for its largest cast.
    pub fn seats(&self) -> usize {
        let seats = self.shots.iter().flat_map(|shot| &shot.cast);
        seats.map(|part| part.seat + 1).max().unwrap_or(0)
    }
}

impl Shot {
    /// The eye `seconds` in, `her` her matrix then; `felt` the view kick's setting.
    pub fn camera(&self, seconds: f64, her: Mat4, felt: f32) -> Camera {
        let through = (seconds / self.seconds).clamp(0.0, 1.0) as f32;
        let share = if self.rests {
            1.0 - (1.0 - through).powi(2)
        } else {
            through
        };
        let place = |points: &[[f32; 3]]| {
            let at = along(points, share);
            match self.on {
                On::Sea => at,
                On::Her => her.transform_point3(at),
            }
        };
        let (eye, look) = (place(&self.eye), place(&self.look));
        let mut camera = Camera::look_at(eye, look);
        let shaken = self.shaken(seconds) * felt.clamp(0.0, 1.0);
        camera.yaw += shaken.x;
        camera.pitch += shaken.y;
        camera.roll = shaken.z;
        let [from, to] = self.fov;
        camera.fov_y = (from + (to - from) * share).to_radians();
        camera
    }

    /// Radians: yaw, pitch and roll.
    fn shaken(&self, seconds: f64) -> Vec3 {
        let mut all = Vec3::ZERO;
        for shake in &self.shakes {
            let since = (seconds - shake.at) as f32;
            if since < 0.0 || shake.seconds <= 0.0 {
                continue;
            }
            // e^-4 of it is left when its seconds are up.
            let left = shake.degrees.to_radians() * (-4.0 * since / shake.seconds).exp();
            let swing =
                |hz: f32, by: f32| (std::f32::consts::TAU * hz * since + by).sin() * left * 0.5;
            all += Vec3::new(
                swing(5.3, 0.0) + swing(11.7, 1.9),
                swing(7.1, 0.7) + swing(13.3, 2.6),
                (swing(4.1, 1.3) + swing(9.7, 0.2)) * 0.6,
            );
        }
        all
    }

    /// The black over it, 0 to 1.
    pub fn black(&self, seconds: f64) -> f32 {
        let share = |left: f64, of: f64| if of <= 0.0 { 1.0 } else { left / of };
        let from = share(seconds, self.fade_in);
        let to = share(self.seconds - seconds, self.fade_out);
        1.0 - from.min(to).clamp(0.0, 1.0) as f32
    }

    /// The words up `seconds` in, and how long each has been and will be.
    pub fn said(&self, seconds: f64) -> impl Iterator<Item = (&Said, f32, f32)> {
        self.says.iter().filter_map(move |said| {
            let since = seconds - said.at;
            (0.0..said.seconds).contains(&since).then_some((
                said,
                since as f32,
                (said.seconds - since) as f32,
            ))
        })
    }
}

/// Catmull-Rom through the points, each stretch as long as the next; `share` 0 to 1.
fn along(points: &[[f32; 3]], share: f32) -> Vec3 {
    let point = |index: usize| Vec3::from(points[index.min(points.len() - 1)]);
    if points.len() < 2 {
        return point(0);
    }
    let last = points.len() - 1;
    let at = share.clamp(0.0, 1.0) * last as f32;
    let from = (at as usize).min(last - 1);
    let t = at - from as f32;
    let (b, c) = (point(from), point(from + 1));
    // Past either end the line goes straight on, so two points are a straight line.
    let a = if from == 0 {
        b * 2.0 - c
    } else {
        point(from - 1)
    };
    let d = if from + 1 == last {
        c * 2.0 - b
    } else {
        point(from + 2)
    };
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (b * 2.0
        + (c - a) * t
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t2
        + (b * 3.0 - a - c * 3.0 + d) * t3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(more: &str) -> Shot {
        let text = format!(
            r#"{{"name": "a", "at": 5.0, "seconds": 4.0, "eye": [[0, 0, 0], [8, 0, 0]],
                "look": [[0, 0, 10], [8, 0, 10]], "fov": [40, 20]{more}}}"#
        );
        serde_json::from_str(&text).expect("a shot")
    }

    #[test]
    fn an_eye_goes_evenly_between_two_points_and_through_every_other() {
        let shot = shot("");
        let at = |seconds| shot.camera(seconds, Mat4::IDENTITY, 1.0);
        assert!(at(1.0).position.distance(Vec3::new(2.0, 0.0, 0.0)) < 1e-4);
        assert!((at(2.0).fov_y.to_degrees() - 30.0).abs() < 1e-3);
        assert!(at(9.0).position.distance(Vec3::new(8.0, 0.0, 0.0)) < 1e-4);
        assert!(at(1.0).forward().distance(Vec3::Z) < 1e-4);
        let bent = [[0.0; 3], [1.0, 4.0, 0.0], [9.0, 0.0, 0.0]];
        assert!(along(&bent, 0.5).distance(Vec3::new(1.0, 4.0, 0.0)) < 1e-5);
        assert_eq!(along(&bent[..1], 0.7), Vec3::ZERO);
    }

    #[test]
    fn an_eye_on_her_goes_down_with_her() {
        let shot = shot(r#", "on": "her""#);
        let down = Mat4::from_translation(Vec3::new(0.0, -3.0, 0.0));
        assert!((shot.camera(1.0, down, 1.0).position.y + 3.0).abs() < 1e-5);
    }

    #[test]
    fn it_fades_from_black_and_to_black_and_cuts_where_it_does_not() {
        let faded = shot(r#", "fade_in": 1.0, "fade_out": 0.5"#);
        assert_eq!(faded.black(0.0), 1.0);
        assert_eq!(faded.black(0.5), 0.5);
        assert_eq!(faded.black(2.0), 0.0);
        assert_eq!(faded.black(4.0), 1.0);
        assert_eq!(shot("").black(0.0), 0.0);
        assert_eq!(shot("").black(4.0), 0.0);
    }

    #[test]
    fn a_shake_dies_away_and_the_view_kicks_setting_leaves_it_out() {
        let shot = shot(r#", "shakes": [{"at": 1.0, "degrees": 2.0, "seconds": 2.0}]"#);
        let most = |from: f64, felt: f32| {
            (0..60)
                .map(|i| {
                    let camera = shot.camera(from + f64::from(i) * 0.01, Mat4::IDENTITY, felt);
                    camera.forward().angle_between(Vec3::Z)
                })
                .fold(0.0, f32::max)
                .to_degrees()
        };
        assert!(most(0.0, 1.0) < 0.05, "before it");
        assert!((0.5..4.0).contains(&most(1.0, 1.0)), "{}", most(1.0, 1.0));
        assert!(most(3.0, 1.0) < 0.2, "{}", most(3.0, 1.0));
        assert!(most(1.0, 0.0) < 0.05, "set to none");
    }

    #[test]
    fn a_reel_that_cannot_be_shown_says_why() {
        let reel = |shots: &str| Reel {
            _about: String::new(),
            ship: "tug".into(),
            seed: 1,
            struck: 5.0,
            card: Card {
                words: String::new(),
                under: String::new(),
                seconds: 1.0,
            },
            shots: serde_json::from_str(shots).expect("shots"),
        };
        assert_eq!(reel("[]").problems(), ["no shots"]);
        let still = r#"[{"name": "a", "at": null, "seconds": 0, "eye": [], "look": [[0, 0, 0]],
            "fov": [40, 40]}]"#;
        assert_eq!(reel(still).problems().len(), 3);
    }
}
