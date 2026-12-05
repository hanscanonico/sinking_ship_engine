//! Vertex format, CPU mesh data and a few primitives for tests and placeholders.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4};

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, Default)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// xyz tangent, w handedness (glTF convention).
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
}

impl Vertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2],
    };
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
}
