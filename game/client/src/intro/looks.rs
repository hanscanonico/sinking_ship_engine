//! How a shot is lit, exposed, graded and focused, as its reel says (ADR 0368).

use super::reel::{placed, turned, On, Set};
use crate::her_lights::Failing;
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use serde::Deserialize;
use shoal_render::{kelvin, Aurora, Camera, Exposure, Grade, Key, Lens, Lighting, PostFx, Soft};

/// Parts of a second a shutter is open for: a film camera's 48 wipes a face out as it turns.
const SHUTTER: f32 = 96.0;
/// The most frames of motion a shutter streaks: past it, a guess from the last one is wrong.
const MOST_STREAKED: f32 = 2.0;

/// Whatever a shot leaves out is the film's own, and what that leaves out the game's night.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Looks {
    /// EV100 it is exposed at; none is metered, as a match is.
    pub ev: Option<f32>,
    pub key: Option<KeyLight>,
    pub fill: Option<FillLight>,
    /// `Lighting::bounce`.
    pub bounce: Option<f32>,
    pub soft: Option<SoftLight>,
    pub grade: Option<Cdl>,
    /// Times the stars' own light.
    pub stars: Option<f32>,
    /// `Aurora::light`, and degrees round to it over the sea as an extra `faces`.
    pub aurora: Option<[f32; 2]>,
    /// `Lighting::cloud_cover`.
    pub clouds: Option<f32>,
    /// Times the night's own fog.
    pub mist: Option<f32>,
    /// The share of her lamps' light, by seconds of the shot, over what the match leaves them.
    pub mains: Option<Vec<[f32; 2]>>,
    /// Over it, of some of her lamps alone.
    pub failing: Option<Vec<Stretch>>,
    /// Of her furnaces' light, told the same way.
    pub fires: Option<Vec<[f32; 2]>>,
    /// Texels a side of a lamp's shadow, 256 where untold: of 512 ten lamps cast, of 1024 two.
    pub shadows: Option<u32>,
    /// Times her long glow over the sea.
    pub glow: Option<f32>,
    /// The share of day a match's spray and steam shine of (`SpriteLook::glow`): none where untold.
    pub day: Option<f32>,
    /// Times how thick her water lies before an eye in it.
    pub murk: Option<f32>,
    /// `Immersion::silt`.
    pub silt: Option<f32>,
    pub bloom: Option<f32>,
    pub vignette: Option<f32>,
    pub grain: Option<f32>,
    /// An f-number; none and all is sharp.
    pub stop: Option<f32>,
    /// Parts of a second its shutter is open for, `SHUTTER` where untold.
    pub shutter: Option<f32>,
    /// Of the settings' render scale, while it plays live: for a lens filled with water.
    pub scale: Option<f32>,
    /// A disc's width over its height.
    pub squeeze: Option<f32>,
    /// What it is focused on, one after another.
    pub focus: Option<Vec<Pull>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stretch {
    /// From and to so many metres along her.
    along: [f32; 2],
    /// Told as `mains` is.
    share: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyLight {
    /// The way it comes from, in the shot's space.
    pub from: [f32; 3],
    pub lux: f32,
    pub kelvin: f32,
    /// Over its kelvin's colour: the northern lights' green has none.
    #[serde(default = "white")]
    pub tint: [f32; 3],
    /// Degrees across: how soft its shadows are.
    #[serde(default = "wide")]
    pub wide: f32,
}

/// From all round out of doors: in shadow the key alone leaves a hole.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillLight {
    pub lux: f32,
    pub kelvin: f32,
    #[serde(default = "white")]
    pub tint: [f32; 3],
}

/// On people alone, as from a wide screen by the eye: a face lit by lamps alone has black holes.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoftLight {
    /// The way it comes from: to the eye's right, up, and back behind it.
    #[serde(default = "over_the_shoulder")]
    pub from: [f32; 3],
    pub lux: f32,
    pub kelvin: f32,
    #[serde(default = "white")]
    pub tint: [f32; 3],
    /// `Soft::round`.
    #[serde(default = "round")]
    pub round: f32,
    /// `Soft::seen`.
    #[serde(default)]
    pub seen: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cdl {
    slope: [f32; 3],
    offset: [f32; 3],
    power: [f32; 3],
    saturation: f32,
}

impl Default for Cdl {
    fn default() -> Cdl {
        Cdl {
            slope: [1.0; 3],
            offset: [0.0; 3],
            power: [1.0; 3],
            saturation: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pull {
    /// Seconds of the shot it begins at.
    #[serde(default)]
    pub at: f64,
    /// Seconds it takes.
    #[serde(default = "pulls")]
    pub over: f64,
    pub on: Sharp,
}

/// What is sharp.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub enum Sharp {
    Metres(f32),
    /// In the shot's space.
    Point([f32; 3]),
    /// Its eyes, wherever it goes; an extra's from `reel::EXTRAS` up.
    Seat {
        seat: usize,
    },
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

fn wide() -> f32 {
    2.0
}

fn over_the_shoulder() -> [f32; 3] {
    [0.4, 0.5, 0.8]
}

fn round() -> f32 {
    0.25
}

fn pulls() -> f64 {
    0.7
}

/// Between the keys either side of a moment; its first before them, its last after.
fn keyed(keys: &[[f32; 2]], at: f32) -> Option<f32> {
    let after = keys.partition_point(|[from, _]| *from <= at);
    let before = after.checked_sub(1).map(|k| keys[k]);
    match (before, keys.get(after).copied()) {
        (Some([from, a]), Some([to, b])) => {
            Some(a + (b - a) * ((at - from) / (to - from).max(1e-3)).clamp(0.0, 1.0))
        }
        (Some([_, share]), None) | (None, Some([_, share])) => Some(share),
        (None, None) => None,
    }
}

impl Looks {
    pub fn over(&self, film: &Looks) -> Looks {
        let either = |own: &Option<f32>, film: &Option<f32>| own.or(*film);
        Looks {
            ev: either(&self.ev, &film.ev),
            key: self.key.or(film.key),
            fill: self.fill.or(film.fill),
            bounce: either(&self.bounce, &film.bounce),
            soft: self.soft.or(film.soft),
            grade: self.grade.or(film.grade),
            stars: either(&self.stars, &film.stars),
            aurora: self.aurora.or(film.aurora),
            clouds: either(&self.clouds, &film.clouds),
            mist: either(&self.mist, &film.mist),
            mains: self.mains.clone().or_else(|| film.mains.clone()),
            failing: self.failing.clone().or_else(|| film.failing.clone()),
            fires: self.fires.clone().or_else(|| film.fires.clone()),
            shadows: self.shadows.or(film.shadows),
            glow: either(&self.glow, &film.glow),
            day: either(&self.day, &film.day),
            murk: either(&self.murk, &film.murk),
            silt: either(&self.silt, &film.silt),
            bloom: either(&self.bloom, &film.bloom),
            vignette: either(&self.vignette, &film.vignette),
            grain: either(&self.grain, &film.grain),
            stop: either(&self.stop, &film.stop),
            shutter: either(&self.shutter, &film.shutter),
            scale: either(&self.scale, &film.scale),
            squeeze: either(&self.squeeze, &film.squeeze),
            focus: self.focus.clone().or_else(|| film.focus.clone()),
        }
    }

    /// On the night's light as the sky made it.
    pub fn light(&self, light: &mut Lighting, on: On, her: Mat4) {
        let set = |to: &mut f32, own: Option<f32>| *to = own.unwrap_or(*to);
        set(&mut light.stars, self.stars);
        set(&mut light.cloud_cover, self.clouds);
        set(&mut light.vignette, self.vignette);
        set(&mut light.bloom_strength, self.bloom);
        light.stars_filmed = 1.0;
        light.aurora = self.aurora.map(|[light, round]| Aurora {
            toward: Vec2::from_angle(round.to_radians()).extend(0.0).xzy(),
            light,
        });
        light.fog_density *= self.mist.unwrap_or(1.0);
        light.key = self.key.map(|key| Key {
            toward: turned(on, key.from, her),
            color: kelvin(key.kelvin) * Vec3::from(key.tint) * key.lux,
            angular_radius: (key.wide * 0.5).to_radians(),
        });
        light.fill = self.fill.map_or(Vec3::ZERO, |fill| {
            kelvin(fill.kelvin) * Vec3::from(fill.tint) * fill.lux
        });
        light.bounce = self.bounce.unwrap_or(0.0);
    }

    /// Beside the eye, once that is in its place.
    pub fn soft(&self, eye: &Camera) -> Option<Soft> {
        let soft = self.soft?;
        let (right, up) = eye.right_up();
        let [aside, over, behind] = soft.from;
        Some(Soft {
            toward: (right * aside + up * over - eye.forward() * behind).normalize_or(Vec3::Y),
            color: kelvin(soft.kelvin) * Vec3::from(soft.tint) * soft.lux,
            round: soft.round,
            seen: soft.seen,
        })
    }

    /// Of her lamps' light, 0 to 1; none is the match's own.
    pub fn mains(&self, seconds: f64) -> Option<f32> {
        keyed(self.mains.as_ref()?, seconds as f32)
    }

    pub fn failing(&self, seconds: f64) -> Vec<Failing> {
        let told = self.failing.iter().flatten();
        told.filter_map(|stretch| {
            let share = keyed(&stretch.share, seconds as f32)?;
            let along = stretch.along;
            Some(Failing { along, share })
        })
        .collect()
    }

    /// Of her furnaces' light, over what the match gives them.
    pub fn fires(&self, seconds: f64) -> f32 {
        let keys = self.fires.as_ref();
        keys.and_then(|keys| keyed(keys, seconds as f32))
            .unwrap_or(1.0)
    }

    /// `brightness` in stops, the player's.
    pub fn exposure(&self, brightness: f32) -> Option<Exposure> {
        self.ev.map(|ev| Exposure::Fixed {
            ev100: ev - brightness,
        })
    }

    pub fn graded(&self) -> Option<Grade> {
        self.grade.map(|cdl| Grade {
            slope: cdl.slope.into(),
            offset: cdl.offset.into(),
            power: cdl.power.into(),
            saturation: cdl.saturation,
        })
    }

    /// `dt` the seconds a frame stands for.
    pub fn glass(&self, seconds: f64, camera: &Camera, on: On, set: &Set, dt: f32) -> PostFx {
        let lens = self.stop.and_then(|stop| {
            let metres = self.focused(seconds, camera, on, set)?;
            let squeeze = self.squeeze.unwrap_or(1.0);
            Some(Lens::of_stop(metres, stop, camera.fov_y, squeeze))
        });
        let plain = PostFx::default();
        let shutter = self.shutter.unwrap_or(SHUTTER);
        PostFx {
            lens,
            motion_blur: (1.0 / (shutter * dt.max(1e-3))).min(MOST_STREAKED),
            grain: self.grain.unwrap_or(plain.grain),
            sharpen: 0.0,
        }
    }

    /// Metres before the eye that are sharp.
    fn focused(&self, seconds: f64, camera: &Camera, on: On, set: &Set) -> Option<f32> {
        let away = |sharp: Sharp| {
            let at = match sharp {
                Sharp::Metres(metres) => return Some(metres),
                Sharp::Point(point) => placed(on, point, set.her),
                Sharp::Seat { seat } => (set.seat)(seat)?,
            };
            Some((at - camera.position).dot(camera.forward()).max(0.1))
        };
        let pulls = self.focus.as_ref()?;
        let mut near = 1.0 / away(pulls.first()?.on)?;
        // Between two focuses by the inverse of their metres, as a lens's ring turns.
        for pull in &pulls[1..] {
            let share = ((seconds - pull.at) / pull.over.max(1e-3)).clamp(0.0, 1.0) as f32;
            if let Some(metres) = away(pull.on) {
                near += (1.0 / metres - near) * share * share * (3.0 - 2.0 * share);
            }
        }
        Some(1.0 / near)
    }
}

/// How an eye held by hand strays `seconds` in: metres along its right and up, then radians.
pub fn strays(seconds: f64, by: f32) -> (Vec2, Vec3) {
    if by <= 0.0 {
        return (Vec2::ZERO, Vec3::ZERO);
    }
    let t = seconds as f32;
    // A slow lean, a breath, and the hands' own small tremor.
    let way = |line: f32| {
        wander(t * 0.35, line) + 0.45 * wander(t * 0.95, line + 7.0) + 0.12 * wander(t * 3.4, line)
    };
    let turned = Vec3::new(way(1.0), way(2.0) * 0.8, way(3.0) * 0.5) * by.to_radians();
    (Vec2::new(way(4.0), way(5.0)) * by * 0.03, turned)
}

/// A fire's, 0 to 1.
pub fn flicker(seconds: f64) -> f32 {
    let t = seconds as f32;
    (0.5 + 0.35 * wander(t * 5.0, 11.0) + 0.3 * wander(t * 13.0, 12.0)).clamp(0.0, 1.0)
}

/// Smooth noise along a line of its own, -1 to 1.
pub fn wander(t: f32, line: f32) -> f32 {
    let cell = t.floor();
    let slope = |cell: f32| {
        let x = (cell * 127.1 + line * 311.7).sin() * 43_758.547;
        (x - x.floor()) * 2.0 - 1.0
    };
    let (a, b) = (t - cell, t - cell - 1.0);
    let ease = a * a * a * (a * (a * 6.0 - 15.0) + 10.0);
    let (from, to) = (slope(cell) * a, slope(cell + 1.0) * b);
    (from + (to - from) * ease) * 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looks(text: &str) -> Looks {
        serde_json::from_str(text).expect("looks")
    }

    fn set<'a>(seat: &'a dyn Fn(usize) -> Option<Vec3>) -> Set<'a> {
        Set {
            her: Mat4::IDENTITY,
            boat: None,
            seat,
            sea: &|_| 0.0,
            felt: 1.0,
        }
    }

    #[test]
    fn a_shots_own_looks_stand_over_the_films() {
        let film = looks(r#"{"ev": -2.0, "stars": 2.0, "stop": 2.8}"#);
        let shot = looks(r#"{"ev": 1.0}"#).over(&film);
        assert_eq!(
            (shot.ev, shot.stars, shot.stop),
            (Some(1.0), Some(2.0), Some(2.8))
        );
        let mut light = Lighting::default();
        shot.light(&mut light, On::Sea, Mat4::IDENTITY);
        assert_eq!((light.stars, light.key, light.aurora), (2.0, None, None));
        assert_eq!(shot.exposure(0.5), Some(Exposure::Fixed { ev100: 0.5 }));
        looks(r#"{"aurora": [0.7, 90]}"#).light(&mut light, On::Sea, Mat4::IDENTITY);
        let aurora = light.aurora.expect("told");
        assert!(aurora.toward.distance(Vec3::Z) < 1e-6 && aurora.light == 0.7);
        assert_eq!(light.fill, Vec3::ZERO, "none unless told");
        let filled = looks(r#"{"fill": {"lux": 0.02, "kelvin": 6500}}"#);
        filled.light(&mut light, On::Sea, Mat4::IDENTITY);
        assert!((light.fill.max_element() - 0.02).abs() < 1e-4);
    }

    #[test]
    fn a_soft_light_stays_by_the_eye() {
        let film = looks(r#"{"soft": {"lux": 0.4, "kelvin": 6500, "from": [1, 0, 0]}}"#);
        let eye = Camera::look_at(Vec3::ZERO, Vec3::X);
        let soft = film.soft(&eye).expect("told");
        assert!(
            soft.toward.distance(Vec3::Z) < 1e-5,
            "+z is right of +x: {}",
            soft.toward
        );
        assert!((soft.color.max_element() - 0.4).abs() < 1e-3 && soft.round == round());
        assert_eq!(looks("{}").soft(&eye), None);
    }

    #[test]
    fn a_key_on_her_leans_with_her() {
        let key = looks(r#"{"key": {"from": [0, 1, 0], "lux": 2.0, "kelvin": 6500}}"#);
        let heeled = Mat4::from_rotation_x(0.5) * Mat4::from_translation(Vec3::X * 40.0);
        let mut light = Lighting::default();
        key.light(&mut light, On::Her, heeled);
        let toward = light.key.expect("a key").toward;
        assert!(
            toward.distance(heeled.transform_vector3(Vec3::Y)) < 1e-6,
            "{toward}"
        );
        assert!((light.key.unwrap().color.max_element() - 2.0).abs() < 1e-3);
    }

    #[test]
    fn her_lamps_fail_as_their_keys_say() {
        let failing = looks(r#"{"mains": [[1.0, 1.0], [2.0, 0.0], [2.1, 0.6]]}"#);
        for (seconds, share) in [(0.0, 1.0), (1.5, 0.5), (9.0, 0.6)] {
            let lit = failing.mains(seconds).expect("told");
            assert!((lit - share).abs() < 1e-6, "{lit} at {seconds}");
        }
        assert_eq!(Looks::default().mains(3.0), None);
        let drowned = looks(r#"{"fires": [[1.0, 1.0], [2.0, 0.0]]}"#);
        assert_eq!((drowned.fires(0.0), drowned.fires(9.0)), (1.0, 0.0));
        assert_eq!(Looks::default().fires(3.0), 1.0, "as the match has them");
    }

    #[test]
    fn a_stretch_of_her_lamps_fails_as_its_own_keys_say() {
        let told = r#"{"failing": [{"along": [60, 70], "share": [[1.0, 1.0], [2.0, 0.0]]}]}"#;
        let along = [60.0, 70.0];
        for (seconds, share) in [(0.0, 1.0), (1.5, 0.5), (9.0, 0.0)] {
            let left = looks(told).failing(seconds);
            assert_eq!(left, [Failing { along, share }], "at {seconds}");
        }
        assert_eq!(Looks::default().failing(3.0), []);
    }

    #[test]
    fn a_focus_is_pulled_from_a_seat_to_a_point() {
        let pulled = looks(
            r#"{"stop": 2.0, "focus": [{"on": {"seat": 4}}, {"at": 1.0, "on": [90, 0, 0]}]}"#,
        );
        let camera = Camera::look_at(Vec3::ZERO, Vec3::X);
        let nobody = |seat: usize| (seat == 4).then_some(Vec3::new(3.0, 0.4, 0.0));
        let focus = |seconds| {
            let fx = pulled.glass(seconds, &camera, On::Sea, &set(&nobody), 1.0 / 30.0);
            fx.lens.expect("a lens").focus
        };
        assert!((focus(0.5) - 3.0).abs() < 1e-3);
        assert!((3.5..80.0).contains(&focus(1.5)));
        assert!((focus(2.0) - 90.0).abs() < 1e-2);
        assert_eq!(
            Looks::default()
                .glass(0.0, &camera, On::Sea, &set(&nobody), 1.0)
                .lens,
            None
        );
    }

    #[test]
    fn a_hand_strays_a_little_and_never_jumps() {
        let mut was = strays(0.0, 1.0);
        let mut most = 0.0f32;
        for frame in 1..1200 {
            let now = strays(f64::from(frame) / 60.0, 1.0);
            assert!((now.1 - was.1).length().to_degrees() < 0.12, "at {frame}");
            most = most.max(now.1.length().to_degrees());
            was = now;
        }
        assert!((0.3..2.5).contains(&most), "{most}");
        assert_eq!(strays(3.0, 0.0), (Vec2::ZERO, Vec3::ZERO));
    }
}
