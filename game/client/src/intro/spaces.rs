//! Where a shot's things are told: at sea, on her, on a piece of her or in a boat.

use glam::{Mat4, Vec2, Vec3};
use serde::Deserialize;

/// Boats a shot may have.
pub const MOST_BOATS: usize = 4;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum On {
    /// The sea's face under where she floats, her bow along +x as she is struck.
    #[default]
    Sea,
    /// Her own space, going down with her.
    Her,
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
    pub boats: [Mat4; MOST_BOATS],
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
