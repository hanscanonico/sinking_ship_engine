//! A boat of the film's (ADR 0369): what `rides` it heaves, rolls and is let down with it.

use super::reel::On;
use glam::{Mat4, Quat, Vec2, Vec3};
use serde::Deserialize;
use std::f32::consts::TAU;

/// Boats a shot may have.
pub const MOST: usize = 4;
/// Seconds of its heave, its roll and its pitch.
const PERIODS: [f32; 3] = [4.3, 3.1, 5.2];
const PITCHES: f32 = 0.35;
/// Seconds from one crest of a swell to the next, and those it dies away in.
const WAVE: f32 = 3.2;
const DIES: f32 = 4.5;
/// Seconds its first crest is in lifting it.
const LIFTS: f32 = 0.7;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boat {
    /// Its middle where it floats, in the shot's space; told `afloat`, in the sea's.
    pub at: [f32; 3],
    /// Degrees its bow looks, from hers toward starboard.
    pub faces: f32,
    /// Seconds it lies still before it goes (m/s), and gathers more (m/s²).
    #[serde(default)]
    pub lies: f64,
    #[serde(default)]
    pub goes: [f32; 3],
    #[serde(default)]
    pub gathers: [f32; 3],
    /// Metres it heaves and degrees it rolls, always.
    #[serde(default)]
    pub rocks: [f32; 2],
    /// Swells that come to it: the second, the metres and the degrees of each.
    #[serde(default)]
    pub swells: Vec<[f32; 3]>,
    /// Metres across it: it rides the sea's own face and leans as that does; none keeps level.
    #[serde(default)]
    pub afloat: Option<f32>,
}

impl Boat {
    /// `sea`: the height of the sea's face in the world.
    pub fn place(&self, (on, her): (On, Mat4), seconds: f64, sea: &dyn Fn(Vec2) -> f32) -> Mat4 {
        let now = seconds as f32;
        // No two of them keep time.
        let own = self.at[0] * 0.13 + self.at[2] * 0.07;
        let wave = |period: f32, by: f32| (TAU * (now / period + own + by)).sin();
        let [heaves, rolls] = self.rocks;
        let mut up = heaves * wave(PERIODS[0], 0.0);
        let mut roll = rolls * wave(PERIODS[1], 0.3);
        let pitch = rolls * PITCHES * wave(PERIODS[2], 0.6);
        for &[from, metres, degrees] in &self.swells {
            let gone = now - from;
            if gone > 0.0 {
                let left = (gone / LIFTS).min(1.0) * (-gone / DIES).exp();
                up += metres * left * (TAU * gone / WAVE).sin();
                roll += degrees * left * (TAU * (gone / WAVE + 0.2)).sin();
            }
        }
        let since = (seconds - self.lies).max(0.0) as f32;
        let gone = (Vec3::from(self.goes) + Vec3::from(self.gathers) * (0.5 * since)) * since;
        let mut turn = Quat::from_rotation_y(-self.faces.to_radians())
            * Quat::from_rotation_z(pitch.to_radians())
            * Quat::from_rotation_x(roll.to_radians());
        let mut at = Vec3::from(self.at) + gone + Vec3::Y * up;
        if let Some(across) = self.afloat {
            let under = |x: f32, z: f32| sea(Vec2::new(at.x + x * across, at.z + z * across));
            let [along, aside] = [
                under(0.5, 0.0) - under(-0.5, 0.0),
                under(0.0, 0.5) - under(0.0, -0.5),
            ];
            let face = Vec3::new(-along, across, -aside).normalize_or(Vec3::Y);
            turn = Quat::from_rotation_arc(Vec3::Y, face) * turn;
            at.y += under(0.0, 0.0);
        }
        let place = Mat4::from_rotation_translation(turn, at);
        match on {
            On::Her if self.afloat.is_none() => her * place,
            _ => place,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boat(more: &str) -> Boat {
        let text = format!(r#"{{"at": [10, 0, 4], "faces": 90{more}}}"#);
        serde_json::from_str(&text).expect("a boat")
    }

    fn seen(boat: &Boat, seconds: f64) -> Mat4 {
        boat.place((On::Sea, Mat4::IDENTITY), seconds, &|_| 9.0)
    }

    #[test]
    fn what_is_told_afloat_lies_on_the_seas_face_and_leans_with_it() {
        let slope = |at: Vec2| 0.5 + 0.2 * at.x;
        let place = boat(r#", "afloat": 0.1"#).place((On::Sea, Mat4::IDENTITY), 1.0, &slope);
        assert!((place.w_axis.y - 2.5).abs() < 1e-5, "{}", place.w_axis);
        let up = place.transform_vector3(Vec3::Y);
        assert!(
            up.distance(Vec3::new(-0.2, 1.0, 0.0).normalize()) < 1e-4,
            "{up}"
        );
    }

    #[test]
    fn what_is_told_afloat_keeps_to_the_sea_in_a_shot_told_on_her() {
        let her = Mat4::from_rotation_z(-1.0);
        let on = |more: &str| boat(more).place((On::Her, her), 1.0, &|_| 0.5).w_axis;
        assert_eq!(
            on(r#", "afloat": 0.1"#),
            glam::Vec4::new(10.0, 0.5, 4.0, 1.0)
        );
        assert!(on("").y < -8.0, "{}", on(""));
    }

    #[test]
    fn its_bow_looks_as_a_person_told_the_same_does_and_it_lies_still_untold() {
        let place = seen(&boat(""), 3.7);
        let bow = place.transform_vector3(Vec3::X);
        assert!(bow.distance(Vec3::Z) < 1e-5, "{bow}");
        assert!(
            place
                .transform_point3(Vec3::ZERO)
                .distance(Vec3::new(10.0, 0.0, 4.0))
                < 1e-6
        );
    }

    #[test]
    fn it_is_let_down_from_when_it_is_told_gathering_way() {
        let boat = boat(r#", "lies": 1, "gathers": [0, -0.5, 0]"#);
        let height = |seconds: f64| seen(&boat, seconds).transform_point3(Vec3::ZERO).y;
        assert_eq!((height(0.0), height(1.0)), (0.0, 0.0));
        assert!((height(3.0) + 1.0).abs() < 1e-6, "{}", height(3.0));
    }

    #[test]
    fn a_swell_lifts_it_when_it_comes_and_dies_away() {
        let boat = boat(r#", "swells": [[2, 0.5, 6]]"#);
        let most = |from: f64| {
            let heights = (0..40).map(|k| {
                let place = seen(&boat, from + f64::from(k) * 0.1);
                place.transform_point3(Vec3::ZERO).y.abs()
            });
            heights.fold(0.0, f32::max)
        };
        assert_eq!(seen(&boat, 1.9), seen(&boat, 0.0));
        assert!((0.25..0.5).contains(&most(2.0)), "{}", most(2.0));
        assert!(most(20.0) < 0.02, "{}", most(20.0));
    }
}
