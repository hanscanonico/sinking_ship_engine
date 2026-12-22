//! A straining side's own skin, copied off her wall so it can be bowed out of it (ADR 0322).

use crate::burst_look::BurstLook;
use crate::maths::{lerp, unit};
use crate::mesh_builder::{DrawVertex, MeshBuilder};
use glam::{Vec2, Vec3};

/// Metres across a patch of it.
const PATCH: f32 = 0.05;
/// How far it bows, by what it opens: along her, and across.
pub(crate) const REACH: Vec2 = Vec2::new(1.55, 2.0);
/// Metres of it copied before its face and behind it: beams stand proud, planks lie behind.
const PROUD: f32 = 0.22;
const BEHIND: f32 = 0.2;
/// Metres it stands over what it copies, or the two flicker.
const OVER: f32 = 0.0015;
/// Metres one patch stands before the next that its edge is seen by.
const STEPS: f32 = 0.004;
/// How far what tore out of it reaches, by what it opens, and how ragged that edge is.
const TORN: f32 = 1.06;
const RAGGED: f32 = 0.2;
const TEETH: usize = 26;

/// A corner of it: as it lies on her wall, and how it is lifted.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corner {
    lies: DrawVertex,
    /// The share of the bow it stands out by, and how that falls away, a metre along and across.
    lift: f32,
    falls: Vec2,
}

/// In her ship space.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skin {
    /// Which burst it is of.
    pub name: String,
    pub sheets: Vec<Sheet>,
    toward: Vec3,
    along: Vec3,
    over: Vec3,
}

/// All of it in one paint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub paint: usize,
    corners: Vec<Corner>,
    /// Its triangles as it strains, and with what tore out of it gone.
    pub whole: Vec<u32>,
    pub torn: Vec<u32>,
}

struct Patch {
    paint: usize,
    /// Metres before the face, at its middle.
    before: f32,
    corners: [DrawVertex; 4],
}

impl Patch {
    /// `share` of the way along its first side and its last.
    fn at(&self, share: Vec2) -> DrawVertex {
        let [from, one, _, other] = &self.corners;
        let mixed = |of: fn(&DrawVertex) -> Vec3| {
            of(from) + (of(one) - of(from)) * share.x + (of(other) - of(from)) * share.y
        };
        let uv = mixed(|corner| Vec2::from(corner.uv).extend(0.0));
        DrawVertex {
            pos: mixed(|corner| corner.pos.into()).into(),
            uv: uv.truncate().into(),
            ..*from
        }
    }
}

impl Skin {
    /// None where no wall is drawn.
    pub fn of(built: &MeshBuilder, look: &BurstLook) -> Option<Skin> {
        let (along, over) = look.across();
        let half = look.half * REACH;
        let reach = along.abs() * half.x + over.abs() * half.y + look.toward.abs() * PROUD;
        let inside = built.indoor.as_deref().filter(|_| look.inside);
        let faces: Vec<(usize, [DrawVertex; 3])> = inside
            .unwrap_or(built)
            .near(look.at - reach, look.at + reach)
            .into_iter()
            .filter(|(_, face)| normal_of(face).dot(look.toward) > 0.3)
            .collect();

        let count = (half * 2.0 / PATCH).ceil().max(Vec2::ONE);
        let size = half * 2.0 / count;
        let (wide, tall) = (count.x as usize, count.y as usize);
        let place = |column: usize, row: usize| Vec2::new(column as f32, row as f32) * size - half;
        let on = |at: Vec2| look.at + along * at.x + over * at.y;
        let patch = |column: usize, row: usize| {
            let middle = place(column, row) + size * 0.5;
            if lifted(middle / half).0 <= 0.0 {
                return None;
            }
            let hit = faces
                .iter()
                .filter_map(|(paint, face)| {
                    let before = struck(face, on(middle), look.toward)?;
                    (-BEHIND..=PROUD)
                        .contains(&before)
                        .then_some((*paint, face, before))
                })
                .max_by(|a, b| a.2.total_cmp(&b.2))?;
            let (paint, face, before) = hit;
            let corners = [(0, 0), (1, 0), (1, 1), (0, 1)]
                .map(|(x, y)| laid(face, on(place(column + x, row + y)), look.toward));
            Some(Patch {
                paint,
                before,
                corners,
            })
        };
        let patches: Vec<Option<Patch>> = (0..wide * tall)
            .map(|index| patch(index % wide, index / wide))
            .collect();

        let mut skin = Skin {
            name: look.name.clone(),
            toward: look.toward,
            along,
            over,
            ..Skin::default()
        };
        let places = |index: usize| {
            let (column, row) = (index % wide, index / wide);
            [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(x, y)| place(column + x, row + y))
        };
        for (index, patch) in patches.iter().enumerate() {
            let Some(patch) = patch else { continue };
            let four = [0, 1, 2, 3].map(|k| (patch.corners[k], places(index)[k]));
            let torn = four.map(|(_, at)| out_of_the_hole(at, look.half));
            let moved = |k: usize| torn[k] != four[k].1;
            let taken = (0..4).filter(|&k| moved(k)).count();
            let whole = skin.four(patch.paint, four, half);
            let left = match taken {
                0 => Some(whole),
                4 => None,
                _ => {
                    let cut = torn.map(|at| (patch.at((at - four[0].1) / size), at));
                    Some(skin.four(patch.paint, cut, half))
                }
            };
            let sheet = skin.sheet(patch.paint);
            sheet.whole.extend(whole);
            sheet.torn.extend(left.into_iter().flatten());
            // Its edge, over a neighbour lying behind it.
            for (beside, [a, b], away) in [
                ((index % wide > 0).then(|| index - 1), [3, 0], -along),
                ((index % wide + 1 < wide).then(|| index + 1), [1, 2], along),
                (index.checked_sub(wide), [0, 1], -over),
                (
                    (index + wide < patches.len()).then(|| index + wide),
                    [2, 3],
                    over,
                ),
            ] {
                let Some(Some(beside)) = beside.map(|beside| &patches[beside]) else {
                    continue;
                };
                let deep = patch.before - beside.before;
                if deep > STEPS {
                    let edge = [(b, 0.0), (a, 0.0), (a, deep), (b, deep)].map(|(k, sunk)| {
                        let (mut vertex, at) = four[k];
                        vertex.pos = (Vec3::from(vertex.pos) - look.toward * sunk).into();
                        vertex.normal = away.into();
                        (vertex, at)
                    });
                    let faces = skin.four(patch.paint, edge, half);
                    let sheet = skin.sheet(patch.paint);
                    sheet.whole.extend(faces);
                    if !moved(a) && !moved(b) {
                        sheet.torn.extend(faces);
                    }
                }
            }
        }
        (!skin.sheets.is_empty()).then_some(skin)
    }

    fn sheet(&mut self, paint: usize) -> &mut Sheet {
        let at = self.sheets.iter().position(|sheet| sheet.paint == paint);
        let at = at.unwrap_or_else(|| {
            self.sheets.push(Sheet {
                paint,
                ..Sheet::default()
            });
            self.sheets.len() - 1
        });
        &mut self.sheets[at]
    }

    /// Four corners in order round, and the two triangles they make.
    fn four(&mut self, paint: usize, four: [(DrawVertex, Vec2); 4], half: Vec2) -> [u32; 6] {
        let sheet = self.sheet(paint);
        let first = sheet.corners.len() as u32;
        for (lies, at) in four {
            let (lift, falls) = lifted(at / half);
            sheet.corners.push(Corner {
                lies,
                lift,
                falls: falls / half,
            });
        }
        // Wound to face out of the wall, whichever way its corners go round.
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(four[k].0.pos));
        let out = (b - a).cross(c - a).dot(Vec3::from(four[0].0.normal)) >= 0.0;
        let faces = if out {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        faces.map(|corner| first + corner)
    }

    /// One of its sheets, the skin's middle standing `bow` metres out.
    pub fn bowed(&self, sheet: &Sheet, bow: f32) -> Vec<DrawVertex> {
        let lifted = |corner: &Corner| {
            let mut vertex = corner.lies;
            let at = Vec3::from(vertex.pos) + self.toward * (OVER + bow * corner.lift);
            let normal = Vec3::from(vertex.normal);
            // Only a face looking out of the wall tilts as it is lifted.
            let faces = normal.dot(self.toward).max(0.0);
            let tilt = (self.along * corner.falls.x + self.over * corner.falls.y) * bow;
            vertex.pos = at.into();
            vertex.normal = (normal - tilt * faces).normalize_or(normal).into();
            vertex
        };
        sheet.corners.iter().map(lifted).collect()
    }
}

fn normal_of(face: &[DrawVertex; 3]) -> Vec3 {
    face.iter()
        .map(|corner| Vec3::from(corner.normal))
        .sum::<Vec3>()
        .normalize_or_zero()
}

/// 1 at its middle to none at 1 out, and how it changes there by `at`.
pub(crate) fn lifted(at: Vec2) -> (f32, Vec2) {
    let out = at.length_squared();
    if out >= 1.0 {
        return (0.0, Vec2::ZERO);
    }
    let left = 1.0 - out;
    (left * left, at * (-4.0 * left))
}

/// Straight out to the hole's ragged edge from anywhere in it; `at` itself past that.
fn out_of_the_hole(at: Vec2, half: Vec2) -> Vec2 {
    let by = at / half;
    let turn = (by.to_angle() / std::f32::consts::TAU).rem_euclid(1.0) * TEETH as f32;
    let tooth = |k: usize| unit(53, (k % TEETH) as i64) as f32 * 2.0 - 1.0;
    let from = (turn as usize).min(TEETH - 1);
    let ragged = lerp(tooth(from), tooth(from + 1), turn - from as f32);
    let edge = TORN + RAGGED * ragged;
    if by.length() >= edge {
        at
    } else {
        by.normalize_or(Vec2::X) * edge * half
    }
}

/// The shares of its corners a point over a face lies at, looked at along `toward`.
fn shares(face: &[DrawVertex; 3], at: Vec3, toward: Vec3) -> Option<Vec3> {
    let [a, b, c] = face.map(|corner| {
        let off = Vec3::from(corner.pos) - at;
        off - toward * off.dot(toward)
    });
    let whole = (b - a).cross(c - a).dot(toward);
    (whole.abs() > 1e-9).then(|| {
        Vec3::new(
            b.cross(c).dot(toward),
            c.cross(a).dot(toward),
            a.cross(b).dot(toward),
        ) / whole
    })
}

/// Metres before `at` the face is struck there; None beside it.
fn struck(face: &[DrawVertex; 3], at: Vec3, toward: Vec3) -> Option<f32> {
    let shares = shares(face, at, toward)?;
    (shares.min_element() >= -1e-4).then(|| {
        let [a, b, c] = face.map(|corner| (Vec3::from(corner.pos) - at).dot(toward));
        shares.dot(Vec3::new(a, b, c))
    })
}

/// The face carried on to over `at`, within its corners or past them.
fn laid(face: &[DrawVertex; 3], at: Vec3, toward: Vec3) -> DrawVertex {
    let shares = shares(face, at, toward).unwrap_or(Vec3::new(1.0, 0.0, 0.0));
    let [a, b, c] = face;
    let mixed =
        |of: fn(&DrawVertex) -> Vec3| of(a) * shares.x + of(b) * shares.y + of(c) * shares.z;
    let uv = mixed(|corner| Vec2::from(corner.uv).extend(0.0));
    DrawVertex {
        pos: mixed(|corner| corner.pos.into()).into(),
        normal: normal_of(face).into(),
        tangent: a.tangent,
        uv: uv.truncate().into(),
        uv1: [0, 0],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLANK: usize = 1;
    const BEAM: usize = 2;

    fn look() -> BurstLook {
        BurstLook {
            name: "burst_hold_p".into(),
            x: 0.0,
            at: Vec3::new(0.0, 1.0, -5.0),
            toward: Vec3::Z,
            half: Vec2::new(0.9, 0.35),
            low: Vec3::new(-10.0, 0.0, -5.0),
            high: Vec3::new(10.0, 6.0, 5.0),
            head: 4.0,
            warned: 100.0,
            bursts: 110.0,
            inside: false,
            floors: Vec::new(),
        }
    }

    /// Planks, a beam 6 cm proud of them up the middle.
    fn wall() -> MeshBuilder {
        let mut wall = MeshBuilder::new(3);
        wall.cuboid(
            PLANK,
            Vec3::new(-8.0, -2.0, -5.4),
            Vec3::new(8.0, 6.0, -5.0),
        );
        wall.cuboid(
            BEAM,
            Vec3::new(-0.1, -2.0, -5.0),
            Vec3::new(0.1, 6.0, -4.94),
        );
        wall
    }

    fn corners(skin: &Skin, bow: f32) -> Vec<DrawVertex> {
        let sheets = skin.sheets.iter();
        sheets.flat_map(|sheet| skin.bowed(sheet, bow)).collect()
    }

    #[test]
    fn it_lies_on_her_wall_in_her_wall_s_paints_until_it_bows() {
        let skin = Skin::of(&wall(), &look()).expect("a wall there");
        for corner in corners(&skin, 0.0) {
            let deep = corner.pos[2] + 5.0;
            assert!((-0.001..0.063).contains(&deep), "{deep}");
        }
        let mut paints: Vec<usize> = skin.sheets.iter().map(|sheet| sheet.paint).collect();
        paints.sort_unstable();
        assert_eq!(paints, [PLANK, BEAM]);
    }

    #[test]
    fn its_middle_stands_out_by_its_bow_and_its_edge_stays_on_the_wall() {
        let skin = Skin::of(&wall(), &look()).expect("a wall there");
        let (flat, out) = (corners(&skin, 0.0), corners(&skin, 0.2));
        let half = look().half * REACH;
        for (from, to) in flat.iter().zip(&out) {
            let rose = to.pos[2] - from.pos[2];
            let at = Vec2::new(from.pos[0], from.pos[1] - 1.0) / half;
            assert!((0.0..0.2001).contains(&rose));
            assert!(at.length() < 0.95 || rose < 0.01, "{at} {rose}");
            assert!(at.length() > 0.1 || rose > 0.19, "{at} {rose}");
            assert!((Vec3::from(to.normal).length() - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn it_faces_its_room_and_once_torn_has_a_hole_where_it_opened() {
        let skin = Skin::of(&wall(), &look()).expect("a wall there");
        let (mut whole, mut torn) = (0, 0);
        for sheet in &skin.sheets {
            let corners = skin.bowed(sheet, 0.0);
            let point = |at: u32| Vec3::from(corners[at as usize].pos);
            for face in sheet.whole.as_chunks::<3>().0 {
                let [a, b, c] = face.map(point);
                let faces = (b - a).cross(c - a).normalize_or_zero();
                let normal = Vec3::from(corners[face[0] as usize].normal);
                assert!(faces.dot(normal) > 0.99, "{faces} {normal}");
            }
            let holed = |faces: &[u32]| {
                let middles = faces.as_chunks::<3>().0.iter().map(|face| {
                    let points = face.iter().map(|&at| point(at));
                    points.sum::<Vec3>() / 3.0 - look().at
                });
                middles
                    .filter(|middle| (middle.truncate() / look().half).length() < 0.6)
                    .count()
            };
            whole += holed(&sheet.whole);
            torn += holed(&sheet.torn);
            assert!(!sheet.torn.is_empty(), "a rim is left");
        }
        assert!(whole > 100 && torn == 0, "{whole} {torn}");
    }

    #[test]
    fn no_wall_there_gives_no_skin() {
        let mut far = look();
        far.at.x = 60.0;
        assert_eq!(Skin::of(&wall(), &far), None);
    }
}
