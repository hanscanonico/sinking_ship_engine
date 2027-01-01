//! Skinned meshes: vertices with four joint weights, drawn with a per-instance joint palette.

use crate::bind;
use crate::made::Made;
use crate::raster::{self, Raster};
use crate::wgsl::Sources;
use std::collections::BTreeMap;

use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::{MaterialHandle, SkinnedVertex, VertexLayout, Wet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SkinnedMeshHandle(pub u32);

/// Its joints are `palette[palette_offset..]` of the frame's palette.
#[derive(Clone, Copy, Debug)]
pub struct SkinnedItem {
    pub mesh: SkinnedMeshHandle,
    pub material: MaterialHandle,
    pub transform: Mat4,
    pub palette_offset: u32,
    /// `LAYER_*` bits, as `DrawItem::layers`.
    pub layers: u32,
    /// Its `below` a height in the world; never `sea`.
    pub wet: Wet,
}

/// A pass's pipeline for a body, whose skin is seen from without, and for hair, from both sides.
pub(crate) struct Sided {
    body: Made,
    hair: Made,
}

impl Sided {
    fn new(made: impl Fn(Option<wgpu::Face>) -> Made) -> Sided {
        Sided {
            body: made(Some(wgpu::Face::Back)),
            // A lock is a strip that turns as it hangs: from one side, a dotted line.
            hair: made(None),
        }
    }

    pub fn of(&self, hair: bool) -> &Made {
        match hair {
            true => &self.hair,
            false => &self.body,
        }
    }
}

pub(crate) struct Passes {
    pub pbr: Sided,
    pub depth: Sided,
    pub shadow: wgpu::RenderPipeline,
    /// As `shadow`, into a face of a lamp's.
    pub lamp_shadow: wgpu::RenderPipeline,
    /// Hair's edges, blended (ADR 0447); its targets are the see-through pass's.
    pub fringe: wgpu::RenderPipeline,
}

pub(crate) struct SkinGpu {
    pub passes: Passes,
    pub palette_layout: wgpu::BindGroupLayout,
    pub palette: wgpu::Buffer,
    pub palette_capacity: u64,
    pub palette_group: wgpu::BindGroup,
    /// Last frame's, for the prepass's motion (ADR 0037).
    prev_palette: wgpu::Buffer,
    /// None once removed: a number is never given again.
    meshes: Vec<Option<crate::GpuMesh>>,
    /// Each mesh's, beside `meshes`.
    borne: Vec<Vec<Borne>>,
    pub pending: Vec<SkinnedItem>,
    pub pending_palette: Vec<[[f32; 4]; 4]>,
    last: SkinFrame,
}

/// Metres a face's own corners move from where they lie at rest, as it speaks.
const FACE_MOVES: f32 = 0.03;

/// The ball that holds, at rest, every corner a joint has a share of.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Borne {
    joint: u32,
    ball: Vec4,
}

fn borne(vertices: &[SkinnedVertex]) -> Vec<Borne> {
    let mut spans: BTreeMap<u32, (Vec3, Vec3)> = BTreeMap::new();
    for v in vertices {
        let at = Vec3::from(v.base.pos);
        for (joint, _) in v.joints.iter().zip(v.weights).filter(|(_, w)| *w > 0.0) {
            let span = spans.entry(*joint).or_insert((at, at));
            *span = (span.0.min(at), span.1.max(at));
        }
    }
    let ball = |(low, high): (Vec3, Vec3)| {
        ((low + high) * 0.5).extend((high - low).length() * 0.5 + FACE_MOVES)
    };
    (spans.into_iter())
        .map(|(joint, span)| Borne {
            joint,
            ball: ball(span),
        })
        .collect()
}

/// The ball that holds them as `joints` stand; none of a mesh that no joint bears.
fn posed(borne: &[Borne], joint: impl Fn(u32) -> Mat4) -> Option<Vec4> {
    let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for one in borne {
        let to = joint(one.joint);
        let middle = to.transform_point3(one.ball.truncate());
        let reach = one.ball.w * to.x_axis.truncate().length();
        low = low.min(middle - reach);
        high = high.max(middle + reach);
    }
    (low.x <= high.x).then(|| ((low + high) * 0.5).extend((high - low).length() * 0.5))
}

/// A frame's skinned figures as the next frame's motion reads them.
#[derive(Default)]
struct SkinFrame {
    hash: u64,
    palette: Vec<[[f32; 4]; 4]>,
    /// In batch order.
    models: Vec<[[f32; 4]; 4]>,
}

/// The same figures: each item's mesh, material and palette offset, and the palette's length.
pub(crate) fn skin_hash<'a>(
    items: impl IntoIterator<Item = &'a SkinnedItem>,
    palette_len: usize,
) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325 ^ palette_len as u64;
    for it in items {
        for v in [
            u64::from(it.mesh.0),
            u64::from(it.material.index()) | u64::from(it.material.key().generation) << 32,
            u64::from(it.palette_offset),
        ] {
            hash = (hash ^ v).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

#[derive(Clone, Copy)]
pub(crate) struct Groups<'a> {
    pub layouts: &'a crate::pipelines::Layouts,
    pub lamp_face: &'a wgpu::BindGroupLayout,
}

impl Passes {
    fn new(
        device: &wgpu::Device,
        groups: Groups,
        palette_layout: &wgpu::BindGroupLayout,
        sources: &Sources,
    ) -> Passes {
        let shader = |label, name| crate::shader_module::shader_of(device, label, name, sources);
        let module = shader("pbr skinned", "skin_pbr");
        let pl = bind::pipeline_layout(
            device,
            "pbr skinned",
            &[
                &groups.layouts.frame,
                &groups.layouts.material,
                palette_layout,
            ],
        );
        let depth = Sided::new(|cull_mode| {
            let (layout, lit) = (pl.clone(), module.clone());
            Made::new(device, move |device, constants| {
                Raster {
                    label: "pbr skinned depth",
                    layout: Some(&layout),
                    module: &lit,
                    vertex: "vs_skinned",
                    corners: &[Some(SkinnedVertex::LAYOUT)],
                    cull: cull_mode,
                    depth: Some(raster::depth(
                        crate::DEPTH_FORMAT,
                        true,
                        wgpu::CompareFunction::Greater,
                    )),
                    fragment: Some((
                        "fs_depth",
                        &[
                            Some(crate::SEA_MASK_FORMAT.into()),
                            Some(crate::targets::NORMAL_FORMAT.into()),
                            Some(crate::targets::VELOCITY_FORMAT.into()),
                        ],
                    )),
                }
                .made_with(device, constants)
            })
        });
        let pbr = Sided::new(|cull_mode| {
            let (layout, lit) = (pl.clone(), module.clone());
            Made::new(device, move |device, constants| {
                Raster {
                    label: "pbr skinned",
                    layout: Some(&layout),
                    module: &lit,
                    vertex: "vs_skinned",
                    corners: &[Some(SkinnedVertex::LAYOUT)],
                    cull: cull_mode,
                    depth: Some(raster::depth(
                        crate::DEPTH_FORMAT,
                        false,
                        wgpu::CompareFunction::GreaterEqual,
                    )),
                    fragment: Some(("fs", &[Some(crate::HDR_FORMAT.into())])),
                }
                .made_with(device, constants)
            })
        });
        let blended = |format, write_mask| {
            Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask,
            })
        };
        let fringe = Raster {
            label: "hair's fringe",
            layout: Some(&pl),
            module: &module,
            vertex: "vs_skinned",
            corners: &[Some(SkinnedVertex::LAYOUT)],
            cull: None,
            // Not where the prepass drew the same strand whole.
            depth: Some(raster::depth(
                crate::DEPTH_FORMAT,
                false,
                wgpu::CompareFunction::Greater,
            )),
            fragment: Some((
                "fs_fringe",
                &[
                    blended(crate::HDR_FORMAT, wgpu::ColorWrites::ALL),
                    blended(crate::targets::REACTIVE_FORMAT, wgpu::ColorWrites::empty()),
                    blended(crate::targets::VELOCITY_FORMAT, wgpu::ColorWrites::ALL),
                ],
            )),
        }
        .made(device);
        let smod = shader("shadow skinned", "skin_shadow");
        let casting = |label, layout| {
            let spl = bind::pipeline_layout(device, label, &[layout, palette_layout]);
            Raster {
                label,
                layout: Some(&spl),
                module: &smod,
                vertex: "vs",
                corners: &[Some(SkinnedVertex::LAYOUT)],
                cull: None,
                depth: Some(raster::shadow_depth(2, 2.0)),
                fragment: None,
            }
            .made(device)
        };
        Passes {
            pbr,
            depth,
            shadow: casting("shadow skinned", &groups.layouts.shadow),
            lamp_shadow: casting("point shadow skinned", groups.lamp_face),
            fringe,
        }
    }
}

impl SkinGpu {
    pub fn new(device: &wgpu::Device, groups: Groups, sources: &Sources) -> Self {
        let palette_layout = bind::layout(
            device,
            "palette",
            &[bind::VERTEX.storage(0), bind::VERTEX.storage(1)],
        );
        let palette_capacity = 4096;
        let (palette, prev_palette, palette_group) =
            Self::make_palette(device, &palette_layout, palette_capacity);
        Self {
            passes: Passes::new(device, groups, &palette_layout, sources),
            palette_layout,
            palette,
            palette_capacity,
            palette_group,
            prev_palette,
            meshes: Vec::new(),
            borne: Vec::new(),
            pending: Vec::new(),
            pending_palette: Vec::new(),
            last: SkinFrame::default(),
        }
    }

    pub fn passes_from(&self, device: &wgpu::Device, groups: Groups, sources: &Sources) -> Passes {
        Passes::new(device, groups, &self.palette_layout, sources)
    }

    fn make_palette(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        capacity: u64,
    ) -> (wgpu::Buffer, wgpu::Buffer, wgpu::BindGroup) {
        let make = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: capacity * 64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let (buf, prev) = (make("palette"), make("last palette"));
        let group = bind::group(
            device,
            "palette",
            layout,
            &[bind::whole(0, &buf), bind::whole(1, &prev)],
        );
        (buf, prev, group)
    }

    /// Of no triangles, only its handle: nothing is held for it, or drawn.
    pub fn add_mesh(
        &mut self,
        device: &wgpu::Device,
        v: &[SkinnedVertex],
        idx: &[u32],
    ) -> SkinnedMeshHandle {
        self.borne.push(borne(v));
        if idx.is_empty() {
            self.meshes.push(None);
            return SkinnedMeshHandle(self.meshes.len() as u32 - 1);
        }
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skinned vertices"),
            contents: bytemuck::cast_slice(v),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skinned indices"),
            contents: bytemuck::cast_slice(idx),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.meshes.push(Some(crate::GpuMesh {
            vertices,
            indices,
            first_index: 0,
            index_count: idx.len() as u32,
            base_vertex: 0,
        }));
        SkinnedMeshHandle(self.meshes.len() as u32 - 1)
    }

    pub fn mesh(&self, mesh: SkinnedMeshHandle) -> Option<&crate::GpuMesh> {
        self.meshes.get(mesh.0 as usize)?.as_ref()
    }

    /// In the world, the ball that holds an item as this frame's palette has it stand.
    pub fn ball(&self, item: &SkinnedItem) -> Option<Vec4> {
        self.mesh(item.mesh)?;
        posed(self.borne.get(item.mesh.0 as usize)?, |joint| {
            let at = (item.palette_offset + joint) as usize;
            let joint = self.pending_palette.get(at);
            item.transform * joint.map_or(Mat4::IDENTITY, Mat4::from_cols_array_2d)
        })
    }

    pub fn remove_mesh(&mut self, mesh: SkinnedMeshHandle) {
        if let Some(held) = self.meshes.get_mut(mesh.0 as usize) {
            *held = None;
            self.borne[mesh.0 as usize] = Vec::new();
        }
        self.pending.retain(|item| item.mesh != mesh);
    }

    pub fn forget_material(&mut self, material: MaterialHandle) {
        self.pending.retain(|item| item.material != material);
    }

    pub fn held(&self) -> usize {
        self.meshes.iter().flatten().count()
    }

    /// As many vertices as it was made of.
    pub fn move_vertices(
        &self,
        queue: &wgpu::Queue,
        mesh: SkinnedMeshHandle,
        vertices: &[SkinnedVertex],
    ) {
        let Some(mesh) = self.mesh(mesh) else {
            return;
        };
        let bytes: &[u8] = bytemuck::cast_slice(vertices);
        if bytes.len() as u64 == mesh.vertices.size() {
            queue.write_buffer(&mesh.vertices, 0, bytes);
        } else {
            log::error!("a skinned mesh moved with another number of vertices");
        }
    }

    pub fn forget_motion(&mut self) {
        self.last = SkinFrame::default();
        self.last.hash = u64::MAX;
    }

    /// Last frame's models, or this frame's where the figures changed; `motion` false: a probe.
    pub fn upload_palette(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        hash: u64,
        models: &[[[f32; 4]; 4]],
        motion: bool,
    ) -> Vec<[[f32; 4]; 4]> {
        let n = self.pending_palette.len().max(1) as u64;
        if n > self.palette_capacity {
            self.palette_capacity = n.next_power_of_two();
            let (b, p, g) = Self::make_palette(device, &self.palette_layout, self.palette_capacity);
            self.palette = b;
            self.prev_palette = p;
            self.palette_group = g;
        }
        let same = motion && self.last.hash == hash && self.last.models.len() == models.len();
        if !self.pending_palette.is_empty() {
            queue.write_buffer(
                &self.palette,
                0,
                bytemuck::cast_slice(&self.pending_palette),
            );
            let prev = if same {
                &self.last.palette
            } else {
                &self.pending_palette
            };
            queue.write_buffer(&self.prev_palette, 0, bytemuck::cast_slice(prev));
        }
        let prev_models = if same {
            self.last.models.clone()
        } else {
            models.to_vec()
        };
        if motion {
            self.last = SkinFrame {
                hash,
                palette: self.pending_palette.clone(),
                models: models.to_vec(),
            };
        }
        prev_models
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(mesh: u32, offset: u32) -> SkinnedItem {
        SkinnedItem {
            mesh: SkinnedMeshHandle(mesh),
            material: MaterialHandle::placeholder(1),
            transform: Mat4::IDENTITY,
            palette_offset: offset,
            layers: 1,
            wet: Wet::DRY,
        }
    }

    #[test]
    fn the_same_figures_hash_alike_and_a_change_does_not() {
        let a = [item(0, 0), item(1, 20)];
        assert_eq!(skin_hash(&a, 40), skin_hash(&a, 40));
        // Moved, they are the same figures.
        let mut moved = a;
        moved[0].transform = Mat4::from_translation(glam::Vec3::X);
        assert_eq!(skin_hash(&a, 40), skin_hash(&moved, 40));
        // One gone, one swapped, a longer palette: not.
        assert_ne!(skin_hash(&a, 40), skin_hash(&a[..1], 40));
        assert_ne!(skin_hash(&a, 40), skin_hash(&[item(0, 0), item(2, 20)], 40));
        assert_ne!(skin_hash(&a, 40), skin_hash(&a, 60));
    }

    fn arm() -> Vec<SkinnedVertex> {
        let corner = |along: f32, up: f32| {
            let bends = ((along - 0.3) / 0.2).clamp(0.0, 1.0);
            let mut corner = SkinnedVertex {
                joints: [2, 5, 0, 0],
                weights: [1.0 - bends, bends, 0.0, 0.0],
                ..SkinnedVertex::default()
            };
            corner.base.pos = [along, up, 0.05];
            corner
        };
        (0..=8)
            .flat_map(|step| [-0.04, 0.04].map(|up| corner(0.1 * step as f32, up)))
            .collect()
    }

    #[test]
    fn a_figure_stands_within_the_ball_its_joints_hold() {
        let arm = arm();
        let borne = borne(&arm);
        let joints: Vec<u32> = borne.iter().map(|one| one.joint).collect();
        assert_eq!(joints, [2, 5], "none for a joint that bears nothing");
        let elbow = Mat4::from_translation(Vec3::new(0.4, 0.0, 0.0))
            * Mat4::from_rotation_z(2.1)
            * Mat4::from_translation(Vec3::new(-0.4, 0.0, 0.0));
        let grown = Mat4::from_scale_rotation_translation(
            Vec3::splat(1.2),
            glam::Quat::from_rotation_y(0.7),
            Vec3::new(30.0, 2.0, -9.0),
        );
        let stands = |joint: u32| grown * if joint == 5 { elbow } else { Mat4::IDENTITY };
        let ball = posed(&borne, stands).expect("a ball");
        for corner in &arm {
            let at = Vec3::from(corner.base.pos);
            let borne = corner.joints.iter().zip(corner.weights);
            let at: Vec3 = borne
                .map(|(&j, w)| stands(j).transform_point3(at) * w)
                .sum();
            assert!(at.distance(ball.truncate()) <= ball.w, "{at} of {ball}");
        }
        assert!(ball.w < 1.2, "no larger than need be: {ball}");
        assert_eq!(posed(&[], stands), None);
    }
}
