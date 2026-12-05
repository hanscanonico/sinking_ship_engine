//! Skinned figures: a skeleton, its animation clips, and the meshes it moves.
//!
//! Two ways in, giving the same [`Figure`]: [`load_figure`] parses the glTF (about a second a
//! figure: it decodes every image), and [`load_figure_cached`] /
//! [`crate::bake::load_or_bake_figures`] read the baked cache, whose textures are mip-mapped
//! and block-compressed already ([`GpuFigure::upload_baked`]).

use std::path::Path;

use glam::{Mat4, Quat, Vec3, Vec4};
use shoal_render::{SkinnedVertex, Vertex};

use crate::{AssetError, Image, ModelMaterial};

/// A local transform as glTF animates it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trs {
    pub t: Vec3,
    pub r: Quat,
    pub s: Vec3,
}

impl Default for Trs {
    fn default() -> Self {
        Self {
            t: Vec3::ZERO,
            r: Quat::IDENTITY,
            s: Vec3::ONE,
        }
    }
}

impl Trs {
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.s, self.r, self.t)
    }
    /// Blend towards `o` by `k` (0 = self).
    pub fn lerp(&self, o: &Trs, k: f32) -> Trs {
        Trs {
            t: self.t.lerp(o.t, k),
            r: self.r.slerp(o.r, k),
            s: self.s.lerp(o.s, k),
        }
    }
}

/// Every node of the figure's file (joints and their non-joint ancestors), parents first.
#[derive(Clone, Debug, PartialEq)]
pub struct Skeleton {
    pub names: Vec<String>,
    pub parents: Vec<Option<usize>>,
    pub rest: Vec<Trs>,
    /// For each skin joint, the node it is.
    pub joint_nodes: Vec<usize>,
    pub inverse_bind: Vec<Mat4>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Translation,
    Rotation,
    Scale,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub node: usize,
    pub channel: Channel,
    pub times: Vec<f32>,
    pub values: Vec<Vec4>,
    pub step: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
}

/// A morph target (a Blender shape key) of one part: how far it moves each vertex it moves,
/// at weight 1. Sparse: vertices it leaves alone are not listed.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphTarget {
    /// From the mesh's `extras.targetNames` (the faces of `FigureLook.Faces`: "JawWide", ...).
    pub name: String,
    /// The mesh's default weight for it (`mesh.weights`; 0 for every figure so far).
    pub default_weight: f32,
    /// Indices into the part's vertices, ascending.
    pub vertices: Vec<u32>,
    /// Position deltas, parallel to `vertices`.
    pub positions: Vec<[f32; 3]>,
    /// Normal deltas, parallel to `vertices`; empty when the target has none.
    pub normals: Vec<[f32; 3]>,
}

/// One skinned mesh of a figure, by the name of the node that holds it.
#[derive(Clone, Debug)]
pub struct FigurePart {
    pub name: String,
    pub vertices: Vec<SkinnedVertex>,
    pub indices: Vec<u32>,
    pub material: Option<usize>,
    /// The part's face shapes, in the mesh's target order; empty for most parts (the body and
    /// the moustache carry the nine faces).
    pub morphs: Vec<MorphTarget>,
}

#[derive(Clone, Debug)]
pub struct Figure {
    pub skeleton: Skeleton,
    pub clips: Vec<Clip>,
    pub parts: Vec<FigurePart>,
    /// From [`load_figure`], the texture indices point into `images`. From the cache, `images`
    /// is empty and they point into the baked texture list ([`crate::bake::BakedFigure::textures`]).
    pub materials: Vec<ModelMaterial>,
    pub images: Vec<Image>,
}

impl Track {
    fn sample(&self, t: f32) -> Vec4 {
        let n = self.times.len();
        if n == 0 {
            return Vec4::ZERO;
        }
        if t <= self.times[0] {
            return self.values[0];
        }
        if t >= self.times[n - 1] {
            return self.values[n - 1];
        }
        let i = self.times.partition_point(|&x| x <= t) - 1;
        if self.step {
            return self.values[i];
        }
        let (t0, t1) = (self.times[i], self.times[i + 1]);
        let k = (t - t0) / (t1 - t0).max(1e-9);
        let (a, b) = (self.values[i], self.values[i + 1]);
        if self.channel == Channel::Rotation {
            let qa = Quat::from_vec4(a);
            let mut qb = Quat::from_vec4(b);
            if qa.dot(qb) < 0.0 {
                qb = -qb;
            }
            Vec4::from(qa.slerp(qb, k))
        } else {
            a.lerp(b, k)
        }
    }
}

impl Clip {
    /// Write the clip's pose at `t` seconds (looped when `looped`) into `pose`, over the rest pose.
    pub fn sample(&self, t: f32, looped: bool, pose: &mut [Trs]) {
        let t = if looped && self.duration > 0.0 {
            t.rem_euclid(self.duration)
        } else {
            t.min(self.duration)
        };
        for tr in &self.tracks {
            let v = tr.sample(t);
            let p = &mut pose[tr.node];
            match tr.channel {
                Channel::Translation => p.t = v.truncate(),
                Channel::Rotation => p.r = Quat::from_vec4(v).normalize(),
                Channel::Scale => p.s = v.truncate(),
            }
        }
    }
}

impl Skeleton {
    pub fn rest_pose(&self) -> Vec<Trs> {
        self.rest.clone()
    }

    /// Joint matrices (global * inverse bind) in skin order, from a pose of every node.
    pub fn palette(&self, pose: &[Trs], out: &mut Vec<Mat4>) {
        let mut global = vec![Mat4::IDENTITY; pose.len()];
        for i in 0..pose.len() {
            let local = pose[i].matrix();
            global[i] = match self.parents[i] {
                Some(p) => global[p] * local,
                None => local,
            };
        }
        out.clear();
        out.extend(
            self.joint_nodes
                .iter()
                .zip(&self.inverse_bind)
                .map(|(&n, ib)| global[n] * *ib),
        );
    }

    /// The global transform of node `name` in a pose (e.g. a hand, to hold something).
    pub fn global_of(&self, pose: &[Trs], name: &str) -> Option<Mat4> {
        let idx = self.names.iter().position(|n| n == name)?;
        let mut m = pose[idx].matrix();
        let mut p = self.parents[idx];
        while let Some(i) = p {
            m = pose[i].matrix() * m;
            p = self.parents[i];
        }
        Some(m)
    }
}

impl Figure {
    pub fn clip(&self, name: &str) -> Option<&Clip> {
        self.clips.iter().find(|c| c.name == name)
    }

    /// The distinct morph target names over every part, in first-seen order.
    pub fn morph_names(&self) -> Vec<&str> {
        let mut v: Vec<&str> = Vec::new();
        for m in self.parts.iter().flat_map(|p| &p.morphs) {
            if !v.contains(&m.name.as_str()) {
                v.push(&m.name);
            }
        }
        v
    }
}

/// Load a skinned figure: its first skin, every node it needs, all animations and every mesh
/// bound to that skin.
pub fn load_figure(path: impl AsRef<Path>) -> Result<Figure, AssetError> {
    let (doc, buffers, images) = gltf::import(path.as_ref())?;
    let (materials, images) = crate::materials_and_images(&doc, &images)?;
    let (skeleton, clips, parts) = read_figure(&doc, &buffers)?;
    Ok(Figure {
        skeleton,
        clips,
        parts,
        materials,
        images,
    })
}

/// Load a figure from the baked cache under `cache_dir`, baking it first (default options)
/// when it is missing or stale: the figure and its GPU-ready textures.
pub fn load_figure_cached(
    path: impl AsRef<Path>,
    cache_dir: &Path,
) -> Result<crate::bake::FigureLibrary, AssetError> {
    crate::bake::load_or_bake_figures(
        &[path.as_ref().to_path_buf()],
        cache_dir,
        crate::bake::BakeOptions::default(),
    )
    .map(|(lib, _)| lib)
}

/// The skeleton, clips and skinned parts of a parsed glTF (its first skin): what
/// [`load_figure`] reads and what the baker writes.
pub(crate) fn read_figure(
    doc: &gltf::Document,
    buffers: &[gltf::buffer::Data],
) -> Result<(Skeleton, Vec<Clip>, Vec<FigurePart>), AssetError> {
    let skin = doc
        .skins()
        .next()
        .ok_or_else(|| AssetError::Unsupported("no skin".into()))?;

    // Nodes in parents-first order.
    let n = doc.nodes().count();
    let mut parent: Vec<Option<usize>> = vec![None; n];
    for node in doc.nodes() {
        for c in node.children() {
            parent[c.index()] = Some(node.index());
        }
    }
    let mut order = Vec::with_capacity(n);
    let mut placed = vec![false; n];
    fn place(i: usize, parent: &[Option<usize>], placed: &mut [bool], order: &mut Vec<usize>) {
        if placed[i] {
            return;
        }
        if let Some(p) = parent[i] {
            place(p, parent, placed, order);
        }
        placed[i] = true;
        order.push(i);
    }
    for i in 0..n {
        place(i, &parent, &mut placed, &mut order);
    }
    let mut remap = vec![0usize; n];
    for (new, &old) in order.iter().enumerate() {
        remap[old] = new;
    }
    let nodes: Vec<gltf::Node> = doc.nodes().collect();
    let skeleton = Skeleton {
        names: order
            .iter()
            .map(|&i| nodes[i].name().unwrap_or("").to_string())
            .collect(),
        parents: order.iter().map(|&i| parent[i].map(|p| remap[p])).collect(),
        rest: order
            .iter()
            .map(|&i| {
                let (t, r, s) = nodes[i].transform().decomposed();
                Trs {
                    t: Vec3::from(t),
                    r: Quat::from_array(r),
                    s: Vec3::from(s),
                }
            })
            .collect(),
        joint_nodes: skin.joints().map(|j| remap[j.index()]).collect(),
        inverse_bind: {
            let reader = skin.reader(|b| Some(&buffers[b.index()]));
            match reader.read_inverse_bind_matrices() {
                Some(m) => m.map(|c| Mat4::from_cols_array_2d(&c)).collect(),
                None => vec![Mat4::IDENTITY; skin.joints().count()],
            }
        },
    };

    let clips = doc
        .animations()
        .map(|a| {
            let mut duration = 0.0f32;
            let tracks = a
                .channels()
                .filter_map(|ch| {
                    let reader = ch.reader(|b| Some(&buffers[b.index()]));
                    let times: Vec<f32> = reader.read_inputs()?.collect();
                    duration = duration.max(times.last().copied().unwrap_or(0.0));
                    use gltf::animation::util::ReadOutputs;
                    let (channel, values): (Channel, Vec<Vec4>) = match reader.read_outputs()? {
                        ReadOutputs::Translations(v) => (
                            Channel::Translation,
                            v.map(|x| Vec3::from(x).extend(0.0)).collect(),
                        ),
                        ReadOutputs::Rotations(v) => {
                            (Channel::Rotation, v.into_f32().map(Vec4::from).collect())
                        }
                        ReadOutputs::Scales(v) => (
                            Channel::Scale,
                            v.map(|x| Vec3::from(x).extend(0.0)).collect(),
                        ),
                        ReadOutputs::MorphTargetWeights(_) => return None,
                    };
                    let interp = ch.sampler().interpolation();
                    // Cubic splines store (in-tangent, value, out-tangent): keep the values.
                    let values = if interp == gltf::animation::Interpolation::CubicSpline {
                        values.chunks(3).map(|c| c[1]).collect()
                    } else {
                        values
                    };
                    Some(Track {
                        node: remap[ch.target().node().index()],
                        channel,
                        times,
                        values,
                        step: interp == gltf::animation::Interpolation::Step,
                    })
                })
                .collect();
            Clip {
                name: a.name().unwrap_or("").to_string(),
                duration,
                tracks,
            }
        })
        .collect();

    let mut parts = Vec::new();
    for node in doc.nodes() {
        let (Some(mesh), Some(s)) = (node.mesh(), node.skin()) else {
            continue;
        };
        if s.index() != skin.index() {
            continue;
        }
        for prim in mesh.primitives() {
            let reader = prim.reader(|b| Some(&buffers[b.index()]));
            let Some(pos) = reader.read_positions() else {
                continue;
            };
            let pos: Vec<[f32; 3]> = pos.collect();
            let nrm: Vec<[f32; 3]> = reader
                .read_normals()
                .map(|x| x.collect())
                .unwrap_or_default();
            let uv: Vec<[f32; 2]> = reader
                .read_tex_coords(0)
                .map(|x| x.into_f32().collect())
                .unwrap_or_default();
            let tan: Vec<[f32; 4]> = reader
                .read_tangents()
                .map(|x| x.collect())
                .unwrap_or_default();
            let joints: Vec<[u16; 4]> = reader
                .read_joints(0)
                .map(|x| x.into_u16().collect())
                .unwrap_or_default();
            let weights: Vec<[f32; 4]> = reader
                .read_weights(0)
                .map(|x| x.into_f32().collect())
                .unwrap_or_default();
            let indices: Vec<u32> = reader
                .read_indices()
                .map(|i| i.into_u32().collect())
                .unwrap_or_else(|| (0..pos.len() as u32).collect());
            let morphs = read_morphs(&mesh, &reader, pos.len());
            let vertices = (0..pos.len())
                .map(|i| SkinnedVertex {
                    base: Vertex {
                        pos: pos[i],
                        normal: nrm.get(i).copied().unwrap_or([0.0, 1.0, 0.0]),
                        tangent: tan.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 1.0]),
                        uv: uv.get(i).copied().unwrap_or([0.0, 0.0]),
                    },
                    joints: joints
                        .get(i)
                        .map(|j| [j[0] as u32, j[1] as u32, j[2] as u32, j[3] as u32])
                        .unwrap_or([0; 4]),
                    weights: weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]),
                })
                .collect();
            parts.push(FigurePart {
                name: node.name().unwrap_or("").to_string(),
                vertices,
                indices,
                material: prim.material().index(),
                morphs,
            });
        }
    }
    Ok((skeleton, clips, parts))
}

/// A primitive's morph targets, sparse: a vertex is kept when any bit of its deltas is set.
fn read_morphs<'a, 's, F>(
    mesh: &gltf::Mesh,
    reader: &gltf::mesh::Reader<'a, 's, F>,
    vertex_count: usize,
) -> Vec<MorphTarget>
where
    F: Clone + Fn(gltf::Buffer<'a>) -> Option<&'s [u8]>,
{
    let names: Vec<String> = mesh
        .extras()
        .as_ref()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw.get()).ok())
        .and_then(|v| {
            v.get("targetNames")?.as_array().map(|a| {
                a.iter()
                    .map(|x| x.as_str().unwrap_or("").to_string())
                    .collect()
            })
        })
        .unwrap_or_default();
    let weights = mesh.weights().unwrap_or(&[]);
    reader
        .read_morph_targets()
        .enumerate()
        .map(|(i, (pos, nrm, _tangents))| {
            let pos: Vec<[f32; 3]> = pos.map(|p| p.collect()).unwrap_or_default();
            let nrm: Vec<[f32; 3]> = nrm.map(|n| n.collect()).unwrap_or_default();
            let moved =
                |d: Option<&[f32; 3]>| d.is_some_and(|d| d.iter().any(|x| x.to_bits() != 0));
            let mut t = MorphTarget {
                name: names
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("target{i}")),
                default_weight: weights.get(i).copied().unwrap_or(0.0),
                vertices: Vec::new(),
                positions: Vec::new(),
                normals: Vec::new(),
            };
            for v in 0..vertex_count {
                if moved(pos.get(v)) || moved(nrm.get(v)) {
                    t.vertices.push(v as u32);
                    t.positions.push(pos.get(v).copied().unwrap_or([0.0; 3]));
                    if !nrm.is_empty() {
                        t.normals.push(nrm.get(v).copied().unwrap_or([0.0; 3]));
                    }
                }
            }
            t
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person() -> Option<Figure> {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/figures/person.glb");
        // Skip when the LFS objects are not checked out (a pointer file is tiny).
        if std::fs::metadata(&p)
            .map(|m| m.len() < 10_000)
            .unwrap_or(true)
        {
            return None;
        }
        Some(load_figure(&p).expect("load person"))
    }

    #[test]
    fn rest_palette_is_identity() {
        let Some(f) = person() else { return };
        let mut pal = Vec::new();
        f.skeleton.palette(&f.skeleton.rest_pose(), &mut pal);
        assert_eq!(pal.len(), f.skeleton.joint_nodes.len());
        for m in &pal {
            assert!(
                m.abs_diff_eq(Mat4::IDENTITY, 1e-3),
                "bind pose must give identity: {m:?}"
            );
        }
    }

    #[test]
    fn walk_moves_the_legs() {
        let Some(f) = person() else { return };
        let walk = f.clip("Walk").expect("walk clip");
        assert!(walk.duration > 0.2);
        let mut a = f.skeleton.rest_pose();
        let mut b = f.skeleton.rest_pose();
        walk.sample(0.0, true, &mut a);
        walk.sample(walk.duration * 0.5, true, &mut b);
        assert!(a.iter().zip(&b).any(|(x, y)| x.r.dot(y.r).abs() < 0.999));
    }
}

/// A figure's meshes and materials on the GPU, drawn by part name.
#[derive(Clone, Debug)]
pub struct GpuFigure {
    pub parts: Vec<(
        String,
        shoal_render::SkinnedMeshHandle,
        shoal_render::MaterialHandle,
    )>,
}

impl GpuFigure {
    /// Upload the parts whose names `keep` accepts (outfits and LODs are separate parts).
    pub fn upload(
        fig: &Figure,
        r: &mut shoal_render::Renderer,
        keep: impl Fn(&str) -> bool,
    ) -> Self {
        let materials = crate::upload_materials(&fig.materials, &fig.images, r);
        let fallback = r.add_material(&shoal_render::MaterialDesc::default());
        let parts = fig
            .parts
            .iter()
            .filter(|p| keep(&p.name))
            .map(|p| {
                let mesh = r.add_skinned_mesh(&p.vertices, &p.indices);
                let mat = p.material.map(|i| materials[i]).unwrap_or(fallback);
                (p.name.clone(), mesh, mat)
            })
            .collect();
        Self { parts }
    }

    /// Skinned draws for one figure whose joints start at `palette_offset`.
    pub fn draw(
        &self,
        transform: Mat4,
        palette_offset: u32,
        out: &mut Vec<shoal_render::SkinnedItem>,
    ) {
        for (_, mesh, material) in &self.parts {
            out.push(shoal_render::SkinnedItem {
                mesh: *mesh,
                material: *material,
                transform,
                palette_offset,
                layers: shoal_render::LAYER_OPEN_AIR,
            });
        }
    }
}
