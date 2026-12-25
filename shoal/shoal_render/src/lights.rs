//! Clustered lights (ADR 0002); cube shadows cached in the light's frame, kept as she moves.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4};

use crate::bodies::{self, BodyShape};
use crate::cull::Frustum;

pub const MAX_LIGHTS: usize = 1024;
pub const MAX_PER_CLUSTER: u32 = 96;
pub const CLUSTERS: (u32, u32, u32) = (16, 9, 24);
pub const CLUSTER_NEAR: f32 = 0.5;
pub const CLUSTER_FAR: f32 = 400.0;
pub const ATLAS_SIZE: u32 = 4096;
pub const FACE_SIZE: u32 = 256;
/// Two lamps' twelve faces still fit the atlas.
const FINEST_FACE: u32 = 1024;
/// Of faces finer than `FACE_SIZE`: wider, a tap leaves what it is to find.
const SOFTEST: f32 = 7.0;
/// Six faces each, the most any `Tiles` holds.
pub const SHADOW_SLOTS: usize = ((ATLAS_SIZE / FACE_SIZE).pow(2) / 6) as usize;
pub(crate) const SHADOW_NEAR: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightKind {
    Point,
    /// Cone half-angles as cosines: full intensity inside `inner_cos`, none outside `outer_cos`.
    Spot {
        inner_cos: f32,
        outer_cos: f32,
    },
}

/// Drawn in `frame`, the rotation of whatever the light is fixed to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightShadow {
    pub frame: Quat,
    /// Bump when what is around the light changes in its frame; the shadow is redrawn.
    pub version: u64,
    /// Skinned figures are drawn into it, not told by their round limbs: bump `version` as they move.
    pub people: bool,
}

/// Beside a light's `LAYER_*` bits: people are in its shadow (`lights.wgsl` reads it).
const HOLDS_PEOPLE: u32 = 1 << 15;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalLight {
    /// Stable identity: the shadow cache follows it.
    pub id: u64,
    pub kind: LightKind,
    pub position: Vec3,
    /// Unused for points.
    pub direction: Vec3,
    /// Linear RGB, brightest channel ~1 (see `kelvin`).
    pub color: Vec3,
    /// Candela.
    pub intensity: f32,
    /// Metres.
    pub range: f32,
    /// A bulb's globe, metres: softens highlights and close falloff.
    pub radius: f32,
    pub shadow: Option<LightShadow>,
    /// `LAYER_*` bits it lights (a ship's lamp: `LAYER_INSIDE`).
    pub layers: u32,
    /// Into the bounce of the room it stands in (ADR 0045); not one carried with the eye.
    pub bounces: bool,
}

/// Candela of an isotropic source of `lumens` (a bare bulb; also HDRP's spot convention).
pub fn lumens_to_candela(lumens: f32) -> f32 {
    lumens / (4.0 * std::f32::consts::PI)
}

/// Linear RGB of a black body at `kelvin`, brightest channel 1 (Tanner Helland's fit).
pub fn kelvin(kelvin: f32) -> Vec3 {
    let t = kelvin.clamp(1000.0, 40000.0) / 100.0;
    let r = if t <= 66.0 {
        255.0
    } else {
        329.698_73 * (t - 60.0).powf(-0.133_204_76)
    };
    let g = if t <= 66.0 {
        99.470_8 * t.ln() - 161.119_57
    } else {
        288.122_16 * (t - 60.0).powf(-0.075_514_85)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_73 * (t - 10.0).ln() - 305.044_8
    };
    let srgb = Vec3::new(r, g, b).clamp(Vec3::ZERO, Vec3::splat(255.0)) / 255.0;
    let lin = srgb.map(|c| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    lin / lin.max_element().max(1e-6)
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct LocalLightU {
    pos_range: [f32; 4],
    color: [f32; 4],
    dir: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
struct ShadowSlotU {
    rot0: [f32; 4],
    rot1: [f32; 4],
    rot2: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ClusterParamsU {
    grid: [u32; 4],
    depth: [f32; 4],
    proj: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LightGridU {
    grid: [u32; 4],
    depth: [f32; 4],
    tile: [f32; 4],
    origin: [f32; 4],
}

/// Face k's (forward, up) in the light's frame: the table `lights.wgsl` samples with.
pub(crate) const FACES: [(Vec3, Vec3); 6] = [
    (Vec3::X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::Z),
    (Vec3::Z, Vec3::Y),
    (Vec3::NEG_Z, Vec3::Y),
];

fn face_matrix(tiles: Tiles, pos: Vec3, frame: Quat, face: usize, range: f32) -> Mat4 {
    let (f, u) = FACES[face];
    let view = glam::camera::rh::view::look_to_mat4(pos, frame * f, frame * u);
    let fov = 2.0 * tiles.tan().atan();
    let proj = glam::camera::rh::proj::directx::perspective(
        fov,
        1.0,
        SHADOW_NEAR,
        range.max(SHADOW_NEAR * 2.0),
    );
    proj * view
}

/// How the atlas is shared out: finer faces, fewer lamps that cast.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tiles {
    /// Texels a side of a face.
    size: u32,
    /// Texels at most a lamp's own width blurs its shadow's edge by.
    softest: f32,
}

impl Tiles {
    const PLAIN: Self = Self {
        size: FACE_SIZE,
        softest: 0.0,
    };

    pub fn of(size: u32) -> Self {
        match size.clamp(FACE_SIZE, FINEST_FACE).next_power_of_two() {
            FACE_SIZE => Self::PLAIN,
            size => Self {
                size,
                softest: SOFTEST,
            },
        }
    }

    fn per_row(self) -> u32 {
        ATLAS_SIZE / self.size
    }

    pub fn slots(self) -> usize {
        ((self.per_row() * self.per_row()) / 6) as usize
    }

    /// A face's half field of view, widened so PCF taps at its edge stay in its tile.
    fn tan(self) -> f32 {
        1.0 + 3.0 / self.size as f32
    }

    /// (x, y, size) in the atlas, in texels.
    pub fn rect(self, slot: usize, face: usize) -> (u32, u32, u32) {
        let tile = slot as u32 * 6 + face as u32;
        let (x, y) = (tile % self.per_row(), tile / self.per_row());
        (x * self.size, y * self.size, self.size)
    }
}

/// The `near` lights that keep a shadow, each with the first lit from its place: they share one.
fn shadow_casters(
    lights: &[LocalLight],
    near: impl Iterator<Item = usize>,
    most: usize,
) -> Vec<(usize, usize)> {
    let mut first = HashMap::new();
    let mut casting = Vec::new();
    for i in near.filter(|&i| lights[i].shadow.is_some()) {
        let place = lights[i].position.extend(lights[i].range);
        let place = place.to_array().map(f32::to_bits);
        if first.len() < most {
            first.entry(place).or_insert(i);
        }
        if let Some(&caster) = first.get(&place) {
            casting.push((i, caster));
        }
    }
    casting
}

#[derive(Clone, Copy, Debug)]
struct SlotState {
    id: u64,
    version: u64,
    frame: Quat,
    range: f32,
    drawn: bool,
    last_used: u64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct FaceJob {
    pub slot: usize,
    pub face: usize,
    pub view_proj: Mat4,
    pub light_pos: Vec3,
    pub range: f32,
    pub people: bool,
}

pub(crate) struct LightFrame {
    pub faces: Vec<FaceJob>,
    pub lights: u32,
    pub shadowed: u32,
    /// Lights in view past MAX_LIGHTS, the furthest, left out.
    pub dropped: u32,
}

pub(crate) struct LightsGpu {
    pub lights_buf: wgpu::Buffer,
    pub clusters_buf: wgpu::Buffer,
    pub slots_buf: wgpu::Buffer,
    pub grid_buf: wgpu::Buffer,
    spheres_buf: wgpu::Buffer,
    cluster_params: wgpu::Buffer,
    cluster_group: wgpu::BindGroup,
    cluster_pipeline: wgpu::ComputePipeline,
    pub atlas_view: wgpu::TextureView,
    pub face_uniforms: wgpu::Buffer,
    pub face_group: wgpu::BindGroup,
    pub face_layout: wgpu::BindGroupLayout,
    pub tiles: Tiles,
    slots: Vec<Option<SlotState>>,
    pub lights: Vec<LocalLight>,
    pub bodies: Vec<BodyShape>,
    frame_no: u64,
    /// Faces drawn into the atlas at most per frame (six per light).
    pub face_budget: usize,
    /// How many lights at most keep shadows (nearest the eye first).
    pub max_shadowed: usize,
    /// Lights farther than this from the eye cast no shadow.
    pub shadow_distance: f32,
}

pub(crate) const FACE_UNIFORM_STRIDE: u64 = 256;
pub(crate) const MAX_FACES_PER_FRAME: usize = 72;

/// The eye a frame's lights are chosen for.
pub struct LightEye<'a> {
    pub position: Vec3,
    pub view: &'a Mat4,
    pub view_proj: &'a Mat4,
    pub fov_y: f32,
    pub aspect: f32,
    pub size: (u32, u32),
    /// Where a picture cut from the eye's sight starts in `size`, pixels; zeros for all of it.
    pub origin: (f32, f32),
    /// Off for a mirror's eye: the shadows the frame's eye drew are kept, none drawn.
    pub allots: bool,
}

impl LightsGpu {
    /// Every kept shadow, and whose turn it is.
    pub fn forget(&mut self) {
        self.slots.fill(None);
        self.frame_no = 0;
    }

    pub fn share_out(&mut self, tiles: Tiles) {
        if self.tiles != tiles {
            self.tiles = tiles;
            self.slots.fill(None);
        }
    }

    pub fn new(device: &wgpu::Device, instances: &wgpu::Buffer) -> Self {
        let storage = |label, size: u64, extra: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | extra,
                mapped_at_creation: false,
            })
        };
        let clusters = (CLUSTERS.0 * CLUSTERS.1 * CLUSTERS.2) as u64;
        let lights_buf = storage(
            "local lights",
            (MAX_LIGHTS * 64) as u64,
            wgpu::BufferUsages::empty(),
        );
        let spheres_buf = storage(
            "light spheres",
            (MAX_LIGHTS * 16) as u64,
            wgpu::BufferUsages::empty(),
        );
        let clusters_buf = storage(
            "light clusters",
            clusters * (MAX_PER_CLUSTER as u64 + 1) * 4,
            wgpu::BufferUsages::empty(),
        );
        let slots_buf = storage(
            "shadow slots",
            ((SHADOW_SLOTS + bodies::MAX_BODIES * bodies::BODY_SLOTS) * 48) as u64,
            wgpu::BufferUsages::empty(),
        );
        let uniform = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let grid_buf = uniform("light grid", std::mem::size_of::<LightGridU>() as u64);
        let cluster_params = uniform(
            "cluster params",
            std::mem::size_of::<ClusterParamsU>() as u64,
        );

        let cs = wgpu::ShaderStages::COMPUTE;
        let buf_entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let cl_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("clusters"),
            entries: &[
                crate::uniform_entry(0, cs),
                buf_entry(1, true),
                buf_entry(2, false),
            ],
        });
        let cluster_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clusters"),
            layout: &cl_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: cluster_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: spheres_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: clusters_buf.as_entire_binding(),
                },
            ],
        });
        let module = crate::shader(device, "clusters", "clusters");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("clusters"),
            bind_group_layouts: &[Some(&cl_layout)],
            immediate_size: 0,
        });
        let cluster_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("clusters"),
            layout: Some(&pl),
            module: &module,
            entry_point: Some("build"),
            compilation_options: Default::default(),
            cache: None,
        });

        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("point shadow atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let atlas_view = atlas.create_view(&Default::default());

        // Face draws: the shadow shader with a dynamic-offset matrix per face.
        let face_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("point shadow face"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(64),
                    },
                    count: None,
                },
                crate::storage_entry(1, wgpu::ShaderStages::VERTEX),
            ],
        });
        let face_uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("point shadow faces"),
            size: FACE_UNIFORM_STRIDE * MAX_FACES_PER_FRAME as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let face_group = Self::make_face_group(device, &face_layout, &face_uniforms, instances);
        Self {
            lights_buf,
            clusters_buf,
            slots_buf,
            grid_buf,
            spheres_buf,
            cluster_params,
            cluster_group,
            cluster_pipeline,
            atlas_view,
            face_uniforms,
            face_group,
            face_layout,
            tiles: Tiles::PLAIN,
            slots: vec![None; SHADOW_SLOTS],
            lights: Vec::new(),
            bodies: Vec::new(),
            frame_no: 0,
            face_budget: 36,
            max_shadowed: SHADOW_SLOTS,
            shadow_distance: 14.0,
        }
    }

    pub fn make_face_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        face_uniforms: &wgpu::Buffer,
        instances: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("point shadow face"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: face_uniforms,
                        offset: 0,
                        size: wgpu::BufferSize::new(64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: instances.as_entire_binding(),
                },
            ],
        })
    }

    /// Chooses this frame's lights and shadow slots, uploads them, and says which faces to draw.
    pub fn prepare(&mut self, queue: &wgpu::Queue, eye: LightEye) -> LightFrame {
        let LightEye {
            position: cam_pos,
            view,
            view_proj,
            fov_y,
            aspect,
            size: (width, height),
            origin,
            allots,
        } = eye;
        self.frame_no += 1;
        let frustum = Frustum::new(view_proj, true);
        let mut visible: Vec<(f32, usize)> = self
            .lights
            .iter()
            .enumerate()
            .filter(|(_, l)| l.intensity > 0.0 && frustum.sees(l.position.extend(l.range)))
            .map(|(i, l)| ((l.position - cam_pos).length_squared(), i))
            .collect();
        visible.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let dropped = visible.len().saturating_sub(MAX_LIGHTS) as u32;
        visible.truncate(MAX_LIGHTS);

        // Shadow slots: the nearest shadowed lights within reach keep or get one.
        let reach2 = self.shadow_distance * self.shadow_distance;
        let casting = |most: usize, reach2: f32| {
            let near = (visible.iter()).filter(|(d2, _)| *d2 <= reach2);
            shadow_casters(&self.lights, near.map(|(_, i)| *i), most)
        };
        let wanted = match allots {
            true => casting(self.max_shadowed.min(self.tiles.slots()), reach2),
            false => Vec::new(),
        };
        let by_id: HashMap<u64, usize> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(s, st)| st.map(|st| (st.id, s)))
            .collect();
        let mut slot_of: HashMap<usize, usize> = HashMap::new();
        let mut needs_slot = Vec::new();
        for &(i, _) in wanted.iter().filter(|(i, caster)| i == caster) {
            match by_id.get(&self.lights[i].id) {
                Some(&s) => {
                    slot_of.insert(i, s);
                }
                None => needs_slot.push(i),
            }
        }
        if !allots {
            for (i, caster) in casting(usize::MAX, f32::INFINITY) {
                if let Some(&s) = by_id.get(&self.lights[caster].id) {
                    slot_of.insert(i, s);
                }
            }
        }
        let in_use: std::collections::HashSet<usize> = slot_of.values().copied().collect();
        // Free slots first, then the ones unused longest.
        let mut spare: Vec<usize> = (0..self.tiles.slots())
            .filter(|s| !in_use.contains(s))
            .collect();
        spare.sort_by_key(|&s| {
            (
                self.slots[s].is_some(),
                self.slots[s].map(|st| st.last_used).unwrap_or(0),
                s,
            )
        });
        for (i, s) in needs_slot.into_iter().zip(spare) {
            let l = &self.lights[i];
            let sh = l.shadow.expect("shadowed");
            self.slots[s] = Some(SlotState {
                id: l.id,
                version: sh.version,
                frame: sh.frame,
                range: l.range,
                drawn: false,
                last_used: self.frame_no,
            });
            slot_of.insert(i, s);
        }
        // Which slots must be (re)drawn, nearest first, within the face budget.
        let mut faces = Vec::new();
        let budget = self.face_budget.min(MAX_FACES_PER_FRAME) / 6;
        let mut drawn_now = 0;
        for &(i, caster) in &wanted {
            let Some(&s) = slot_of.get(&caster) else {
                continue;
            };
            if i != caster {
                slot_of.insert(i, s);
                continue;
            }
            let l = self.lights[i];
            let sh = l.shadow.expect("shadowed");
            let st = self.slots[s].as_mut().expect("slot");
            st.last_used = self.frame_no;
            let stale = !st.drawn
                || st.version != sh.version
                || st.frame != sh.frame
                || st.range != l.range;
            if stale && drawn_now < budget {
                drawn_now += 1;
                *st = SlotState {
                    id: l.id,
                    version: sh.version,
                    frame: sh.frame,
                    range: l.range,
                    drawn: true,
                    last_used: self.frame_no,
                };
                for face in 0..6 {
                    faces.push(FaceJob {
                        slot: s,
                        face,
                        view_proj: face_matrix(self.tiles, l.position, sh.frame, face, l.range),
                        light_pos: l.position,
                        range: l.range,
                        people: sh.people,
                    });
                }
            }
        }

        // Upload the lights, their view-space spheres and the slots.
        let mut gpu = Vec::with_capacity(visible.len());
        let mut spheres = Vec::with_capacity(visible.len());
        let mut slot_data = vec![ShadowSlotU::default(); SHADOW_SLOTS];
        let shading = bodies::rows(&self.bodies, cam_pos);
        let bodies_shading = shading.len() / bodies::BODY_SLOTS;
        slot_data.extend((shading.into_iter()).map(|[rot0, rot1, rot2]| ShadowSlotU {
            rot0,
            rot1,
            rot2,
        }));
        let mut shadowed = 0;
        for &(_, i) in &visible {
            let l = &self.lights[i];
            let slot = slot_of
                .get(&i)
                .filter(|&&s| self.slots[s].map(|st| st.drawn).unwrap_or(false))
                .copied();
            if let Some(s) = slot {
                shadowed += 1;
                let rot = Mat4::from_quat(l.shadow.expect("shadowed").frame.inverse());
                let (r0, r1, r2) = (rot.row(0), rot.row(1), rot.row(2));
                slot_data[s] = ShadowSlotU {
                    rot0: [r0.x, r0.y, r0.z, SHADOW_NEAR],
                    rot1: [r1.x, r1.y, r1.z, l.range.max(SHADOW_NEAR * 2.0)],
                    rot2: [r2.x, r2.y, r2.z, self.tiles.tan()],
                };
            }
            let held = slot.is_some() && l.shadow.is_some_and(|sh| sh.people);
            let (kind, dir_w, inner) = match l.kind {
                LightKind::Point => (0.0, -2.0, 1.0),
                LightKind::Spot {
                    inner_cos,
                    outer_cos,
                } => (1.0, outer_cos, inner_cos),
            };
            gpu.push(LocalLightU {
                pos_range: l.position.extend(l.range).into(),
                color: (l.color * l.intensity).extend(kind).into(),
                dir: l.direction.normalize_or_zero().extend(dir_w).into(),
                params: [
                    inner,
                    l.radius,
                    slot.map(|s| s as f32).unwrap_or(-1.0),
                    (l.layers | if held { HOLDS_PEOPLE } else { 0 }) as f32,
                ],
            });
            spheres.push(view.transform_point3(l.position).extend(l.range));
        }
        if !gpu.is_empty() {
            queue.write_buffer(&self.lights_buf, 0, bytemuck::cast_slice(&gpu));
            queue.write_buffer(
                &self.spheres_buf,
                0,
                bytemuck::cast_slice::<Vec4, u8>(&spheres),
            );
        }
        queue.write_buffer(&self.slots_buf, 0, bytemuck::cast_slice(&slot_data));
        let ty = (fov_y * 0.5).tan();
        queue.write_buffer(
            &self.cluster_params,
            0,
            bytemuck::bytes_of(&ClusterParamsU {
                grid: [CLUSTERS.0, CLUSTERS.1, CLUSTERS.2, gpu.len() as u32],
                depth: [
                    CLUSTER_NEAR,
                    CLUSTER_FAR,
                    (CLUSTER_FAR / CLUSTER_NEAR).ln(),
                    MAX_PER_CLUSTER as f32,
                ],
                proj: [ty * aspect, ty, 0.0, 0.0],
            }),
        );
        queue.write_buffer(
            &self.grid_buf,
            0,
            bytemuck::bytes_of(&LightGridU {
                grid: [CLUSTERS.0, CLUSTERS.1, CLUSTERS.2, MAX_PER_CLUSTER],
                depth: [
                    CLUSTER_NEAR,
                    CLUSTER_FAR,
                    CLUSTERS.2 as f32 / (CLUSTER_FAR / CLUSTER_NEAR).ln(),
                    self.tiles.per_row() as f32,
                ],
                tile: [
                    (width as f32 / CLUSTERS.0 as f32).ceil(),
                    (height as f32 / CLUSTERS.1 as f32).ceil(),
                    1.0 / ATLAS_SIZE as f32,
                    self.tiles.softest,
                ],
                origin: [
                    origin.0,
                    origin.1,
                    bodies_shading as f32,
                    SHADOW_SLOTS as f32,
                ],
            }),
        );
        // Every face's matrix at its stride, in one write.
        if !faces.is_empty() {
            let stride = FACE_UNIFORM_STRIDE as usize;
            let mut bytes = vec![0u8; faces.len() * stride];
            for (f, at) in faces.iter().zip(bytes.chunks_exact_mut(stride)) {
                let m = f.view_proj.to_cols_array_2d();
                at[..64].copy_from_slice(bytemuck::bytes_of(&m));
            }
            queue.write_buffer(&self.face_uniforms, 0, &bytes);
        }
        LightFrame {
            faces,
            lights: gpu.len() as u32,
            shadowed,
            dropped,
        }
    }

    pub fn build_clusters(&self, enc: &mut wgpu::CommandEncoder, timer: &crate::timing::GpuTimer) {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("light clusters"),
            timestamp_writes: timer.compute("light clusters"),
        });
        pass.set_pipeline(&self.cluster_pipeline);
        pass.set_bind_group(0, &self.cluster_group, &[]);
        pass.dispatch_workgroups(
            CLUSTERS.0.div_ceil(4),
            CLUSTERS.1.div_ceil(4),
            CLUSTERS.2.div_ceil(4),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_bulb_is_orange_and_daylight_is_white() {
        let warm = kelvin(2900.0);
        assert!(warm.x == 1.0 && warm.y < 0.6 && warm.z < warm.y, "{warm:?}");
        let day = kelvin(6500.0);
        assert!(day.min_element() > 0.9, "{day:?}");
    }

    #[test]
    fn faces_cover_every_direction_once() {
        // Each direction's major axis picks one face, whose forward it lies within.
        for d in [
            Vec3::X,
            Vec3::NEG_Y,
            Vec3::new(0.3, 0.2, -0.9),
            Vec3::new(-0.6, 0.7, 0.1),
        ] {
            let a = d.abs();
            let face = if a.x >= a.y && a.x >= a.z {
                if d.x > 0.0 {
                    0
                } else {
                    1
                }
            } else if a.y >= a.z {
                if d.y > 0.0 {
                    2
                } else {
                    3
                }
            } else if d.z > 0.0 {
                4
            } else {
                5
            };
            let m = face_matrix(Tiles::PLAIN, Vec3::ZERO, Quat::IDENTITY, face, 10.0);
            let c = m * (d * 3.0).extend(1.0);
            let ndc = c.truncate() / c.w;
            assert!(
                ndc.x.abs() <= 1.0 && ndc.y.abs() <= 1.0 && (0.0..=1.0).contains(&ndc.z),
                "{d:?} {ndc:?}"
            );
            // The shader's own projection of the same direction agrees.
            let (f, u) = FACES[face];
            let r = f.cross(u);
            let dist = (d * 3.0).dot(f);
            let tan = Tiles::PLAIN.tan();
            let sx = (d * 3.0).dot(r) / (dist * tan);
            let sy = (d * 3.0).dot(u) / (dist * tan);
            assert!(
                (sx - ndc.x).abs() < 1e-4 && (sy - ndc.y).abs() < 1e-4,
                "{d:?}"
            );
            let (n, fr) = (SHADOW_NEAR, 10.0);
            let depth = fr / (fr - n) - n * fr / ((fr - n) * dist);
            assert!((depth - ndc.z).abs() < 1e-4);
        }
    }

    #[test]
    fn two_lights_of_one_lamp_share_its_shadow() {
        let light = |id, x: f32, shadowed: bool| LocalLight {
            id,
            kind: LightKind::Point,
            position: Vec3::X * x,
            direction: Vec3::NEG_Y,
            color: Vec3::ONE,
            intensity: 1.0,
            range: 6.0,
            radius: 0.1,
            shadow: shadowed.then_some(LightShadow {
                frame: Quat::IDENTITY,
                version: 1,
                people: false,
            }),
            layers: 1,
            bounces: true,
        };
        let lights = [
            light(0, 1.0, true),
            light(1, 1.0, true),
            light(2, 2.0, false),
            light(3, 3.0, true),
            light(4, 4.0, true),
            light(5, 3.0, true),
        ];
        assert_eq!(
            shadow_casters(&lights, 0..lights.len(), 2),
            [(0, 0), (1, 0), (3, 3), (5, 3)],
            "two places' shadows, each for every light there"
        );
        assert!(shadow_casters(&lights, 0..lights.len(), 0).is_empty());
    }

    #[test]
    fn slots_fit_the_atlas() {
        assert_eq!(Tiles::PLAIN.slots(), SHADOW_SLOTS);
        for (size, slots) in [(0, 42), (256, 42), (512, 10), (1024, 2), (4096, 2)] {
            let tiles = Tiles::of(size);
            assert_eq!(tiles.slots(), slots, "{size}");
            let (x, y, s) = tiles.rect(slots - 1, 5);
            assert!(x + s <= ATLAS_SIZE && y + s <= ATLAS_SIZE, "{size}");
        }
    }
}
