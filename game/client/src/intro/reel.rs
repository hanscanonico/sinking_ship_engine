//! The intro's shots as data (`assets/film/intro.json`): moments of her sinking, an eye, a cast.

use super::billow::Billow;
use super::blaze::Blaze;
use super::boat::{self, Boat};
use super::boil::Boil;
use super::cast::{Extra, Person};
use super::flood::Flood;
use super::gape::Gape;
use super::gush::Gush;
use super::looks::{strays, Looks};
use super::pace::Pace;
use super::plunge::Plunge;
use super::props::{Prop, Shed};
use super::rocket::Rocket;
use super::shear::Shear;
use super::sparks::Sparks;
use super::torrent::Torrent;
use super::wake::Ring;
use glam::{Mat4, Vec2, Vec3};
use serde::Deserialize;
use shoal_render::Camera;
use std::collections::BTreeMap;
use std::path::Path;

pub const FILE: &str = "film/intro.json";

/// Where a shot's extras are counted from, over any seat's number.
pub const EXTRAS: usize = 100;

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
    pub sea: Sea,
    /// What a shot's own leave out.
    #[serde(default)]
    pub looks: Looks,
    /// By the name a shot's extras go by.
    #[serde(default)]
    pub people: BTreeMap<String, Person>,
    pub shots: Vec<Shot>,
}

/// Its own sea in the place of the game's: hers that night was flat calm.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sea {
    /// m/s, ten metres up.
    pub wind: f32,
    /// Metres.
    pub swell: f32,
    pub foam: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub words: String,
    pub under: String,
    pub seconds: f64,
    /// The act of the kit's `music.film` under it.
    pub score: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shot {
    pub name: String,
    /// Seconds of match it opens at; none goes on with the match of the shot before it.
    pub at: Option<f64>,
    /// What befalls her that `at` is counted from: "Parted boiler_rooms_1_2" (`take::befalls`).
    #[serde(default)]
    pub after: Option<String>,
    pub seconds: f64,
    #[serde(default)]
    pub pace: Pace,
    /// Seconds of match its cast and her loose furniture are let settle before it opens.
    #[serde(default = "settles")]
    pub settle: f64,
    #[serde(default)]
    pub on: On,
    /// Once she has parted, which piece of her `her` is: 1 her after part, 2 her fore.
    #[serde(default)]
    pub piece: i32,
    /// m/s she makes through the sea: she lies still in the world, so the sea goes by her.
    #[serde(default)]
    pub steams: f32,
    /// Points the eye goes through, and what it looks at meanwhile.
    pub eye: Vec<[f32; 3]>,
    pub look: Vec<[f32; 3]>,
    /// The seat whose eyes `look` is measured from, or the extra's from `EXTRAS` up.
    #[serde(default)]
    pub watches: Option<usize>,
    /// As `watches`, for `eye`.
    #[serde(default)]
    pub follows: Option<usize>,
    /// The eye rides the sea's face: its height is over the water under it.
    #[serde(default)]
    pub afloat: bool,
    /// Which of its boats the eye is in, and `look` with it unless it `watches`.
    #[serde(default)]
    pub rides: Option<usize>,
    #[serde(default)]
    pub boats: Vec<Boat>,
    /// Degrees top to bottom, at its start and its end.
    pub fov: [f32; 2],
    /// Degrees leant to its right, at its start and its end.
    #[serde(default)]
    pub roll: [f32; 2],
    /// The shares of it spent getting under way and coming to rest; 0 cuts in or away moving.
    #[serde(default)]
    pub ease: [f32; 2],
    /// Degrees an eye held by hand strays.
    #[serde(default)]
    pub hand: f32,
    /// Seconds from black and to black; 0 cuts.
    #[serde(default)]
    pub fade_in: f64,
    #[serde(default)]
    pub fade_out: f64,
    #[serde(default)]
    pub looks: Looks,
    #[serde(default)]
    pub shakes: Vec<Shake>,
    #[serde(default)]
    pub cast: Vec<Part>,
    /// The film's own people, whom no seat stands behind.
    #[serde(default)]
    pub extras: Vec<Extra>,
    /// Boxes of her own space, corner to corner: what has its middle in one is struck from the set.
    #[serde(default)]
    pub cleared: Vec<[[f32; 3]; 2]>,
    #[serde(default)]
    pub props: Vec<Prop>,
    #[serde(default)]
    pub blazes: Vec<Blaze>,
    #[serde(default)]
    pub billows: Vec<Billow>,
    #[serde(default)]
    pub sheds: Vec<Shed>,
    #[serde(default)]
    pub gape: Option<Gape>,
    #[serde(default)]
    pub shears: Vec<Shear>,
    #[serde(default)]
    pub gushes: Vec<Gush>,
    #[serde(default)]
    pub boils: Vec<Boil>,
    /// Her water where it is the film's; the match's anywhere else.
    #[serde(default)]
    pub floods: Vec<Flood>,
    #[serde(default)]
    pub rockets: Vec<Rocket>,
    #[serde(default)]
    pub sparks: Vec<Sparks>,
    #[serde(default)]
    pub plunges: Vec<Plunge>,
    #[serde(default)]
    pub rings: Vec<Ring>,
    #[serde(default)]
    pub torrents: Vec<Torrent>,
    #[serde(default)]
    pub says: Vec<Said>,
    #[serde(default)]
    pub sounds: Vec<Sounded>,
    /// The film's own light, on faces her lamps leave dark.
    #[serde(default)]
    pub lamps: Vec<Lamp>,
    /// The act of the kit's `music.film` that begins as it opens; none goes on with the one before.
    #[serde(default)]
    pub score: Option<String>,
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
    /// What is said, under the picture.
    Speech,
    /// How late it has become, small in the picture's lower corner.
    Hour,
    /// The game's name, never translated.
    Title,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sounded {
    pub at: f64,
    /// A name of the sound kit's `film`.
    pub sound: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lamp {
    pub at: [f32; 3],
    pub kelvin: f32,
    pub candela: f32,
    /// Metres.
    pub range: f32,
    /// What a spot points at, and the degrees across it lights; none lights all round.
    #[serde(default)]
    pub toward: Option<[f32; 3]>,
    #[serde(default = "spread")]
    pub spread: f32,
    #[serde(default)]
    pub casts: bool,
    /// Its globe, metres: how soft it is.
    #[serde(default = "globe")]
    pub globe: f32,
    /// How much of it a fire's flicker takes, 0 to 1.
    #[serde(default)]
    pub flickers: f32,
    /// Lit from and to so many seconds of the shot.
    #[serde(default)]
    pub lit: Option<[f64; 2]>,
    /// Which of the shot's boats it is in.
    #[serde(default)]
    pub rides: Option<usize>,
}

/// What a shot is measured against as it is shown.
pub struct Set<'a> {
    pub her: Mat4,
    /// The boat the shot rides.
    pub boat: Option<Mat4>,
    /// A seat's eyes in the world, or an extra's from `EXTRAS` up.
    pub seat: &'a dyn Fn(usize) -> Option<Vec3>,
    /// The sea's face there, metres.
    pub sea: &'a dyn Fn(Vec2) -> f32,
    /// The view kick's setting, 0 to 1.
    pub felt: f32,
}

/// Her in the world as a shot is played on her; then all of her, her after part and her fore.
#[derive(Clone, Copy, Debug)]
pub struct Hers {
    pub her: Mat4,
    pub pieces: [Mat4; 3],
    /// The shot's, as they lie now.
    pub boats: [Mat4; boat::MOST],
}

impl Hers {
    /// Of what names the piece of her it is on or the boat it `rides`, or else the shot's.
    pub fn space(&self, on: On, piece: Option<usize>, rides: Option<usize>) -> (On, Mat4) {
        let boat = rides.and_then(|boat| self.boats.get(boat));
        let own = boat.or_else(|| self.pieces.get(piece?));
        own.map_or((on, self.her), |&own| (On::Her, own))
    }

    pub fn matrix(&self, on: On, piece: Option<usize>, rides: Option<usize>) -> Mat4 {
        match self.space(on, piece, rides) {
            (On::Sea, _) => Mat4::IDENTITY,
            (On::Her, own) => own,
        }
    }
}

pub fn placed(on: On, at: [f32; 3], her: Mat4) -> Vec3 {
    match on {
        On::Sea => Vec3::from(at),
        On::Her => her.transform_point3(Vec3::from(at)),
    }
}

/// A way rather than a point.
pub fn turned(on: On, way: [f32; 3], her: Mat4) -> Vec3 {
    let way = Vec3::from(way).normalize_or(Vec3::Y);
    match on {
        On::Sea => way,
        On::Her => her.transform_vector3(way),
    }
}

fn one() -> f64 {
    1.0
}

fn spread() -> f32 {
    60.0
}

fn globe() -> f32 {
    0.3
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
            if shot.seconds <= 0.0 || !shot.pace.runs() {
                found.push(format!("{}: lasts no time", shot.name));
            }
            if shot.eye.is_empty() || shot.look.is_empty() {
                found.push(format!("{}: no eye, or nothing looked at", shot.name));
            }
            if shot.at.is_none() && !shot.cast.is_empty() {
                found.push(format!("{}: a cast in a match gone on with", shot.name));
            }
            let strangers = (shot.extras.iter()).filter(|one| !self.people.contains_key(&one.who));
            found.extend(strangers.map(|one| format!("{}: who is {}?", shot.name, one.who)));
            let rides = (shot.extras.iter().map(|extra| extra.rides))
                .chain(shot.props.iter().map(|prop| prop.rides))
                .chain(shot.lamps.iter().map(|lamp| lamp.rides))
                .chain([shot.rides]);
            if shot.boats.len() > boat::MOST || rides.flatten().any(|at| at >= shot.boats.len()) {
                found.push(format!("{}: a boat it has not", shot.name));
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
    pub fn camera(&self, seconds: f64, set: &Set) -> Camera {
        let share = eased(
            (seconds / self.seconds).clamp(0.0, 1.0) as f32,
            self.ease[0],
            self.ease[1],
        );
        let place = |points: &[[f32; 3]], seat: Option<usize>| {
            let at = along(points, share);
            // From a seat's eyes a point is a way off them, turned as the shot's space is.
            match seat.and_then(set.seat) {
                Some(eyes) if self.on == On::Her => eyes + set.her.transform_vector3(at),
                Some(eyes) => eyes + at,
                None => set.boat.map_or_else(
                    || placed(self.on, at.to_array(), set.her),
                    |boat| boat.transform_point3(at),
                ),
            }
        };
        let mut eye = place(&self.eye, self.follows);
        if self.afloat {
            eye.y += (set.sea)(Vec2::new(eye.x, eye.z));
        }
        let mut camera = Camera::look_at(eye, place(&self.look, self.watches));
        let (aside, strayed) = strays(seconds, self.hand);
        let right = camera.forward().cross(Vec3::Y).normalize_or(Vec3::X);
        camera.position += right * aside.x + right.cross(camera.forward()) * aside.y;
        let moved = strayed + self.shaken(seconds) * set.felt.clamp(0.0, 1.0);
        let between = |[from, to]: [f32; 2]| from + (to - from) * share;
        camera.yaw += moved.x;
        camera.pitch += moved.y;
        camera.roll = moved.z + between(self.roll).to_radians();
        camera.fov_y = between(self.fov).to_radians();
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

/// How far along at `through` of its time, its speed even but for its first and last shares.
fn eased(through: f32, first: f32, last: f32) -> f32 {
    let (first, last) = (first.clamp(0.0, 1.0), last.clamp(0.0, 1.0 - first.min(1.0)));
    let even = 1.0 / (1.0 - (first + last) * 0.5);
    if through < first {
        even * through * through / (2.0 * first)
    } else if through > 1.0 - last {
        1.0 - even * (1.0 - through) * (1.0 - through) / (2.0 * last)
    } else {
        even * (through - first * 0.5)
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

    fn against(her: Mat4, felt: f32) -> Set<'static> {
        Set {
            her,
            boat: None,
            seat: &|seat| (seat == 2).then_some(Vec3::new(4.0, 1.6, 6.0)),
            sea: &|_| 0.5,
            felt,
        }
    }

    #[test]
    fn an_eye_follows_a_seat_or_watches_it_and_rides_the_sea() {
        let at = |more: &str| shot(more).camera(0.0, &against(Mat4::IDENTITY, 1.0));
        assert!((at(r#", "afloat": true"#).position.y - 0.5).abs() < 1e-6);
        let follows = at(r#", "follows": 2"#);
        assert!(follows.position.distance(Vec3::new(4.0, 1.6, 6.0)) < 1e-6);
        let watches = shot(r#", "watches": 2"#);
        let looked = watches
            .camera(0.0, &against(Mat4::IDENTITY, 1.0))
            .forward()
            .angle_between(Vec3::new(4.0, 1.6, 16.0));
        assert!(looked < 1e-3, "{looked}");
        // A seat out of the match is no place: the points are the shot's own.
        assert_eq!(at(r#", "follows": 5"#).position, Vec3::ZERO);
    }

    #[test]
    fn an_eye_gets_under_way_and_comes_to_rest_as_its_shares_say() {
        assert_eq!((eased(0.25, 0.0, 0.0), eased(1.0, 0.0, 0.0)), (0.25, 1.0));
        for (first, last) in [(0.3, 0.0), (0.0, 1.0), (0.5, 0.5), (0.2, 0.4)] {
            assert_eq!(eased(0.0, first, last), 0.0);
            assert!((eased(1.0, first, last) - 1.0).abs() < 1e-6);
            let steps: Vec<f32> = (0..=100)
                .map(|i| eased(i as f32 / 100.0, first, last))
                .collect();
            let gone: Vec<f32> = steps.windows(2).map(|w| w[1] - w[0]).collect();
            assert!(gone.iter().all(|by| *by >= 0.0), "never back");
            assert!(gone.windows(2).all(|w| (w[1] - w[0]).abs() < 1.5e-3));
            assert!(first == 0.0 || gone[0] < 0.002, "from still");
            assert!(last == 0.0 || gone[99] < 0.002, "to still");
        }
    }

    #[test]
    fn an_eye_goes_evenly_between_two_points_and_through_every_other() {
        let shot = shot("");
        let at = |seconds| shot.camera(seconds, &against(Mat4::IDENTITY, 1.0));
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
        assert!((shot.camera(1.0, &against(down, 1.0)).position.y + 3.0).abs() < 1e-5);
    }

    #[test]
    fn an_eye_in_a_boat_goes_with_it_and_may_watch_one_who_is_not() {
        let down = Mat4::from_translation(Vec3::new(0.0, -3.0, 0.0));
        let set = Set {
            boat: Some(down),
            ..against(Mat4::IDENTITY, 1.0)
        };
        let seen = shot(r#", "rides": 0"#).camera(0.0, &set);
        assert!(seen.position.distance(Vec3::NEG_Y * 3.0) < 1e-5);
        assert!(seen.forward().distance(Vec3::Z) < 1e-4);
        let up = shot(r#", "rides": 0, "watches": 2"#).camera(0.0, &set);
        assert!(up.forward().y > 0.2, "{}", up.forward());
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
                    let seconds = from + f64::from(i) * 0.01;
                    let camera = shot.camera(seconds, &against(Mat4::IDENTITY, felt));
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
                score: String::new(),
            },
            sea: Sea {
                wind: 2.0,
                swell: 0.1,
                foam: 0.0,
            },
            looks: Looks::default(),
            people: BTreeMap::new(),
            shots: serde_json::from_str(shots).expect("shots"),
        };
        assert_eq!(reel("[]").problems(), ["no shots"]);
        let still = r#"[{"name": "a", "at": null, "seconds": 0, "eye": [], "look": [[0, 0, 0]],
            "fov": [40, 40]}]"#;
        assert_eq!(reel(still).problems().len(), 3);
        let unhired = r#"[{"name": "a", "at": 5, "seconds": 1, "eye": [[0, 0, 0]],
            "look": [[1, 0, 0]], "fov": [40, 40],
            "extras": [{"who": "nobody", "at": [0, 0, 0], "faces": 0}]}]"#;
        assert_eq!(reel(unhired).problems().len(), 1);
    }
}
