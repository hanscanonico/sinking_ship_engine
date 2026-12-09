//! The screen-space indirect light (ADR 0036): GTAO with bent normals (`gtao.rs`), reflections
//! (`ssr.rs`), one bounce of diffuse light (`ssgi.rs`) and contact shadows (`contact.rs`), worked
//! out between the depth prepass and the lit pass, which reads them where it lays its ambient
//! light (`indirect.wgsl`). What they share is here: the settings, their uniform, the
//! nearest-depth pyramid built from the prepass's depth, and the history, the last frame's HDR
//! colour with its mips, which the reflections and the bounce read where their rays meet the
//! scene (reprojected by the last frame's camera, checked against the distance it held).
//!
//! Nothing in it changes from frame to frame but what it is drawn from: its noise is a fixed 4x4
//! pattern its blurs take out, so a still view stays still with no temporal filter, and the same
//! frames give the same pictures.

use crate::timing::GpuTimer;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::lights::LocalLight;
use crate::{contact, gtao, ssgi, ssr};

/// The prepass's normal target: the shading normal folded onto an octahedron (rg), the
/// roughness (b), 1 inside her (a).
pub(crate) const NORMAL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
const HIZ_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
const HISTORY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The history's mips at most: down to a 17th of the screen, as far as a ray's cone reads.
pub(crate) const HISTORY_MIPS: u32 = 7;

/// How much the screen-space indirect light costs: how many slices, steps and rays it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum IndirectQuality {
    Low,
    Medium,
    #[default]
    High,
}

/// The screen-space indirect light (ADR 0036): its cost, and which of its parts are on. Read
/// every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IndirectSettings {
    pub quality: IndirectQuality,
    /// Ground-truth ambient occlusion and the specular occlusion of its bent normals.
    pub ao: bool,
    /// Screen-space reflections.
    pub reflections: bool,
    /// One bounce of diffuse light from the screen.
    pub bounce: bool,
    /// Short shadows where things touch, toward the sun and the nearest strong lamp.
    pub contact_shadows: bool,
    /// The screen's reflections on water in the transparent pass too, where `reflections` are on
    /// (ADR 0063).
    pub transparent_reflections: bool,
}

impl Default for IndirectSettings {
    fn default() -> Self {
        Self {
            quality: IndirectQuality::High,
            ao: true,
            reflections: true,
            bounce: true,
            contact_shadows: true,
            transparent_reflections: true,
        }
    }
}

impl IndirectSettings {
    /// Every part off: the occlusion 1, no reflection or bounce, no contact shadow.
    pub fn off() -> Self {
        Self {
            ao: false,
            reflections: false,
            bounce: false,
            contact_shadows: false,
            transparent_reflections: false,
            ..Self::default()
        }
    }

    /// Whether the history is drawn: something reads it.
    pub(crate) fn reads_history(&self) -> bool {
        self.reflections || self.bounce
    }
}

/// What a quality takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tier {
    /// GTAO's slices of the hemisphere, and its steps along each side of a slice.
    pub ao_slices: u32,
    pub ao_steps: u32,
    /// The most steps a reflection's ray takes through the pyramid.
    pub ssr_steps: u32,
    /// The bounce's rays a half-size pixel, the most steps each takes, and its blurs.
    pub gi_rays: u32,
    pub gi_steps: u32,
    pub gi_blurs: u32,
    /// The steps of a contact shadow's march.
    pub contact_steps: u32,
}

impl IndirectQuality {
    pub(crate) fn tier(self) -> Tier {
        match self {
            IndirectQuality::Low => Tier {
                ao_slices: 2,
                ao_steps: 3,
                ssr_steps: 32,
                gi_rays: 2,
                gi_steps: 12,
                gi_blurs: 2,
                contact_steps: 8,
            },
            IndirectQuality::Medium => Tier {
                ao_slices: 2,
                ao_steps: 4,
                ssr_steps: 48,
                gi_rays: 3,
                gi_steps: 16,
                gi_blurs: 4,
                contact_steps: 12,
            },
            IndirectQuality::High => Tier {
                ao_slices: 3,
                ao_steps: 4,
                ssr_steps: 64,
                gi_rays: 4,
                gi_steps: 20,
                gi_blurs: 4,
                contact_steps: 16,
            },
        }
    }
}

/// The mips of a full chain down to one texel for a `w` x `h` texture.
pub(crate) fn mip_count(w: u32, h: u32) -> u32 {
    32 - w.max(h).max(1).leading_zeros()
}

/// The size of mip `level` of a `w` x `h` texture, as wgpu makes it.
#[cfg(test)]
pub(crate) fn mip_size(w: u32, h: u32, level: u32) -> (u32, u32) {
    ((w >> level).max(1), (h >> level).max(1))
}

/// The half-size targets' size: every full-size pixel 2q (and its right and lower neighbour)
/// has its half-size texel q.
pub(crate) fn half_size(w: u32, h: u32) -> (u32, u32) {
    (w.div_ceil(2).max(1), h.div_ceil(2).max(1))
}

/// screen.wgsl's `ScreenU`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(crate) struct ScreenU {
    pub prev_view_proj: [[f32; 4]; 4],
    pub lens: [f32; 4],
    pub size: [f32; 4],
    pub prev_eye: [f32; 4],
    pub counts: [f32; 4],
    pub steps: [f32; 4],
    pub on: [f32; 4],
    pub ao: [f32; 4],
    pub ssr: [f32; 4],
    pub gi: [f32; 4],
    pub contact: [f32; 4],
    pub lamp: [f32; 4],
    pub clear: [f32; 4],
}

/// What a frame's uniform is packed from.
pub(crate) struct FrameView {
    pub proj: Mat4,
    pub size: (u32, u32),
    /// The lamp contact shadows are cast from.
    pub lamp: Option<Vec3>,
    /// The last frame's view-projection and eye, when its history may be read.
    pub prev: Option<(Mat4, Vec3)>,
}

/// The uniform of a frame drawn with `s` as `f` sees it.
pub(crate) fn pack(s: &IndirectSettings, f: &FrameView) -> ScreenU {
    let t = s.quality.tier();
    let (w, h) = f.size;
    let (hw, hh) = half_size(w, h);
    let on = |b: bool, k: f32| if b { k } else { 0.0 };
    let (prev_vp, prev_eye, valid) = match (f.prev, s.reads_history()) {
        (Some((vp, eye)), true) => (vp, eye, 1.0),
        _ => (Mat4::IDENTITY, Vec3::ZERO, 0.0),
    };
    ScreenU {
        prev_view_proj: prev_vp.to_cols_array_2d(),
        lens: [
            1.0 / f.proj.x_axis.x,
            1.0 / f.proj.y_axis.y,
            f.proj.z_axis.z,
            f.proj.w_axis.z,
        ],
        size: [w as f32, h as f32, hw as f32, hh as f32],
        prev_eye: prev_eye.extend(valid).into(),
        counts: [
            mip_count(w, h) as f32,
            HISTORY_MIPS.min(mip_count(w, h)) as f32,
            t.ao_slices as f32,
            t.ao_steps as f32,
        ],
        steps: [
            t.ssr_steps as f32,
            t.gi_rays as f32,
            t.gi_steps as f32,
            t.contact_steps as f32,
        ],
        on: [
            on(s.ao, gtao::AO_STRENGTH),
            on(s.reflections, ssr::SSR_STRENGTH),
            on(s.bounce, ssgi::GI_STRENGTH),
            on(s.contact_shadows, contact::CONTACT_STRENGTH),
        ],
        ao: [gtao::AO_RADIUS, gtao::AO_FALLOFF, gtao::AO_POWER, 0.0],
        ssr: [
            ssr::SSR_THICKNESS,
            ssr::SSR_THICKNESS_PER_M,
            ssr::SSR_MAX_ROUGHNESS,
            ssr::SSR_FADE_FROM,
        ],
        gi: [
            ssgi::GI_REACH,
            ssgi::GI_THICKNESS,
            ssgi::GI_FIRST_MIP,
            ssgi::PROBE_IRRADIANCE,
        ],
        contact: [
            contact::CONTACT_SUN_REACH,
            contact::CONTACT_LAMP_REACH,
            contact::CONTACT_THICKNESS,
            contact::CONTACT_LIFT,
        ],
        lamp: match f.lamp {
            Some(p) if s.contact_shadows => p.extend(1.0).into(),
            _ => [0.0; 4],
        },
        clear: [
            on(
                s.reflections && s.transparent_reflections,
                ssr::SSR_STRENGTH,
            ),
            0.0,
            0.0,
            0.0,
        ],
    }
}

/// How near the eye a lamp may be and still cast the contact shadows, metres. A light at the eye
/// (a fill carried with it) throws every shadow straight back behind what casts it, out of
/// sight, and its march toward the lamp runs along the view, not across the screen: it only
/// blackens a ragged rim round whatever is near the eye.
pub(crate) const CONTACT_LAMP_OFF_EYE: f32 = 0.5;

/// The lamp a frame's contact shadows are cast from: of the lamps whose reach holds the eye, the
/// one whose light there is strongest (candela times its brightest channel over the square of
/// its distance, no nearer than a metre); the first of equals. None with no lamp in reach. A
/// lamp within `CONTACT_LAMP_OFF_EYE` of the eye is passed over.
pub(crate) fn contact_lamp(lights: &[LocalLight], eye: Vec3) -> Option<Vec3> {
    let mut best: Option<(f32, Vec3)> = None;
    for l in lights {
        let d2 = (l.position - eye).length_squared();
        if l.intensity <= 0.0
            || d2 >= l.range * l.range
            || d2 < CONTACT_LAMP_OFF_EYE * CONTACT_LAMP_OFF_EYE
        {
            continue;
        }
        let strength = l.intensity * l.color.max_element() / d2.max(1.0);
        if best.is_none_or(|(b, _)| strength > b) {
            best = Some((strength, l.position));
        }
    }
    best.map(|(_, p)| p)
}

/// One texture, its view of every mip and a view of each.
pub(crate) struct Chain {
    pub view: wgpu::TextureView,
    pub mips: Vec<wgpu::TextureView>,
}

/// A 2D target of `mips` mips.
pub(crate) fn chain(
    device: &wgpu::Device,
    label: &str,
    (w, h): (u32, u32),
    format: wgpu::TextureFormat,
    mips: u32,
) -> Chain {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mips = (0..mips)
        .map(|m| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: m,
                mip_level_count: Some(1),
                ..Default::default()
            })
        })
        .collect();
    Chain {
        view: texture.create_view(&Default::default()),
        mips,
    }
}

/// A one-mip target.
pub(crate) fn target(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    chain(device, label, size, format, 1).view
}

/// What every screen pass's bind group holds beside its own input and numbers.
pub(crate) struct Common<'a> {
    pub globals: &'a wgpu::Buffer,
    pub exposure: &'a wgpu::Buffer,
    pub uniform: &'a wgpu::Buffer,
    pub hiz: &'a wgpu::TextureView,
    pub normal: &'a wgpu::TextureView,
    pub history_exposure: &'a wgpu::Buffer,
}

/// The screen passes' layout, sampler and pipeline-making.
pub(crate) struct Kit {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
}

impl Kit {
    fn new(device: &wgpu::Device) -> Kit {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let float = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen pass"),
            entries: &[
                crate::uniform_entry(0, frag),
                crate::storage_entry(6, frag),
                crate::uniform_entry(15, frag),
                float(20, false),
                float(30, true),
                float(31, true),
                crate::sampler_entry(34, wgpu::SamplerBindingType::Filtering),
                crate::storage_entry(35, frag),
                crate::uniform_entry(36, frag),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("screen pass"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("screen pass"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Kit {
            layout,
            pipeline_layout,
            sampler,
        }
    }

    /// A screen pass's module, whose root is the shader file `name` (it imports screen_pass.wgsl).
    pub fn module(&self, device: &wgpu::Device, label: &str, name: &str) -> wgpu::ShaderModule {
        crate::shader(device, label, name)
    }

    /// A fullscreen pipeline of `module`'s fragment stage `entry` writing `format`.
    pub fn pipeline(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        entry: &str,
        format: wgpu::TextureFormat,
    ) -> wgpu::RenderPipeline {
        fullscreen(device, &self.pipeline_layout, module, entry, format)
    }

    /// A pass's bind group: `c`, `input` and its numbers `params`.
    pub fn group(
        &self,
        device: &wgpu::Device,
        c: &Common,
        input: &wgpu::TextureView,
        params: [f32; 4],
    ) -> wgpu::BindGroup {
        let params = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("screen pass params"),
            contents: bytemuck::cast_slice(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let view = |binding, v| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(v),
        };
        fn buffer(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            }
        }
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen pass"),
            layout: &self.layout,
            entries: &[
                buffer(0, c.globals),
                buffer(6, c.exposure),
                buffer(15, c.uniform),
                view(20, c.hiz),
                view(30, c.normal),
                view(31, input),
                wgpu::BindGroupEntry {
                    binding: 34,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                buffer(35, c.history_exposure),
                buffer(36, &params),
            ],
        })
    }
}

fn fullscreen(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_full"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// One fullscreen pass into `target`, or only its clear to `clear` with no draw.
pub(crate) fn run(
    enc: &mut wgpu::CommandEncoder,
    timer: &GpuTimer,
    label: &'static str,
    target: &wgpu::TextureView,
    draw: Option<(&wgpu::RenderPipeline, &wgpu::BindGroup)>,
    clear: wgpu::Color,
) {
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: wgpu::StoreOp::Store,
            },
        })],
        timestamp_writes: timer.render(label),
        ..Default::default()
    });
    if let Some((pipe, group)) = draw {
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// The frame's own views the screen passes read and write.
pub(crate) struct FrameViews<'a> {
    pub globals: &'a wgpu::Buffer,
    pub exposure: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub normal: &'a wgpu::TextureView,
    pub hdr: &'a wgpu::TextureView,
}

/// What is rebuilt with the screen's size.
struct Sized {
    hiz: Chain,
    hiz_first: wgpu::BindGroup,
    hiz_down: Vec<wgpu::BindGroup>,
    history: Chain,
    history_first: wgpu::BindGroup,
    history_down: Vec<wgpu::BindGroup>,
    gtao: gtao::Gtao,
    ssr: ssr::Ssr,
    ssgi: ssgi::Ssgi,
    contact: contact::Contact,
}

/// The pipelines each part makes once, whatever the screen's size.
struct Pipes {
    hiz_first_layout: wgpu::BindGroupLayout,
    hiz_down_layout: wgpu::BindGroupLayout,
    hiz_first: wgpu::RenderPipeline,
    hiz_down: wgpu::RenderPipeline,
    history_first: wgpu::RenderPipeline,
    history_down: wgpu::RenderPipeline,
    gtao: gtao::Pipes,
    ssr: ssr::Pipes,
    ssgi: ssgi::Pipes,
    contact: contact::Pipes,
}

pub(crate) struct ScreenGpu {
    kit: Kit,
    pipes: Pipes,
    sized: Sized,
    /// screen.wgsl's `ss`, written each frame.
    pub uniform: wgpu::Buffer,
    /// The pre-exposure the history was drawn with, copied from the exposure's state as it is
    /// drawn.
    history_exposure: wgpu::Buffer,
    /// The last frame's view-projection and eye, when it drew the history.
    prev: Option<(Mat4, Vec3)>,
    size: (u32, u32),
}

impl ScreenGpu {
    pub fn new(device: &wgpu::Device, f: &FrameViews, size: (u32, u32)) -> ScreenGpu {
        let kit = Kit::new(device);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen"),
            size: std::mem::size_of::<ScreenU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let history_exposure = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("history exposure"),
            contents: bytemuck::cast_slice(&[1.0f32, 0.0, 0.0, 0.0]),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let frag = wgpu::ShaderStages::FRAGMENT;
        let hiz_first_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hiz first"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 33,
                visibility: frag,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Depth,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let hiz_down_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hiz down"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 32,
                visibility: frag,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let hiz_module = crate::shader(device, "hiz", "hiz");
        let hiz_pipe = |layout: &wgpu::BindGroupLayout, entry: &str| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("hiz"),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            fullscreen(device, &pl, &hiz_module, entry, HIZ_FORMAT)
        };
        let hiz_first = hiz_pipe(&hiz_first_layout, "fs_first");
        let hiz_down = hiz_pipe(&hiz_down_layout, "fs_down");
        let history_module = kit.module(device, "history", "history");
        let pipes = Pipes {
            hiz_first,
            hiz_down,
            history_first: kit.pipeline(
                device,
                &history_module,
                "fs_history_first",
                HISTORY_FORMAT,
            ),
            history_down: kit.pipeline(device, &history_module, "fs_history_down", HISTORY_FORMAT),
            gtao: gtao::Pipes::new(device, &kit),
            ssr: ssr::Pipes::new(device, &kit),
            ssgi: ssgi::Pipes::new(device, &kit),
            contact: contact::Pipes::new(device, &kit),
            hiz_first_layout,
            hiz_down_layout,
        };
        let sized = Self::sized(device, &kit, &pipes, &uniform, &history_exposure, f, size);
        ScreenGpu {
            kit,
            pipes,
            sized,
            uniform,
            history_exposure,
            prev: None,
            size,
        }
    }

    fn sized(
        device: &wgpu::Device,
        kit: &Kit,
        pipes: &Pipes,
        uniform: &wgpu::Buffer,
        history_exposure: &wgpu::Buffer,
        f: &FrameViews,
        (w, h): (u32, u32),
    ) -> Sized {
        let hiz = chain(device, "hiz", (w, h), HIZ_FORMAT, mip_count(w, h));
        let hiz_first = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hiz first"),
            layout: &pipes.hiz_first_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 33,
                resource: wgpu::BindingResource::TextureView(f.depth),
            }],
        });
        let hiz_down = hiz.mips[..hiz.mips.len() - 1]
            .iter()
            .map(|above| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("hiz down"),
                    layout: &pipes.hiz_down_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 32,
                        resource: wgpu::BindingResource::TextureView(above),
                    }],
                })
            })
            .collect();
        let history = chain(
            device,
            "history",
            (w, h),
            HISTORY_FORMAT,
            HISTORY_MIPS.min(mip_count(w, h)),
        );
        let c = Common {
            globals: f.globals,
            exposure: f.exposure,
            uniform,
            hiz: &hiz.view,
            normal: f.normal,
            history_exposure,
        };
        let history_first = kit.group(device, &c, f.hdr, [0.0; 4]);
        let history_down = history.mips[..history.mips.len() - 1]
            .iter()
            .map(|above| kit.group(device, &c, above, [0.0; 4]))
            .collect();
        let half = half_size(w, h);
        Sized {
            gtao: gtao::Gtao::new(device, kit, &c, half),
            ssr: ssr::Ssr::new(device, kit, &c, &history.view, half),
            ssgi: ssgi::Ssgi::new(device, kit, &c, &history.view, half),
            contact: contact::Contact::new(device, kit, &c, (w, h)),
            hiz,
            hiz_first,
            hiz_down,
            history,
            history_first,
            history_down,
        }
    }

    /// Rebuilds what follows the screen's size; the next frame reads no history.
    pub fn resize(&mut self, device: &wgpu::Device, f: &FrameViews, size: (u32, u32)) {
        self.sized = Self::sized(
            device,
            &self.kit,
            &self.pipes,
            &self.uniform,
            &self.history_exposure,
            f,
            size,
        );
        self.size = size;
        self.prev = None;
    }

    /// The nearest-depth pyramid (all mips), for the lit pass.
    pub fn hiz_view(&self) -> &wgpu::TextureView {
        &self.sized.hiz.view
    }

    pub fn gtao_view(&self) -> &wgpu::TextureView {
        self.sized.gtao.view()
    }

    pub fn ssr_view(&self) -> &wgpu::TextureView {
        self.sized.ssr.view()
    }

    pub fn ssgi_view(&self) -> &wgpu::TextureView {
        self.sized.ssgi.view()
    }

    pub fn contact_view(&self) -> &wgpu::TextureView {
        self.sized.contact.view()
    }

    /// Writes a frame's uniform: `proj` its projection, `lights` the lamps set, `eye` where it
    /// looks from.
    pub fn prepare(
        &self,
        queue: &wgpu::Queue,
        s: &IndirectSettings,
        proj: Mat4,
        eye: Vec3,
        lights: &[LocalLight],
    ) {
        let u = pack(
            s,
            &FrameView {
                proj,
                size: self.size,
                lamp: contact_lamp(lights, eye),
                prev: self.prev,
            },
        );
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// The next frame reads no history (a cut: the last frame's colour is of somewhere else).
    pub fn forget(&mut self) {
        self.prev = None;
    }

    /// After a frame is recorded: the next reads its history when it drew one.
    pub fn advance(&mut self, s: &IndirectSettings, view_proj: Mat4, eye: Vec3) {
        self.prev = s.reads_history().then_some((view_proj, eye));
    }

    /// The step after the depth prepass: the pyramid, then GTAO, the reflections, the bounce
    /// and the contact shadows (each cleared to none when off, or the reflections and the
    /// bounce with no history to read).
    pub fn encode(&self, enc: &mut wgpu::CommandEncoder, s: &IndirectSettings, timer: &GpuTimer) {
        let z = &self.sized;
        let black = wgpu::Color::TRANSPARENT;
        run(
            enc,
            timer,
            "hiz",
            &z.hiz.mips[0],
            Some((&self.pipes.hiz_first, &z.hiz_first)),
            black,
        );
        for (m, group) in z.hiz_down.iter().enumerate() {
            run(
                enc,
                timer,
                "hiz",
                &z.hiz.mips[m + 1],
                Some((&self.pipes.hiz_down, group)),
                black,
            );
        }
        let t = s.quality.tier();
        let history = self.prev.is_some();
        z.gtao.encode(enc, timer, &self.pipes.gtao, s.ao);
        z.ssr
            .encode(enc, timer, &self.pipes.ssr, s.reflections && history);
        z.ssgi.encode(
            enc,
            timer,
            &self.pipes.ssgi,
            s.bounce && history,
            t.gi_blurs,
        );
        z.contact
            .encode(enc, timer, &self.pipes.contact, s.contact_shadows);
    }

    /// The frame's last step: its HDR colour and distances into the history and down its mips,
    /// and the pre-exposure it was drawn with, when anything reads it.
    pub fn encode_history(
        &self,
        enc: &mut wgpu::CommandEncoder,
        s: &IndirectSettings,
        exposure: &wgpu::Buffer,
        timer: &GpuTimer,
    ) {
        if !s.reads_history() {
            return;
        }
        let z = &self.sized;
        let black = wgpu::Color::TRANSPARENT;
        run(
            enc,
            timer,
            "history",
            &z.history.mips[0],
            Some((&self.pipes.history_first, &z.history_first)),
            black,
        );
        for (m, group) in z.history_down.iter().enumerate() {
            run(
                enc,
                timer,
                "history",
                &z.history.mips[m + 1],
                Some((&self.pipes.history_down, group)),
                black,
            );
        }
        enc.copy_buffer_to_buffer(exposure, 0, &self.history_exposure, 0, 16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lights::LightKind;

    #[test]
    fn a_pyramid_reaches_one_texel_halving_each_mip() {
        assert_eq!(mip_count(1920, 1080), 11);
        assert_eq!(mip_count(1, 1), 1);
        assert_eq!(mip_count(1024, 1), 11);
        let (w, h) = (1920, 1080);
        let last = mip_count(w, h) - 1;
        assert_eq!(mip_size(w, h, last), (1, 1));
        assert_eq!(mip_size(w, h, 3), (240, 135));
        assert_eq!(mip_size(w, h, 4), (120, 67));
        for m in 1..=last {
            let (a, b) = (mip_size(w, h, m - 1), mip_size(w, h, m));
            assert_eq!(b, ((a.0 / 2).max(1), (a.1 / 2).max(1)), "mip {m}");
        }
    }

    #[test]
    fn every_full_pixel_has_its_half_texel() {
        for (w, h) in [(1920, 1080), (1281, 721), (1, 1), (3, 2)] {
            let (hw, hh) = half_size(w, h);
            assert!((w - 1) / 2 < hw && (h - 1) / 2 < hh, "{w}x{h}");
            assert!(
                hw * 2 - 1 <= w && hh * 2 - 1 <= h,
                "no texel past the screen"
            );
        }
    }

    fn frame(prev: Option<(Mat4, Vec3)>) -> FrameView {
        FrameView {
            proj: glam::camera::rh::proj::directx::perspective_infinite_reverse(
                70f32.to_radians(),
                16.0 / 9.0,
                0.05,
            ),
            size: (1920, 1080),
            lamp: Some(Vec3::new(1.0, 2.0, 3.0)),
            prev,
        }
    }

    /// The lens terms give back a point's distance from its depth, and its place across.
    #[test]
    fn the_lens_undoes_the_projection() {
        let f = frame(None);
        let u = pack(&IndirectSettings::default(), &f);
        for p in [Vec3::new(0.3, -0.2, -2.0), Vec3::new(-4.0, 1.0, -37.0)] {
            let c = f.proj * p.extend(1.0);
            let d = c.z / c.w;
            let dist = u.lens[3] / (d + u.lens[2]);
            assert!((dist - -p.z).abs() < 1e-3 * -p.z, "{dist} for {p}");
            let x_ndc = c.x / c.w;
            assert!((x_ndc * u.lens[0] * dist - p.x).abs() < 1e-4);
            let y_ndc = c.y / c.w;
            assert!((y_ndc * u.lens[1] * dist - p.y).abs() < 1e-4);
        }
        assert_eq!(u.size, [1920.0, 1080.0, 960.0, 540.0]);
        assert_eq!(u.counts[0], 11.0);
        assert_eq!(u.counts[1], HISTORY_MIPS as f32);
    }

    #[test]
    fn the_history_is_read_only_when_last_frame_drew_it_and_something_reads_it() {
        let prev = Some((Mat4::from_translation(Vec3::X), Vec3::Y));
        let on = pack(&IndirectSettings::default(), &frame(prev));
        assert_eq!(on.prev_eye, [0.0, 1.0, 0.0, 1.0]);
        assert_eq!(
            on.prev_view_proj,
            Mat4::from_translation(Vec3::X).to_cols_array_2d()
        );
        let none = pack(&IndirectSettings::default(), &frame(None));
        assert_eq!(none.prev_eye[3], 0.0);
        let unread = IndirectSettings {
            reflections: false,
            bounce: false,
            ..Default::default()
        };
        assert_eq!(pack(&unread, &frame(prev)).prev_eye[3], 0.0);
    }

    #[test]
    fn a_part_turned_off_shows_nothing_and_casts_from_no_lamp() {
        let u = pack(&IndirectSettings::off(), &frame(None));
        assert_eq!(u.on, [0.0; 4]);
        assert_eq!(u.lamp, [0.0; 4]);
        let all = pack(&IndirectSettings::default(), &frame(None));
        assert!(all.on.iter().all(|&k| k > 0.0));
        assert_eq!(all.lamp, [1.0, 2.0, 3.0, 1.0]);
        // Water's reflections as strong as the opaque ones, unless either is off.
        assert_eq!((u.clear[0], all.clear[0]), (0.0, all.on[1]));
        let opaque_only = IndirectSettings {
            transparent_reflections: false,
            ..Default::default()
        };
        assert_eq!(pack(&opaque_only, &frame(None)).clear[0], 0.0);
        let unreflected = IndirectSettings {
            reflections: false,
            ..Default::default()
        };
        assert_eq!(pack(&unreflected, &frame(None)).clear[0], 0.0);
    }

    #[test]
    fn a_dearer_quality_takes_no_fewer_samples() {
        let tiers = [
            IndirectQuality::Low.tier(),
            IndirectQuality::Medium.tier(),
            IndirectQuality::High.tier(),
        ];
        for w in tiers.windows(2) {
            let (a, b) = (w[0], w[1]);
            assert!(b.ao_slices * b.ao_steps >= a.ao_slices * a.ao_steps);
            assert!(b.ssr_steps >= a.ssr_steps && b.gi_rays >= a.gi_rays);
            assert!(b.gi_steps >= a.gi_steps && b.contact_steps >= a.contact_steps);
        }
        for t in tiers {
            // The blurs ping-pong between two targets and end in the first.
            assert!(t.gi_blurs.is_multiple_of(2) && t.gi_blurs <= ssgi::MAX_BLURS);
        }
    }

    fn lamp(x: f32, intensity: f32, range: f32) -> LocalLight {
        LocalLight {
            id: x as u64,
            kind: LightKind::Point,
            position: Vec3::new(x, 2.0, 0.0),
            direction: Vec3::NEG_Y,
            color: Vec3::ONE,
            intensity,
            range,
            radius: 0.05,
            shadow: None,
            layers: 1,
        }
    }

    #[test]
    fn the_contact_lamp_is_the_strongest_in_reach_of_the_eye() {
        let eye = Vec3::new(0.0, 1.7, 0.0);
        assert_eq!(contact_lamp(&[], eye), None);
        // Out of reach of the eye, however bright.
        assert_eq!(contact_lamp(&[lamp(20.0, 1e5, 6.0)], eye), None);
        let lights = [
            lamp(4.0, 100.0, 8.0),
            lamp(1.0, 60.0, 8.0),
            lamp(-3.0, 0.0, 8.0),
        ];
        assert_eq!(contact_lamp(&lights, eye), Some(Vec3::new(1.0, 2.0, 0.0)));
        // Of two equals, the first.
        let twins = [lamp(2.0, 50.0, 8.0), lamp(-2.0, 50.0, 8.0)];
        assert_eq!(contact_lamp(&twins, eye), Some(Vec3::new(2.0, 2.0, 0.0)));
        // A light carried at the eye is passed over, however bright: the next is taken.
        let at_eye = LocalLight {
            position: eye,
            ..lamp(0.0, 1e4, 6.0)
        };
        assert_eq!(contact_lamp(&[at_eye], eye), None);
        assert_eq!(
            contact_lamp(&[at_eye, lamp(4.0, 100.0, 8.0)], eye),
            Some(Vec3::new(4.0, 2.0, 0.0))
        );
    }

    /// The uniform as screen.wgsl lays out its `ScreenU` (naga's layout) and as `pack` writes
    /// it: the same size, every member at the same offset.
    #[test]
    fn the_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let module = naga::front::wgsl::parse_str(&crate::wgsl::source("screen"))
            .expect("screen.wgsl parses");
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("ScreenU"))
            .expect("struct ScreenU");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<ScreenU>()
        );
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("ScreenU is a struct");
        };
        let rust = [
            ("prev_view_proj", offset_of!(ScreenU, prev_view_proj)),
            ("lens", offset_of!(ScreenU, lens)),
            ("size", offset_of!(ScreenU, size)),
            ("prev_eye", offset_of!(ScreenU, prev_eye)),
            ("counts", offset_of!(ScreenU, counts)),
            ("steps", offset_of!(ScreenU, steps)),
            ("on", offset_of!(ScreenU, on)),
            ("ao", offset_of!(ScreenU, ao)),
            ("ssr", offset_of!(ScreenU, ssr)),
            ("gi", offset_of!(ScreenU, gi)),
            ("contact", offset_of!(ScreenU, contact)),
            ("lamp", offset_of!(ScreenU, lamp)),
            ("clear", offset_of!(ScreenU, clear)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
    }
}
