//! A modelled iceberg painted as the carved ones are (ADR 0369): its creases blue, its edges pale.

use crate::paints::textures_dir;
use drawing::ice_carving::CARRIER;
use glam::Vec3;
use shoal_asset::bake::{self, BakeOptions, BakedTexture, ImageSource, TexRole};
use shoal_asset::AssetError;
use shoal_jobs::Task;
use shoal_render::{Ice, MaterialDesc, Renderer, TextureHandle, Vertex};
use std::collections::HashMap;

/// Metres across its pictures, `ACROSS` of tools/break_ice.py.
const TILE: f32 = 6.0;

/// Rounds its skin is smoothed by, for its fine edges and for its gullies.
const ROUNDS: [usize; 2] = [2, 14];
/// Metres out of the smoothed skin that is a whole edge.
const STANDS_OUT: [f32; 2] = [0.07, 0.42];
const SHARES: [f32; 2] = [0.55, 0.8];

/// How much of a crease is painted: a whole one is a blot of ink wherever only the sky lights it.
const DEEPEST: f32 = 0.42;

/// Rounds the way its skin looks is smoothed by, and the least of a way that shows its side at all.
const LOOKS_ROUNDS: usize = 3;
const LEAST_SEEN: f32 = 0.3;

/// Its corners by where they are, whatever their normals and uvs.
struct Skin {
    places: Vec<Vec3>,
    /// Of each corner.
    of: Vec<usize>,
    faces: Vec<[usize; 3]>,
}

impl Skin {
    fn of(vertices: &[Vertex], indices: &[u32]) -> Skin {
        let mut known = HashMap::new();
        let mut places = Vec::new();
        let of = vertices.iter().map(|vertex| {
            let at = Vec3::from(vertex.pos);
            let key = (at * 1000.0).round().as_ivec3();
            *known.entry(key).or_insert_with(|| {
                places.push(at);
                places.len() - 1
            })
        });
        let of: Vec<usize> = of.collect();
        let faces = indices.as_chunks::<3>().0.iter();
        let faces = faces.map(|face| face.map(|corner| of[corner as usize]));
        Skin {
            faces: faces.collect(),
            places,
            of,
        }
    }

    /// Each drawn toward those beside it, so many times.
    fn smooth(&self, values: &mut [Vec3], rounds: usize) {
        for _ in 0..rounds {
            let mut sums = vec![(Vec3::ZERO, 0.0_f32); values.len()];
            for face in &self.faces {
                for corner in 0..3 {
                    let (sum, count) = &mut sums[face[corner]];
                    *sum += values[face[(corner + 1) % 3]] + values[face[(corner + 2) % 3]];
                    *count += 2.0;
                }
            }
            for (value, (sum, count)) in values.iter_mut().zip(sums) {
                if count > 0.0 {
                    *value = value.lerp(sum / count, 0.7);
                }
            }
        }
    }

    /// -1 in its deepest creases to 1 on its sharpest edges, a place each.
    fn curves(&self, vertices: &[Vertex]) -> Vec<f32> {
        let mut outward = vec![Vec3::ZERO; self.places.len()];
        for (vertex, &place) in vertices.iter().zip(&self.of) {
            outward[place] += Vec3::from(vertex.normal);
        }
        let mut found = vec![0.0_f32; self.places.len()];
        let mut smooth = self.places.clone();
        let mut done = 0;
        for ((rounds, out), share) in ROUNDS.into_iter().zip(STANDS_OUT).zip(SHARES) {
            self.smooth(&mut smooth, rounds - done);
            done = rounds;
            for (index, curve) in found.iter_mut().enumerate() {
                let stands = outward[index]
                    .normalize_or_zero()
                    .dot(self.places[index] - smooth[index]);
                *curve += share * (stands / out).clamp(-1.0, 1.0);
            }
        }
        found.iter().map(|curve| curve.clamp(-1.0, 1.0)).collect()
    }

    /// How much each place shows of what is laid on it from her length, from over it and across.
    fn seen_from(&self) -> Vec<Vec3> {
        let mut looks = vec![Vec3::ZERO; self.places.len()];
        for face in &self.faces {
            let [a, b, c] = face.map(|place| self.places[place]);
            for &place in face {
                looks[place] += (b - a).cross(c - a);
            }
        }
        for look in &mut looks {
            *look = look.normalize_or_zero();
        }
        self.smooth(&mut looks, LOOKS_ROUNDS);
        let seen = |look: Vec3| (look.normalize_or_zero().abs() - LEAST_SEEN).max(Vec3::ZERO);
        looks.iter().map(|&look| seen(look).powf(3.0)).collect()
    }
}

/// The two sides three corners show most of, the most first.
fn two_sides(seen: [Vec3; 3]) -> [usize; 2] {
    let all: Vec3 = seen.into_iter().sum();
    let mut sides = [0, 1, 2];
    sides.sort_by(|&a, &b| all[b].total_cmp(&all[a]));
    [sides[0], sides[1]]
}

/// A corner with its picture laid from one side, and where the other's is and its share.
fn laid(vertex: &Vertex, [own, other]: [usize; 2], seen: Vec3, curve: f32) -> Vertex {
    let (at, normal) = (Vec3::from(vertex.pos), Vec3::from(vertex.normal));
    let (uv, third, right, up) = match own {
        0 => ([at.z, -at.y], at.x, Vec3::Z, Vec3::Y),
        1 => ([at.x, at.z], -at.y, Vec3::X, Vec3::NEG_Z),
        _ => ([at.x, -at.y], at.z, Vec3::X, Vec3::Y),
    };
    // Of ice.wgsl's `other_side`: the third and v, the third and u, u and the third, v and the third.
    let lies = match [own, other] {
        [0, 2] | [2, 0] => 1.0,
        [0, 1] => 2.0,
        [1, 0] => 4.0,
        _ => 3.0,
    };
    let along = (right - normal * normal.dot(right)).normalize_or(normal.any_orthonormal_vector());
    let carrier = CARRIER + curve + Ice::SIDES * lies;
    let share = seen[other] / (seen[own] + seen[other]).max(1e-6);
    Vertex {
        tangent: along
            .extend(carrier.copysign(normal.cross(along).dot(up)))
            .into(),
        uv,
        uv1: Vertex::uv1_from([third / Ice::ACROSS + 0.5, share]),
        ..*vertex
    }
}

/// Its corners as the ice's paint reads them: the crease or edge each lies on, its two pictures.
pub fn creased(vertices: &[Vertex], indices: &[u32]) -> (Vec<Vertex>, Vec<u32>) {
    let skin = Skin::of(vertices, indices);
    let (curves, seen) = (skin.curves(vertices), skin.seen_from());
    let (mut known, mut made) = (HashMap::new(), Vec::new());
    let faces = indices.as_chunks::<3>().0.iter().zip(&skin.faces);
    let order = faces.flat_map(|(face, places)| {
        let sides = two_sides(places.map(|place| seen[place]));
        let corners = face.iter().zip(places).map(|(&corner, &place)| {
            *known.entry((corner, sides)).or_insert_with(|| {
                let vertex = &vertices[corner as usize];
                let curve = curves[place].max(-DEEPEST);
                made.push(laid(vertex, sides, seen[place], curve));
                made.len() as u32 - 1
            })
        });
        corners.collect::<Vec<u32>>()
    });
    let order = order.collect();
    (made, order)
}

/// Its colour, normals, and how open it lies and how rough (tools/break_ice.py), of broken ice.
pub fn pictures() -> Result<Vec<BakedTexture>, AssetError> {
    let dir = textures_dir().join("broken_ice");
    let of = [
        ("base_color.png", TexRole::BaseColor),
        ("normal.png", TexRole::Normal),
        ("orm.png", TexRole::Orm),
    ];
    let of = of.map(|(name, role)| ImageSource::new(dir.join(name), role));
    bake::load_or_bake_images(&of, &bake::default_cache_dir(), BakeOptions::default())
}

/// Its pictures, read off the frame.
#[derive(Default)]
pub struct Broken {
    coming: Option<Task<Result<Vec<BakedTexture>, AssetError>>>,
    on: Vec<TextureHandle>,
}

impl Broken {
    pub fn read(&mut self) {
        if self.coming.is_none() && self.on.is_empty() {
            self.coming = Some(Task::spawn("the ice's pictures", pictures));
        }
    }

    pub fn is_coming(&self) -> bool {
        self.coming.as_ref().is_some_and(|coming| !coming.is_done())
    }

    /// The paint of ice close to; waits for its pictures where they are not read yet.
    pub fn over(&mut self, r: &mut Renderer, look: MaterialDesc, finer: f32) -> MaterialDesc {
        self.read();
        if let Some(coming) = self.coming.take() {
            match coming.wait() {
                Ok(Ok(read)) => {
                    self.on = read.iter().map(|t| bake::upload_texture(t, r)).collect();
                }
                Ok(Err(why)) => log::error!("the ice's pictures: {why}"),
                Err(why) => log::error!("the ice's pictures: {why}"),
            }
        }
        let on = |index: usize| self.on.get(index).copied();
        MaterialDesc {
            base_color_tex: on(0),
            normal_tex: on(1),
            orm_tex: on(2),
            normal_scale: 1.0,
            uv_scale: [finer / TILE, finer / TILE],
            ice: look.ice.map(|ice| Ice {
                relief: 0.4,
                glaze: 0.35,
                // A whole berg's: more, and its shaded side is spotted by how thick it is there.
                through: 0.22,
                ..ice
            }),
            ..look
        }
    }

    pub fn free(self, r: &mut Renderer) {
        for picture in self.on {
            r.remove_texture(picture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn corner(pos: [f32; 3], normal: [f32; 3]) -> Vertex {
        Vertex {
            pos,
            normal,
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: [0.0; 2],
            uv1: [0; 2],
        }
    }

    /// A sheet of ice with a ridge along its middle, or a gully.
    fn sheet(high: f32) -> (Vec<Vertex>, Vec<u32>) {
        let mut vertices = Vec::new();
        for z in 0..21 {
            for x in 0..21 {
                let up = high * (1.0 - (x as f32 - 10.0).abs()).max(0.0);
                vertices.push(corner(
                    [x as f32 * 0.4, up, z as f32 * 0.4],
                    [0.0, 1.0, 0.0],
                ));
            }
        }
        let mut indices = Vec::new();
        for z in 0..20_u32 {
            for x in 0..20_u32 {
                let a = z * 21 + x;
                indices.extend([a, a + 21, a + 1, a + 1, a + 21, a + 22]);
            }
        }
        (vertices, indices)
    }

    #[test]
    fn a_ridge_is_an_edge_a_gully_a_crease_and_a_flat_neither() {
        let (ridge, order) = sheet(0.6);
        let curves = Skin::of(&ridge, &order).curves(&ridge);
        let middle = 10 * 21 + 10;
        assert!(curves[middle] > 0.6, "{}", curves[middle]);
        assert!(curves[10 * 21 + 3].abs() < 0.1, "{}", curves[10 * 21 + 3]);
        let (gully, order) = sheet(-0.6);
        assert!(Skin::of(&gully, &order).curves(&gully)[middle] < -0.6);
        let (made, _) = creased(&ridge, &order);
        let peak = made.iter().find(|made| made.pos == ridge[middle].pos);
        let carried = peak.expect("kept").tangent[3].abs() % Ice::SIDES;
        assert!((carried - CARRIER - curves[middle]).abs() < 1e-5);
    }

    /// The uv of the other side's picture, as ice.wgsl's `other_side` finds it, and its share.
    fn other(made: &Vertex) -> ([f32; 2], f32) {
        let [along, share] = made.uv1_f32();
        let ([u, v], third) = (made.uv, (along - 0.5) * Ice::ACROSS);
        let uv = match (made.tangent[3].abs() / Ice::SIDES) as u32 {
            1 => [third, v],
            2 => [third, u],
            3 => [u, third],
            4 => [v, third],
            lies => panic!("no way {lies}"),
        };
        (uv, share)
    }

    #[test]
    fn where_two_sides_meet_both_show_the_same_two_pictures_as_much() {
        for (own, next) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
            let mut normal = Vec3::ZERO;
            (normal[own], normal[next]) = (0.8, -0.6);
            let mut seen = Vec3::ZERO;
            (seen[own], seen[next]) = (0.3, 0.1);
            let vertex = corner([3.0, -7.0, 11.0], normal.into());
            let mine = laid(&vertex, [own, next], seen, 0.4);
            let its = laid(&vertex, [next, own], seen, 0.4);
            for (one, two) in [(&mine, &its), (&its, &mine)] {
                let (uv, share) = other(one);
                assert!(
                    Vec2::from(uv).distance(two.uv.into()) < 2e-3,
                    "{own} {next}"
                );
                assert!((share + other(two).1 - 1.0).abs() < 1e-4);
            }
            assert!((other(&mine).1 - 0.25).abs() < 1e-4);
            let [x, y, z, _] = mine.tangent;
            assert!(Vec3::new(x, y, z).dot(normal).abs() < 1e-5);
        }
    }

    #[test]
    fn a_sheet_laid_anew_keeps_its_faces() {
        let (ridge, order) = sheet(0.6);
        let (made, anew) = creased(&ridge, &order);
        assert_eq!(anew.len(), order.len());
        for (&was, &is) in order.iter().zip(&anew) {
            assert_eq!(ridge[was as usize].pos, made[is as usize].pos);
        }
    }
}
