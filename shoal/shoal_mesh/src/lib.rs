//! Meshes as plain data, with no GPU: the vertex layouts, CPU meshes and glTF material factors
//! that `shoal_asset` bakes and loads and `shoal_render` uploads and draws (it re-exports them).

use std::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};

/// What a vertex attribute holds, as the shaders read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttrFormat {
    Float32x2 = 1,
    Float32x3 = 2,
    Float32x4 = 3,
    Uint32x4 = 4,
    /// Two `u16`s read as 0 to 1 (65535 is 1).
    Unorm16x2 = 5,
}

/// One attribute of a vertex layout: its shader location, what it holds and its byte offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexAttr {
    pub location: u32,
    pub format: AttrFormat,
    pub offset: usize,
}

const fn attr(location: u32, format: AttrFormat, offset: usize) -> VertexAttr {
    VertexAttr {
        location,
        format,
        offset,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Default)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// xyz tangent, w handedness (glTF convention).
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
    /// Its place on a picture baked for the mesh (glTF's `TEXCOORD_1`), 65535 to 1: v down,
    /// (0, 0) the picture's top-left corner, which is where a mesh with none reads it.
    pub uv1: [u16; 2],
}

impl Vertex {
    /// The layout as the shaders read it (`shoal_render::VertexLayout` is held to it). `uv1` is
    /// location 6: a skinned vertex's joints and weights keep 4 and 5.
    pub const ATTRIBUTES: [VertexAttr; 5] = [
        attr(0, AttrFormat::Float32x3, offset_of!(Vertex, pos)),
        attr(1, AttrFormat::Float32x3, offset_of!(Vertex, normal)),
        attr(2, AttrFormat::Float32x4, offset_of!(Vertex, tangent)),
        attr(3, AttrFormat::Float32x2, offset_of!(Vertex, uv)),
        attr(6, AttrFormat::Unorm16x2, offset_of!(Vertex, uv1)),
    ];
    pub const SIZE: usize = size_of::<Vertex>();

    /// A second UV as `uv1` holds it: each of 0 to 1 onto 0 to 65535, kept within them (NaN 0).
    pub fn uv1_from(uv: [f32; 2]) -> [u16; 2] {
        uv.map(|c| (c.clamp(0.0, 1.0) * 65535.0).round() as u16)
    }

    /// `uv1` as the shaders read it, each of 0 to 1.
    pub fn uv1_f32(&self) -> [f32; 2] {
        self.uv1.map(|c| f32::from(c) / 65535.0)
    }
}

/// A vertex with four joint weights, for skinned meshes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Default)]
pub struct SkinnedVertex {
    pub base: Vertex,
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}

impl SkinnedVertex {
    /// [`Vertex::ATTRIBUTES`], then the joints and their weights.
    pub const ATTRIBUTES: [VertexAttr; 7] = {
        let [a, b, c, d, e] = Vertex::ATTRIBUTES;
        [
            a,
            b,
            c,
            d,
            e,
            attr(4, AttrFormat::Uint32x4, offset_of!(SkinnedVertex, joints)),
            attr(5, AttrFormat::Float32x4, offset_of!(SkinnedVertex, weights)),
        ]
    };
    pub const SIZE: usize = size_of::<SkinnedVertex>();
}

/// A glTF metallic-roughness material's factors and UV transform, without its textures: what
/// the asset cache keeps of a material (`shoal_render::MaterialDesc` is made from it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaterialFactors {
    pub base_color: Vec4,
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: Vec3,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    /// 0 = opaque; otherwise fragments with alpha below it are cut.
    pub alpha_cutoff: f32,
    pub uv_scale: [f32; 2],
    pub uv_offset: [f32; 2],
    pub casts_shadow: bool,
}

impl Default for MaterialFactors {
    fn default() -> Self {
        Self {
            base_color: Vec4::ONE,
            metallic: 0.0,
            roughness: 0.6,
            emissive: Vec3::ZERO,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            alpha_cutoff: 0.0,
            uv_scale: [1.0, 1.0],
            uv_offset: [0.0, 0.0],
            casts_shadow: true,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    /// Fill tangents from positions, normals and UVs (per-triangle accumulation, Gram-Schmidt).
    pub fn compute_tangents(&mut self) {
        let n = self.vertices.len();
        let mut tan = vec![Vec3::ZERO; n];
        let mut bit = vec![Vec3::ZERO; n];
        for t in self.indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let (pa, pb, pc) = (
                Vec3::from(self.vertices[a].pos),
                Vec3::from(self.vertices[b].pos),
                Vec3::from(self.vertices[c].pos),
            );
            let (ua, ub, uc) = (
                Vec2::from(self.vertices[a].uv),
                Vec2::from(self.vertices[b].uv),
                Vec2::from(self.vertices[c].uv),
            );
            let (e1, e2) = (pb - pa, pc - pa);
            let (d1, d2) = (ub - ua, uc - ua);
            let det = d1.x * d2.y - d2.x * d1.y;
            if det.abs() < 1e-12 {
                continue;
            }
            let r = 1.0 / det;
            let sdir = (e1 * d2.y - e2 * d1.y) * r;
            let tdir = (e2 * d1.x - e1 * d2.x) * r;
            for i in [a, b, c] {
                tan[i] += sdir;
                bit[i] += tdir;
            }
        }
        for (i, v) in self.vertices.iter_mut().enumerate() {
            let nrm = Vec3::from(v.normal);
            let mut t = tan[i] - nrm * nrm.dot(tan[i]);
            if t.length_squared() < 1e-12 {
                t = nrm.any_orthonormal_vector();
            }
            let t = t.normalize();
            let w = if nrm.cross(t).dot(bit[i]) < 0.0 {
                -1.0
            } else {
                1.0
            };
            v.tangent = Vec4::new(t.x, t.y, t.z, w).into();
        }
    }

    fn push(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        self.vertices.push(Vertex {
            pos: p.into(),
            normal: n.into(),
            tangent: [1.0, 0.0, 0.0, 1.0],
            uv: uv.into(),
            uv1: [0, 0],
        });
        (self.vertices.len() - 1) as u32
    }

    /// An axis-aligned box centred on the origin; UVs in metres so tiling textures keep scale.
    pub fn cuboid(size: Vec3) -> Self {
        let h = size * 0.5;
        let mut m = MeshData::default();
        let faces: [(Vec3, Vec3, Vec3); 6] = [
            (Vec3::X, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        ];
        for (n, u, v) in faces {
            let c = n * h;
            let (eu, ev) = ((u * h).abs().dot(Vec3::ONE), (v * h).abs().dot(Vec3::ONE));
            let base = m.vertices.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let p = c + u * eu * su + v * ev * sv;
                let uv = Vec2::new((su + 1.0) * eu, (1.0 - sv) * ev);
                m.push(p, n, uv);
            }
            m.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        m.compute_tangents();
        m
    }

    /// A UV sphere.
    pub fn sphere(radius: f32, rings: u32, segments: u32) -> Self {
        let mut m = MeshData::default();
        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let th = v * std::f32::consts::PI;
            for s in 0..=segments {
                let u = s as f32 / segments as f32;
                let ph = u * std::f32::consts::TAU;
                let n = Vec3::new(th.sin() * ph.cos(), th.cos(), -th.sin() * ph.sin());
                m.push(n * radius, n, Vec2::new(u * 2.0, v));
            }
        }
        let w = segments + 1;
        for r in 0..rings {
            for s in 0..segments {
                let a = r * w + s;
                let b = a + w;
                m.indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        m.compute_tangents();
        m
    }

    /// A flat square in XZ facing +Y, UVs in units of `uv_size` metres.
    pub fn plane(size: f32, uv_size: f32) -> Self {
        let mut m = MeshData::default();
        let h = size * 0.5;
        for (x, z) in [(-h, h), (h, h), (h, -h), (-h, -h)] {
            m.push(
                Vec3::new(x, 0.0, z),
                Vec3::Y,
                Vec2::new((x + h) / uv_size, (z + h) / uv_size),
            );
        }
        m.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
        m.compute_tangents();
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cube_faces_wind_outwards() {
        let m = MeshData::cuboid(Vec3::splat(2.0));
        for t in m.indices.as_chunks::<3>().0 {
            let p: Vec<Vec3> = t
                .iter()
                .map(|&i| Vec3::from(m.vertices[i as usize].pos))
                .collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize();
            let vn = Vec3::from(m.vertices[t[0] as usize].normal);
            assert!(n.dot(vn) > 0.99, "triangle winds against its normal");
        }
    }

    #[test]
    fn sphere_winds_outwards() {
        let m = MeshData::sphere(1.0, 8, 16);
        let mut ok = 0;
        for t in m.indices.as_chunks::<3>().0 {
            let p: Vec<Vec3> = t
                .iter()
                .map(|&i| Vec3::from(m.vertices[i as usize].pos))
                .collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            if n.length() < 1e-6 {
                continue;
            }
            assert!(n.normalize().dot((p[0] + p[1] + p[2]).normalize()) > 0.0);
            ok += 1;
        }
        assert!(ok > 100);
    }

    #[test]
    fn a_skinned_vertex_starts_as_a_vertex() {
        assert_eq!(SkinnedVertex::ATTRIBUTES[..5], Vertex::ATTRIBUTES);
        assert_eq!((Vertex::SIZE, SkinnedVertex::SIZE), (52, 84));
        assert_eq!(SkinnedVertex::ATTRIBUTES[5].offset, Vertex::SIZE);
    }

    /// The second UV sits after the first, at location 6; no two attributes share a location
    /// or overlap, and the skin's keep 4 and 5.
    #[test]
    fn the_second_uv_is_location_six_after_the_first() {
        let uv1 = Vertex::ATTRIBUTES[4];
        assert_eq!((uv1.location, uv1.format), (6, AttrFormat::Unorm16x2));
        assert_eq!(uv1.offset, 48);
        let skinned = SkinnedVertex::ATTRIBUTES;
        assert_eq!([skinned[5].location, skinned[6].location], [4, 5]);
        let mut locations: Vec<u32> = skinned.iter().map(|a| a.location).collect();
        locations.sort_unstable();
        assert_eq!(locations, (0..7).collect::<Vec<u32>>());
        assert!(skinned.windows(2).all(|w| w[0].offset < w[1].offset));
    }

    #[test]
    fn a_second_uv_is_kept_within_the_picture() {
        assert_eq!(Vertex::uv1_from([0.0, 1.0]), [0, 65535]);
        assert_eq!(Vertex::uv1_from([-0.5, 1.5]), [0, 65535]);
        assert_eq!(Vertex::uv1_from([f32::NAN, 0.5]), [0, 32768]);
        // What it holds comes back as it was read, to the last bit of a u16.
        for c in [0u16, 1, 511, 32768, 65534, 65535] {
            let v = Vertex {
                uv1: [c, 65535 - c],
                ..Vertex::default()
            };
            assert_eq!(Vertex::uv1_from(v.uv1_f32()), v.uv1);
        }
        assert_eq!(MeshData::cuboid(Vec3::ONE).vertices[0].uv1, [0, 0]);
    }
}
