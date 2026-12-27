//! Shoal's renderer: forward PBR on wgpu, HDR, TAA, cascaded shadows, a physical sky (ADR 0035).

mod antialias;
mod atmosphere;
mod batch;
mod bind;
mod bodies;
mod camera;
mod capture;
mod cloud_billow;
mod config;
mod contact;
mod cull;
mod debug_view;
mod exposure;
mod foam_veil;
mod frame;
mod frame_group;
mod gpu;
mod gtao;
mod lens;
mod lighting;
mod lights;
mod local;
mod lod;
mod material;
mod mesh;
mod mirror;
mod motion;
pub mod noise;
mod occlusion;
mod ocean;
mod ocean_sim;
pub mod ocean_spectrum;
mod overlay;
mod pipelines;
mod pool;
mod post;
mod prepare;
mod probe;
mod probe_sh;
mod raster;
mod record;
mod ripples;
mod rooms;
mod screen;
mod sea_contact;
mod sea_foam;
mod shaders_kept;
mod shading;
mod shadow;
mod shutter;
mod skinned;
mod slots;
mod speed;
mod splash;
mod sprites;
mod ssgi;
mod ssr;
mod taa;
mod tail;
mod targets;
mod texture;
mod timing;
mod under;
mod upload;
mod upscale;
mod wakes;
mod wet_map;
mod wgsl;

pub use antialias::Antialias;
pub use atmosphere::Atmosphere;
pub use bodies::{BodyShape, Limb, BODY_LIMBS};
pub use camera::Camera;
pub use config::RendererConfig;
pub use debug_view::DebugView;
pub use exposure::{ev100_to_exposure, Exposure, Highlights, WhiteBalance, EXPOSURE_CENTRE_WEIGHT};
pub use gpu::{required_limits, wanted_features, GpuContext, GpuError, GpuInfo, GpuOptions};
pub use lens::Lens;
pub use lighting::{Aurora, Key, Lighting, Soft, SUN_LUX};
pub use lights::{kelvin, lumens_to_candela, LightKind, LightShadow, LocalLight};
pub use local::{LocalExposure, LocalSide};
pub use lod::{simplified, LodSettings, Making as LodMaking};
pub use material::{
    Flow, Ice, MaterialDesc, MaterialExtension, Planking, Plating, Surface, Water, Wear, Window,
};
pub use mesh::{
    AttrFormat, MaterialFactors, MeshData, SkinnedVertex, Vertex, VertexAttr, VertexLayout,
};
pub use mirror::{Mirror, MIRRORS};
pub use ocean::{
    DryBox, FoamPatch, OceanSettings, SeaRing, Wave, MAX_DRY_BOXES, MAX_FOAM_PATCHES,
    MAX_SEA_RINGS, MAX_WAVES,
};
pub use overlay::OverlayTarget;
pub use post::Grade;
pub use probe::{RoomProbe, PROBE_MIPS, PROBE_SIZE};
pub use ripples::{
    ripple_column, RippleDeck, RippleMap, RippleStir, RIPPLE_COLUMNS, RIPPLE_DECKS, RIPPLE_WALL,
};
pub use rooms::{Aperture, Beyond, RoomLight, MAX_APERTURES, MAX_ROOMS};
pub use screen::{IndirectQuality, IndirectSettings};
pub use sea_contact::{HullAfloat, LightsAlong, HULL_LIGHTS, HULL_PAST, HULL_STATIONS};
pub use shaders_kept::keep_shaders;
pub use shading::{Cloth, Eye, Folds, Hair, Pattern, Shading, Skin, Weave};
pub use shoal_jobs::JobPool;
pub use shoal_mesh::{linear_to_srgb, srgb_curve, srgb_to_linear};
pub use skinned::{SkinnedItem, SkinnedMeshHandle};
pub use speed::pass_ms;
pub use splash::{Showing, Splash, SplashBar, SplashDraw, SplashPicture};
pub use sprites::{Sprite, SpriteShape};
pub use taa::PostFx;
pub use timing::{timing_features, GpuSummary, Profile};
pub use under::{Immersion, CLEAR_OF_FACE};
pub use upload::{Added, BcFormat, MeshLevels};
pub use upscale::LEAST_RENDER_SCALE;
pub use wakes::{SeaStir, MAX_STIRS};
pub use wet_map::{WaterRing, WetLayer, WetMap, WATER_RINGS, WET_HIGH, WET_LAYERS, WET_WIDE};
pub use wgsl::broken_shaders;

use std::time::Duration;

use glam::{Mat4, Vec4};

pub(crate) use batch::{Batch, Prepared, DRAW_ARGS_SIZE};
pub(crate) use material::GpuMaterial;
pub(crate) use pipelines::{fullscreen_pipeline, shader};
use targets::Targets;

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SHADOW_SIZE: u32 = 2048;
pub const CASCADES: usize = 4;
const SHADOW_DISTANCE: f32 = 160.0;

slots::handle!(
    /// Stale once its mesh is removed: skipped, counted, a panic in debug (ADR 0016, 0063).
    MeshHandle
);
slots::handle!(
    /// As [`MeshHandle`], for a material.
    MaterialHandle
);
slots::handle!(
    /// As [`MeshHandle`], for a texture.
    TextureHandle
);

/// Bit masks, as HDRP's; the sky barely lights `LAYER_INSIDE` (`Lighting::inside_sky`).
pub const LAYER_OPEN_AIR: u32 = 1;
pub const LAYER_INSIDE: u32 = 2;
/// No sea where this is nearest (Unity: the sea's excluder); [`DryBox`]es narrow it.
pub const LAYER_NO_SEA: u32 = 4;
/// Drawn in the frame, in no mirror's picture: the eye's own arms.
pub const LAYER_NOT_MIRRORED: u32 = 8;
/// Drawn in mirrors' pictures alone: the eye's own body.
pub const LAYER_MIRRORED_ONLY: u32 = 16;
pub(crate) const SEA_MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// Wet up to height `below` (ADR 0016, after Lagarde); with `sea`, a reach over the sea (0048).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wet {
    pub amount: f32,
    pub below: f32,
    pub sea: bool,
}

impl Wet {
    pub const DRY: Wet = Wet {
        amount: 0.0,
        below: 0.0,
        sea: false,
    };

    pub fn all(amount: f32) -> Wet {
        Wet {
            amount,
            below: f32::MAX,
            sea: false,
        }
    }

    /// Up to `reach` metres over the sea drawn, and where the sea has stood on her.
    pub fn sea(amount: f32, reach: f32) -> Wet {
        Wet {
            amount,
            below: reach,
            sea: true,
        }
    }
}

impl Default for Wet {
    fn default() -> Self {
        Wet::DRY
    }
}

/// Over half a pixel, so a wire's run of pixels never breaks up (ADR 0025; pbr.wgsl's too).
pub const WIRE_LEAST_PX: f32 = 0.6;

#[derive(Clone, Copy, Debug)]
pub struct DrawItem {
    pub mesh: MeshHandle,
    pub material: MaterialHandle,
    pub transform: Mat4,
    /// `LAYER_*` bits: which lights reach it, and whether the sky does.
    pub layers: u32,
    pub wet: Wet,
    /// Modelled along +X, corners' y and z off the axis, kept `WIRE_LEAST_PX` wide (ADR 0025).
    pub wire: bool,
}

impl DrawItem {
    pub fn new(mesh: MeshHandle, material: MaterialHandle, transform: Mat4) -> Self {
        Self {
            mesh,
            material,
            transform,
            layers: LAYER_OPEN_AIR,
            wet: Wet::DRY,
            wire: false,
        }
    }

    pub fn with_layers(mut self, layers: u32) -> Self {
        self.layers = layers;
        self
    }

    pub fn with_wet(mut self, wet: Wet) -> Self {
        self.wet = wet;
        self
    }

    pub fn with_wire(mut self, wire: bool) -> Self {
        self.wire = wire;
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub draw_calls: u32,
    pub instances: u32,
    pub triangles: u64,
    /// An item in two cascades counts twice.
    pub shadow_instances: u32,
    pub culled: u32,
    pub lights: u32,
    pub shadowed_lights: u32,
    pub shadow_faces_drawn: u32,
    pub sprites: u32,
    pub sprite_runs: u32,
    /// The depth prepass and the lit pass each; the skinned and the see-through apart (ADR 0051).
    pub camera: PassGeometry,
    pub cascades: [PassGeometry; CASCADES],
    pub faces: PassGeometry,
    pub dropped: Dropped,
    /// Given with a handle since removed: not drawn, and a panic in a debug build (ADR 0063).
    pub stale: u32,
}

/// What was given past the GPU's tables' room (MAX_FOAM_PATCHES, MAX_ROOMS, `MAX_LIGHTS`...).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dropped {
    pub foam_patches: u32,
    pub dry_boxes: u32,
    pub rooms: u32,
    pub apertures: u32,
    pub lights: u32,
}

impl Dropped {
    fn kinds(&self) -> [(&'static str, u32); 5] {
        [
            ("foam patches", self.foam_patches),
            ("dry boxes", self.dry_boxes),
            ("rooms", self.rooms),
            ("room openings", self.apertures),
            ("lights in view", self.lights),
        ]
    }

    /// `warned` keeps which kinds were logged.
    fn warn_once(&self, warned: &mut [bool; 5]) {
        for ((kind, n), warned) in self.kinds().into_iter().zip(warned) {
            if n > 0 && !*warned {
                *warned = true;
                log::warn!("shoal_render: {n} {kind} left out, past what the GPU's tables hold");
            }
        }
    }
}

/// Corners counted at each instance's level: those its triangles use, the vertex work at best.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassGeometry {
    pub instances: u32,
    pub batches: u32,
    pub triangles: u64,
    pub vertices: u64,
    /// Instances drawn coarser than LOD0; `left_out` too small to draw.
    pub coarser: u32,
    pub left_out: u32,
}

impl FrameStats {
    fn add_drawn(&mut self, o: &FrameStats) {
        self.draw_calls += o.draw_calls;
        self.instances += o.instances;
        self.triangles += o.triangles;
        self.sprites += o.sprites;
        self.sprite_runs += o.sprite_runs;
    }
}

pub(crate) struct GpuMesh {
    pub(crate) vertices: wgpu::Buffer,
    pub(crate) indices: wgpu::Buffer,
    /// Where its indices start: a pooled mesh's, or a part's ([`Renderer::add_mesh_parts`]).
    pub(crate) first_index: u32,
    pub(crate) index_count: u32,
    /// Where its corners start in its vertex buffer: 0 but in the pool (ADR 0047).
    pub(crate) base_vertex: i32,
}

/// `bounds` in its own space.
pub(crate) struct MeshSlot {
    pub(crate) gpu: GpuMesh,
    pub(crate) triangles: u32,
    pub(crate) bounds: Vec4,
    pub(crate) room: slots::Room,
    /// Its place in the mesh pool (`MeshPool::release` when it goes) and the pool's page.
    pub(crate) pooled: Option<(slots::Key, u32)>,
    /// ADR 0051: LOD0 its `gpu` range; `depth` welded by position, for depth-only passes.
    pub(crate) chain: lod::Chain,
    pub(crate) depth: lod::Chain,
}

impl MeshSlot {
    /// The depth chain's with `lod::DEPTH`.
    pub(crate) fn chain_of(&self, lod: u8) -> &lod::Chain {
        if lod & lod::DEPTH != 0 {
            &self.depth
        } else {
            &self.chain
        }
    }

    pub(crate) fn range(&self, lod: u8) -> (u32, u32) {
        let l = self.chain_of(lod).level(lod);
        (l.first_index, l.index_count)
    }
}

pub(crate) struct GpuTexture {
    pub(crate) view: wgpu::TextureView,
}

/// Meshes, materials and textures by handle; a removed one's slot is taken again (ADR 0016).
pub(crate) struct SceneTables {
    pub(crate) meshes: slots::Slots<MeshSlot>,
    pub(crate) materials: slots::Slots<GpuMaterial>,
    pub(crate) textures: slots::Slots<GpuTexture>,
    pub(crate) default_white: TextureHandle,
    pub(crate) default_normal: TextureHandle,
    /// Open, no edge, no hollow: bound for a material with no wear.
    pub(crate) default_wear: TextureHandle,
    /// Static meshes sub-allocated in a few large buffers (ADR 0047).
    pub(crate) mesh_pool: pool::MeshPool,
}

/// CPU time, part by part.
#[derive(Clone, Debug, Default)]
pub struct FrameTimings {
    /// `Surface::get_current_texture`: long when the GPU or the swap chain is behind.
    pub acquired_in: Duration,
    /// Culling, sorting, instances, passes; apart from waiting for its target.
    pub encoded_in: Duration,
    /// Of that: culling, batching and the instances' upload.
    pub prepared_in: Duration,
    /// Of that: the queue handing out the instances' staging memory.
    pub staged_in: Duration,
    /// `Queue::submit`, `Queue::present`, and the two together.
    pub queued_in: Duration,
    pub presented_in: Duration,
    pub submitted_in: Duration,
    /// Ms from the batching's start to each phase's end (`Profile::encode` prints them).
    pub prepare_marks: Vec<(&'static str, f64)>,
    /// A multi-draw counted once (`FrameStats::draw_calls` counts the draws it holds).
    pub recorded_draws: u32,
}

pub struct Renderer {
    pub ctx: GpuContext,
    timings: FrameTimings,
    /// ADR 0018: 1 on the calling thread, n > 1 exactly n, 0 one per pool thread (at most 8).
    pub record_jobs: usize,
    surface_config: Option<wgpu::SurfaceConfiguration>,
    failure: gpu::Failure,
    /// Lost at the last acquire: it wants making again ([`Renderer::set_surface`]).
    surface_lost: bool,
    /// Reconfigured for being suboptimal once per set-up, not every frame.
    suboptimal_for: Option<frame::SurfaceSetUp>,
    remade: (u32, u32),
    output_format: wgpu::TextureFormat,
    profile: timing::Profile,
    timer: timing::GpuTimer,
    /// The window's size; `scene` is a share of it brought up to it (ADR 0063).
    width: u32,
    height: u32,
    render_scale: f32,
    scene: (u32, u32),
    upscale_pipe: Option<upscale::UpscalePipe>,
    upscale: Option<upscale::Upscale>,
    frame: u64,

    targets: Targets,
    globals: wgpu::Buffer,
    instances: batch::Instances,
    multi_draw: bool,
    multi_draw_supported: bool,
    /// Its lights' apart: they are culled each frame.
    dropped: Dropped,
    dropped_warned: [bool; 5],
    pool_meshes: bool,
    /// Read every frame (ADR 0051).
    pub lod: LodSettings,
    /// For meshes added from now on.
    lod_levels: bool,
    lod_reorder: bool,
    /// Whether a frame's hidden instances are left out, and by what (ADR 0559).
    occludes: bool,
    occlusion: occlusion::Occlusion,
    staged: upload::Staged,
    /// A frame drawing the same (material, mesh) items in the same order reuses the order.
    order_cache: (u64, Vec<u32>),
    scratch: batch::Scratch,

    layouts: pipelines::Layouts,
    pipelines: pipelines::Pipelines,
    frame_bind_group: wgpu::BindGroup,
    shadow: shadow::ShadowGpu,
    material_sampler: wgpu::Sampler,
    /// As the materials', but clamped: a wear picture is an atlas.
    wear_sampler: wgpu::Sampler,
    blocks: material::Blocks,
    linear_clamp: wgpu::Sampler,
    /// The copies of the scene the transparent pass reads (ADR 0028).
    clear_group: wgpu::BindGroup,
    foam_veil: wgpu::TextureView,
    /// What culling and levels of detail see.
    view: frame::ViewState,
    screen_gpu: screen::ScreenGpu,
    /// ADR 0036: GTAO, reflections, the bounce and contact shadows; read every frame.
    pub indirect: IndirectSettings,
    probe_sh: probe_sh::ProbeSh,
    pub exposure: Exposure,
    /// Read every frame: TAA by default, FXAA the fallback.
    pub antialias: Antialias,
    /// A recorded run's seconds a frame: its exposure adapts over them, not metered afresh each.
    pub fixed_frame: Option<f32>,
    /// Read every frame: a buffer shown in the frame's place.
    pub debug_view: DebugView,
    debug_gpu: Option<debug_view::DebugGpu>,
    /// The fog's volume (ADR 0035); off, the height fog lit by sun and sky alone (ADR 0063).
    pub volumetrics: bool,
    fxaa: antialias::Fxaa,
    taa: taa::Taa,
    /// A switch to TAA starts its history afresh.
    last_antialias: Antialias,
    /// The sample of a still being averaged (`capture`); `None` live.
    still: Option<u32>,
    reset: bool,
    motion: motion::MotionGpu,
    pub post_fx: PostFx,
    /// Read every frame: of the picture's height, how much something lies over at either end.
    pub barred: f32,
    /// Neutral by default; `Grade::NIGHT` and `Grade::INTERIOR` for the game to blend between.
    pub grade: Grade,
    post_gpu: tail::PostGpu,
    exposure_gpu: exposure::ExposureGpu,
    lights_gpu: lights::LightsGpu,
    probe_gpu: probe::ProbeGpu,
    mirror_gpu: mirror::MirrorGpu,
    rooms_gpu: rooms::RoomsGpu,
    last_frame: Option<std::time::Instant>,
    bench_target: Option<(u32, u32, wgpu::TextureView)>,

    tables: SceneTables,
    /// The caller's (ADR 0063).
    jobs: std::sync::Arc<shoal_jobs::JobPool>,

    air: atmosphere::AirGpu,
    ocean_gpu: ocean::OceanGpu,
    /// ADR 0048: the frame's bindings 34 to 36.
    sea_contact_gpu: sea_contact::SeaContactGpu,
    wet_map_gpu: wet_map::WetMapGpu,
    ripples: ripples::Ripples,
    under_gpu: under::UnderGpu,
    lens_gpu: Option<lens::LensGpu>,
    shutter_gpu: Option<shutter::ShutterGpu>,
    immersion: Option<Immersion>,
    /// Water left on the lens, 0 to 1 (ADR 0161).
    pub lens_wet: f32,
    hull_afloat: Option<HullAfloat>,
    sprites_gpu: sprites::SpritesGpu,
    foam_patches: Vec<FoamPatch>,
    dry_boxes: Vec<DryBox>,
    skin: skinned::SkinGpu,
    pub ocean: Option<OceanSettings>,
    /// Seconds, for waves and other animated shading.
    pub time: f32,
    /// Seconds of the match shown (its ticks' clock, not the wall's), for ripples (ADR 0028).
    pub clock: f32,
    last_clock: f32,
    /// By `clock`, since the last frame: 0 after a cut.
    since: f32,
}

impl Renderer {
    /// Offscreen (for captures) when the context has no surface.
    pub fn new(
        ctx: GpuContext,
        width: u32,
        height: u32,
        jobs: std::sync::Arc<shoal_jobs::JobPool>,
    ) -> Self {
        Self::with_config(ctx, width, height, jobs, &RendererConfig::default())
    }

    pub fn with_config(
        ctx: GpuContext,
        width: u32,
        height: u32,
        jobs: std::sync::Arc<shoal_jobs::JobPool>,
        config: &RendererConfig,
    ) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        let (surface, output_format) = configure_surface(&ctx, width, height);
        Self::made(ctx, (width, height), surface, output_format, jobs, config)
    }

    /// For a surface held meanwhile elsewhere (a splash's: ADR 0147), given by `set_surface`.
    pub fn for_surface(
        ctx: GpuContext,
        surface: wgpu::SurfaceConfiguration,
        jobs: std::sync::Arc<shoal_jobs::JobPool>,
        config: &RendererConfig,
    ) -> Self {
        let size = (surface.width.max(1), surface.height.max(1));
        let format = surface.format;
        Self::made(ctx, size, Some(surface), format, jobs, config)
    }

    fn made(
        ctx: GpuContext,
        (width, height): (u32, u32),
        surface_config: Option<wgpu::SurfaceConfiguration>,
        output_format: wgpu::TextureFormat,
        jobs: std::sync::Arc<shoal_jobs::JobPool>,
        config: &RendererConfig,
    ) -> Self {
        let render_scale = upscale::held(config.render_scale);
        let scene = upscale::scene_size((width, height), render_scale);
        let device = &ctx.device;
        let failure = gpu::watch(device);
        let layouts = pipelines::Layouts::new(device);
        let extension = wgsl::extension_file(config.material_extension.as_ref());
        // The scene's pipelines made aside while the rest is, taken at the end (ADR 0093).
        let beside = pipelines::Beside::of(&ctx);
        let pipelines = pipelines::Pipelines::aside(device, &layouts, &extension, beside);
        let blocks = material::Blocks::new(device, config.material_extension.as_ref());

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<frame::GlobalsU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instances = batch::Instances::new(device);
        let material_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("material"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        // An atlas does not tile: a mesh with no second UVs reads its corner texel alone.
        let wear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("wear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 16,
            ..Default::default()
        });
        let linear_clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let shadow = shadow::ShadowGpu::new(device, &layouts.shadow, &instances.buffer);

        let targets = Targets::new(device, scene.0, scene.1);
        // FXAA follows the tonemap, at the window's size.
        let fxaa = antialias::Fxaa::new(device, output_format, width, height);
        let exposure_gpu = exposure::ExposureGpu::new(device, &targets.hdr_view, scene.0, scene.1);
        let upscale_pipe = (scene != (width, height)).then(|| upscale::UpscalePipe::new(device));
        let upscale = upscale_pipe.as_ref().map(|pipe| {
            let view = &targets.hdr_view;
            upscale::Upscale::new(device, pipe, view, &linear_clamp, (width, height))
        });
        let post_gpu = tail::PostGpu::new(
            device,
            output_format,
            &targets,
            upscale.as_ref().map(|u| &u.view),
            &linear_clamp,
            &exposure_gpu.state,
            scene,
        );
        let lights_gpu = lights::LightsGpu::new(device, &instances.buffer);
        let probe_gpu = probe::ProbeGpu::new(device);
        probe_gpu.write(&ctx.queue, false);
        let mirror_gpu = mirror::MirrorGpu::new(device, scene);
        mirror_gpu.write(&ctx.queue, &[], true);
        let rooms_gpu = rooms::RoomsGpu::new(device);
        let motion = motion::MotionGpu::new(device, &ctx.queue, instances.capacity);
        let occlusion = occlusion::Occlusion::new(
            device,
            &ctx.queue,
            &targets.depth_view,
            scene,
            instances.capacity,
        );
        let taa = taa::Taa::new(
            device,
            &Self::taa_inputs(&targets, &linear_clamp, &exposure_gpu),
            scene.0,
            scene.1,
        );
        let air = atmosphere::AirGpu::new(
            device,
            &ctx.queue,
            &globals,
            &targets.depth_view,
            &shadow.array_view,
            &shadow.sampler,
            &exposure_gpu.state,
            &lights_gpu,
        );
        let probe_sh = probe_sh::ProbeSh::new(device, &probe_gpu.raw_view, &probe_gpu.sampler);
        let screen_gpu = screen::ScreenGpu::new(
            device,
            &screen::FrameViews {
                globals: &globals,
                exposure: &exposure_gpu.state,
                depth: &targets.depth_view,
                normal: &targets.normal_view,
                hdr: &targets.hdr_view,
            },
            scene,
        );
        // The sea before the frame's group: its cascades are bound there too (ADR 0048).
        let sea_contact_gpu = sea_contact::SeaContactGpu::new(device);
        let ocean_gpu = ocean::OceanGpu::new(
            device,
            &ctx.queue,
            &layouts.frame,
            &sea_contact_gpu.uniform,
            &targets.before_sea(&linear_clamp),
        );
        let wet_map_gpu = wet_map::WetMapGpu::new(device);
        let ripples = ripples::Ripples::new(device);
        let foam_veil = sea_foam::texture(device, &ctx.queue, "foam veil", foam_veil::picture());
        let under_gpu = under::UnderGpu::new(
            device,
            &targets,
            &linear_clamp,
            under::Sea {
                cascades: ocean_gpu.disp_view().clone(),
                sampler: ocean_gpu.sampler().clone(),
            },
        );
        let frame_bind_group = frame_group::make(
            device,
            &layouts.frame,
            &frame_group::FrameInputs {
                globals: &globals,
                instances: &instances.buffer,
                shadow: &shadow,
                linear_sampler: &linear_clamp,
                exposure_state: &exposure_gpu.state,
                lights: &lights_gpu,
                probe: &probe_gpu,
                mirror: &mirror_gpu,
                screen: &screen_gpu,
                probe_sh: &probe_sh,
                air: &air,
                motion: &motion,
                rooms: &rooms_gpu,
                contact: &sea_contact_gpu,
                ocean: &ocean_gpu,
                wet_map: &wet_map_gpu,
                drawn: &occlusion.drawn,
            },
        );
        let clear_group = frame_group::make_clear_group(
            device,
            &layouts.clear,
            &targets,
            &linear_clamp,
            [&ocean_gpu.foam, &foam_veil],
            &ripples,
        );
        let sprites_gpu = sprites::SpritesGpu::new(device, &layouts.frame);
        let skin = skinned::SkinGpu::new(
            device,
            &layouts.frame,
            &layouts.material,
            &layouts.shadow,
            &lights_gpu.face_layout,
            &extension,
        );
        let multi_draw_supported = multi_draw_supported(&ctx);
        let profile = config.profile;
        let timer = timing::GpuTimer::new(&ctx.device, &ctx.queue, profile.gpu);
        let pipelines = pipelines.take();
        shaders_kept::log_counts();
        let mut r = Self {
            ctx,
            timings: FrameTimings::default(),
            dropped: Dropped::default(),
            dropped_warned: [false; 5],
            record_jobs: config.record_jobs,
            surface_config,
            failure,
            surface_lost: false,
            suboptimal_for: None,
            remade: (0, 0),
            output_format,
            profile,
            timer,
            width,
            height,
            render_scale,
            scene,
            upscale_pipe,
            upscale,
            frame: 0,
            targets,
            globals,
            instances,
            multi_draw: multi_draw_supported && config.multi_draw,
            multi_draw_supported,
            pool_meshes: config.pool_meshes,
            order_cache: (0, Vec::new()),
            scratch: batch::Scratch::default(),
            layouts,
            pipelines,
            frame_bind_group,
            shadow,
            material_sampler,
            wear_sampler,
            blocks,
            linear_clamp,
            clear_group,
            foam_veil,
            view: frame::ViewState::default(),
            screen_gpu,
            indirect: IndirectSettings::default(),
            probe_sh,
            exposure: Exposure::default(),
            antialias: Antialias::default(),
            fixed_frame: None,
            debug_view: DebugView::Off,
            debug_gpu: None,
            volumetrics: true,
            fxaa,
            taa,
            last_antialias: Antialias::default(),
            still: None,
            reset: true,
            motion,
            post_fx: PostFx::default(),
            barred: 0.0,
            grade: Grade::NEUTRAL,
            post_gpu,
            exposure_gpu,
            lights_gpu,
            probe_gpu,
            mirror_gpu,
            rooms_gpu,
            last_frame: None,
            bench_target: None,
            tables: SceneTables {
                meshes: slots::Slots::default(),
                materials: slots::Slots::default(),
                textures: slots::Slots::default(),
                default_white: TextureHandle::placeholder(0),
                default_normal: TextureHandle::placeholder(0),
                default_wear: TextureHandle::placeholder(0),
                mesh_pool: pool::MeshPool::default(),
            },
            lod: config.lod,
            lod_levels: config.lod_levels,
            lod_reorder: config.lod_reorder,
            occludes: config.occlusion,
            occlusion,
            staged: upload::Staged::default(),
            jobs,
            air,
            ocean_gpu,
            sea_contact_gpu,
            wet_map_gpu,
            ripples,
            under_gpu,
            lens_gpu: None,
            shutter_gpu: None,
            immersion: None,
            lens_wet: 0.0,
            hull_afloat: None,
            sprites_gpu,
            foam_patches: Vec::new(),
            dry_boxes: Vec::new(),
            skin,
            ocean: None,
            time: 0.0,
            clock: 0.0,
            last_clock: 0.0,
            since: 0.0,
        };
        r.tables.default_white = r.add_texture_rgba8(1, 1, &[255, 255, 255, 255], false);
        r.tables.default_normal = r.add_texture_rgba8(1, 1, &[128, 128, 255, 255], false);
        r.tables.default_wear = r.add_texture_rgba8(1, 1, &[255, 0, 0, 255], false);
        r
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn multi_draw(&self) -> bool {
        self.multi_draw
    }

    /// When the device can; what is drawn is the same either way.
    pub fn set_multi_draw(&mut self, on: bool) {
        self.multi_draw = on && self.multi_draw_supported;
    }

    pub fn multi_draw_supported(&self) -> bool {
        self.multi_draw_supported
    }

    /// When the device has `TIMESTAMP_QUERY` (ADR 0050); averages to stderr every 60 frames.
    pub fn set_gpu_timing(&mut self, on: bool) -> bool {
        if on != self.timer.on() {
            self.timer = timing::GpuTimer::new(&self.ctx.device, &self.ctx.queue, on);
        }
        self.timer.on()
    }

    pub fn gpu_timing(&self) -> bool {
        self.timer.on()
    }

    /// 0 when the GPU is not timed: for tests.
    #[doc(hidden)]
    pub fn gpu_queries_last_frame(&self) -> u32 {
        self.timer.last_used()
    }

    /// `None` until 60 frames were read.
    pub fn gpu_summary(&self) -> Option<GpuSummary> {
        self.timer.summary()
    }

    fn taa_inputs<'a>(
        targets: &'a Targets,
        sampler: &'a wgpu::Sampler,
        exposure: &'a exposure::ExposureGpu,
    ) -> taa::TaaInputs<'a> {
        taa::TaaInputs {
            color: &targets.hdr_view,
            depth: &targets.depth_view,
            scene_depth: &targets.scene_depth_view,
            velocity: &targets.velocity_view,
            reactive: &targets.reactive_view,
            sampler,
            exposure: &exposure.state,
        }
    }

    /// A cut, a jump of the eye: TAA, motion and the screen's history start afresh (ADR 0036).
    pub fn reset_history(&mut self) {
        self.reset = true;
    }

    /// As before its first frame, what it holds kept: a still after others is the one it is alone.
    pub fn forget_frames(&mut self) {
        self.reset_history();
        self.exposure_gpu.forget(&self.ctx.queue);
        self.ocean_gpu.forget();
        self.ripples.forget();
        self.lights_gpu.forget();
        self.mirror_gpu.forget(&self.ctx.queue);
        // The first mirror is drawn before the first sky, and glass in glass keeps what it showed.
        self.air = atmosphere::AirGpu::new(
            &self.ctx.device,
            &self.ctx.queue,
            &self.globals,
            &self.targets.depth_view,
            &self.shadow.array_view,
            &self.shadow.sampler,
            &self.exposure_gpu.state,
            &self.lights_gpu,
        );
        self.remake_targets();
        self.view = frame::ViewState::default();
        self.frame = 0;
        self.last_frame = None;
    }

    /// A film's cut: exposed for the new view from the frame after it, not adapted to.
    pub fn cut(&mut self) {
        self.reset_history();
        self.exposure_gpu.snap = true;
    }

    /// `AutoNoVsync`: mailbox or immediate where the surface has them; nothing offscreen.
    pub fn set_vsync(&mut self, vsync: bool) {
        let mode = present_mode(vsync);
        if let (Some(surface), Some(config)) = (&self.ctx.surface, &mut self.surface_config) {
            if config.present_mode != mode {
                config.present_mode = mode;
                surface.configure(&self.ctx.device, config);
            }
        }
    }

    /// Its device lost or out of memory: the frames after draw nothing.
    pub fn device_failure(&self) -> Option<String> {
        self.failure
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Frames draw nothing until a new surface is given to [`Renderer::set_surface`].
    pub fn surface_lost(&self) -> bool {
        self.surface_lost
    }

    /// Configured as the lost one was.
    pub fn set_surface(&mut self, surface: wgpu::Surface<'static>) {
        if let Some(config) = &self.surface_config {
            surface.configure(&self.ctx.device, config);
        }
        self.ctx.surface = Some(surface);
        self.surface_lost = false;
    }

    pub fn timings(&self) -> &FrameTimings {
        &self.timings
    }

    /// A run of draws then binds no buffers between them (ADR 0047); added meshes stay put.
    pub fn set_pool_meshes(&mut self, pool: bool) {
        self.pool_meshes = pool;
    }

    pub fn pool_meshes(&self) -> bool {
        self.pool_meshes
    }

    /// Coarser levels and a depth chain (ADR 0051) for meshes added from now on.
    pub fn set_lod_levels(&mut self, levels: bool) {
        self.lod_levels = levels;
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        if let (Some(surface), Some(config)) = (&self.ctx.surface, &mut self.surface_config) {
            config.width = width;
            config.height = height;
            surface.configure(&self.ctx.device, config);
        }
        self.remake_targets();
    }

    /// Held to `LEAST_RENDER_SCALE` ..= 1, brought up before the tonemap (ADR 0063).
    pub fn set_render_scale(&mut self, scale: f32) {
        let scale = upscale::held(scale);
        if scale == self.render_scale {
            return;
        }
        self.render_scale = scale;
        if upscale::scene_size((self.width, self.height), scale) != self.scene {
            self.remake_targets();
            self.reset = true;
        }
    }

    /// Targets and frame group: a size or a scale changed, the instances outgrew their buffer.
    pub fn remade(&self) -> (u32, u32) {
        self.remade
    }

    /// Frames drawn so far, a still's every sample one.
    pub fn drawn(&self) -> u64 {
        self.frame
    }

    pub fn scene_size(&self) -> (u32, u32) {
        self.scene
    }

    fn remake_targets(&mut self) {
        self.remade.0 += 1;
        let (width, height) = (self.width, self.height);
        let scene = upscale::scene_size((width, height), self.render_scale);
        self.scene = scene;
        let device = &self.ctx.device;
        self.targets = Targets::new(device, scene.0, scene.1);
        self.upscale = (scene != (width, height)).then(|| {
            let pipe = (self.upscale_pipe).get_or_insert_with(|| upscale::UpscalePipe::new(device));
            let view = &self.targets.hdr_view;
            upscale::Upscale::new(device, pipe, view, &self.linear_clamp, (width, height))
        });
        self.ocean_gpu
            .set_targets(device, &self.targets.before_sea(&self.linear_clamp));
        self.clear_group = frame_group::make_clear_group(
            device,
            &self.layouts.clear,
            &self.targets,
            &self.linear_clamp,
            [&self.ocean_gpu.foam, &self.foam_veil],
            &self.ripples,
        );
        self.post_gpu.resize(
            device,
            &self.targets,
            self.upscale.as_ref().map(|u| &u.view),
            &self.linear_clamp,
            &self.exposure_gpu.state,
            scene,
        );
        self.under_gpu
            .resize(device, &self.targets, &self.linear_clamp);
        if let Some(lens) = &mut self.lens_gpu {
            lens.resize(device, &self.targets, &self.linear_clamp, scene);
        }
        if let Some(shutter) = &mut self.shutter_gpu {
            shutter.forget();
        }
        self.fxaa.resize(device, width, height);
        self.air.set_depth(device, &self.targets.depth_view);
        self.occlusion
            .resize(device, &self.targets.depth_view, scene);
        self.exposure_gpu
            .resize(device, &self.targets.hdr_view, scene.0, scene.1);
        self.taa.resize(
            device,
            &Self::taa_inputs(&self.targets, &self.linear_clamp, &self.exposure_gpu),
            scene.0,
            scene.1,
        );
        self.screen_gpu.resize(
            device,
            &screen::FrameViews {
                globals: &self.globals,
                exposure: &self.exposure_gpu.state,
                depth: &self.targets.depth_view,
                normal: &self.targets.normal_view,
                hdr: &self.targets.hdr_view,
            },
            scene,
        );
        self.mirror_gpu.resize(device, scene);
        self.remake_frame_bind_group();
    }

    pub fn add_skinned_mesh(
        &mut self,
        vertices: &[SkinnedVertex],
        indices: &[u32],
    ) -> SkinnedMeshHandle {
        self.skin.add_mesh(&self.ctx.device, vertices, indices)
    }

    /// Its vertices put elsewhere before the next frame, as a face's that speaks (ADR 0369).
    pub fn move_skinned_mesh(&self, mesh: SkinnedMeshHandle, vertices: &[SkinnedVertex]) {
        self.skin.move_vertices(&self.ctx.queue, mesh, vertices);
    }

    /// Drawn no more, though it is still in the figures set.
    pub fn remove_skinned_mesh(&mut self, mesh: SkinnedMeshHandle) {
        self.skin.remove_mesh(mesh);
    }

    pub fn skinned_held(&self) -> usize {
        self.skin.held()
    }

    /// Drawn every frame until replaced.
    pub fn set_skinned(&mut self, items: &[SkinnedItem], palette: &[Mat4]) {
        self.skin.pending.clear();
        self.skin.pending.extend_from_slice(items);
        self.skin.pending_palette.clear();
        self.skin
            .pending_palette
            .extend(palette.iter().map(|m| m.to_cols_array_2d()));
    }

    /// Lit transparent cards, drawn back to front after the sky and the sea; kept until replaced.
    pub fn sprites_mut(&mut self) -> &mut Vec<Sprite> {
        &mut self.sprites_gpu.pending
    }

    /// The first MAX_FOAM_PATCHES, the rest counted in `FrameStats::dropped`; kept until replaced.
    pub fn set_foam_patches(&mut self, patches: &[FoamPatch]) {
        self.dropped.foam_patches = patches.len().saturating_sub(MAX_FOAM_PATCHES) as u32;
        self.foam_patches.clear();
        self.foam_patches
            .extend_from_slice(&patches[..patches.len().min(MAX_FOAM_PATCHES)]);
    }

    /// What moves in the sea's face, kept until replaced: the first [`MAX_STIRS`] near the eye.
    pub fn set_sea_stirs(&mut self, stirs: &[SeaStir]) {
        self.ocean_gpu.stir(stirs);
    }

    /// The first MAX_DRY_BOXES, the rest counted in `FrameStats::dropped`; kept until replaced.
    pub fn set_dry_boxes(&mut self, holds: &[DryBox]) {
        self.dropped.dry_boxes = holds.len().saturating_sub(MAX_DRY_BOXES) as u32;
        self.dry_boxes.clear();
        self.dry_boxes
            .extend_from_slice(&holds[..holds.len().min(MAX_DRY_BOXES)]);
    }

    /// ADR 0048, 0066: the sea foams round it, and `Wet::sea` plating dries where it has left her.
    pub fn set_hull_afloat(&mut self, hull: Option<HullAfloat>) {
        self.hull_afloat = hull;
    }

    /// ADR 0161: the water the eye is in, or within `CLEAR_OF_FACE` over.
    pub fn set_immersion(&mut self, water: Option<Immersion>) {
        self.immersion = water;
    }

    /// ADR 0159: what `LAYER_INSIDE` is wet by; its texels are read again only where `fresh`.
    pub fn set_wet_map(&mut self, map: Option<&WetMap>, fresh: bool) {
        self.wet_map_gpu.write(&self.ctx.queue, map);
        if let Some(map) = map.filter(|_| fresh) {
            self.wet_map_gpu.write_texels(&self.ctx.queue, map);
        }
    }

    /// At most `WATER_RINGS`, the strongest first.
    pub fn set_water_rings(&mut self, rings: &[WaterRing]) {
        self.wet_map_gpu.write_rings(&self.ctx.queue, rings);
    }

    /// The feet of bodies seen through cloudy water: at most `WATER_BODIES`, the nearest first.
    pub fn set_water_bodies(&mut self, feet: &[glam::Vec3]) {
        self.wet_map_gpu.write_bodies(&self.ctx.queue, feet);
    }

    /// ADR 0312: the water her ripples run on; its columns are read again only where `fresh`.
    pub fn set_ripples(&mut self, map: Option<&RippleMap>, fresh: bool) {
        self.ripples.set(map, fresh);
    }

    /// What moves in that water this frame.
    pub fn set_ripple_stirs(&mut self, stirs: &[RippleStir]) {
        self.ripples.stirs.clear();
        self.ripples.stirs.extend_from_slice(stirs);
    }

    /// ADR 0045: what a face inside her takes in place of the sky's dimmed irradiance.
    pub fn set_rooms(&mut self, rooms: &[RoomLight], apertures: &[Aperture]) {
        (self.dropped.rooms, self.dropped.apertures) = rooms::dropped(rooms, apertures);
        self.rooms_gpu.rooms.clear();
        self.rooms_gpu.rooms.extend_from_slice(rooms);
        self.rooms_gpu.apertures.clear();
        self.rooms_gpu.apertures.extend_from_slice(apertures);
    }

    /// What shades her lamps' light as it moves, in the world; kept until replaced.
    pub fn set_bodies(&mut self, bodies: &[BodyShape]) {
        self.lights_gpu.bodies.clear();
        self.lights_gpu.bodies.extend_from_slice(bodies);
    }

    /// Kept until replaced.
    pub fn set_lights(&mut self, lights: &[LocalLight]) {
        self.lights_gpu.lights.clear();
        self.lights_gpu.lights.extend_from_slice(lights);
    }

    /// Cube shadows for the nearest `max_shadowed` within `distance`; six faces a light.
    pub fn set_light_shadow_limits(
        &mut self,
        max_shadowed: usize,
        distance: f32,
        faces_per_frame: usize,
    ) {
        self.lights_gpu.max_shadowed = max_shadowed.min(lights::SHADOW_SLOTS);
        self.lights_gpu.shadow_distance = distance;
        self.lights_gpu.face_budget = faces_per_frame.min(lights::MAX_FACES_PER_FRAME);
    }

    /// Texels a side of a lamp's shadow, 256 to 1024: 42 lamps cast at the coarsest, two at the finest.
    pub fn set_light_shadow_size(&mut self, texels: u32) {
        self.lights_gpu.share_out(lights::Tiles::of(texels));
    }

    /// Idle between frames, so a game may make its frame's items on it too (ADR 0044).
    pub fn job_pool(&self) -> &std::sync::Arc<shoal_jobs::JobPool> {
        &self.jobs
    }
}

/// For a caller with no pool of its own to share (tools, examples).
pub fn pool_per_core() -> std::sync::Arc<JobPool> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::sync::Arc::new(JobPool::new(threads))
}

/// On D3D12 the first instance reaches the shader only through `VALIDATION_INDIRECT_CALL`.
fn multi_draw_supported(ctx: &GpuContext) -> bool {
    let first_instance = ctx
        .device
        .features()
        .contains(wgpu::Features::INDIRECT_FIRST_INSTANCE);
    let indirect = ctx
        .adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION);
    let checked = ctx.adapter.get_info().backend != wgpu::Backend::Dx12
        || ctx
            .flags
            .contains(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    first_instance && indirect && checked
}

fn configure_surface(
    ctx: &GpuContext,
    width: u32,
    height: u32,
) -> (Option<wgpu::SurfaceConfiguration>, wgpu::TextureFormat) {
    match &ctx.surface {
        Some(surface) => {
            let format = ctx.surface_format().expect("surface format");
            let mut config = surface
                .get_default_config(&ctx.adapter, width, height)
                .expect("surface config");
            config.format = format;
            config.present_mode = present_mode(true);
            config.desired_maximum_frame_latency = 2;
            surface.configure(&ctx.device, &config);
            (Some(config), format)
        }
        None => (None, wgpu::TextureFormat::Rgba8UnormSrgb),
    }
}

fn present_mode(vsync: bool) -> wgpu::PresentMode {
    if vsync {
        wgpu::PresentMode::AutoVsync
    } else {
        wgpu::PresentMode::AutoNoVsync
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// pbr.wgsl's `wire_widened` reaches WIRE_LEAST_PX whichever way the eye looks.
    #[test]
    fn a_wires_least_reach_is_so_many_of_the_frames_pixels() {
        let (w, h) = (1600.0f32, 900.0f32);
        for (eye, target) in [
            (Vec3::new(3.0, 12.0, -40.0), Vec3::new(20.0, 18.0, 30.0)),
            (Vec3::new(-80.0, 30.0, 5.0), Vec3::new(0.0, 25.0, 0.0)),
        ] {
            let cam = Camera::look_at(eye, target);
            let view = cam.view();
            let vp = cam.proj(w / h) * view;
            let focal = Vec3::new(vp.x_axis.y, vp.y_axis.y, vp.z_axis.y).length();
            let axis = target + Vec3::new(1.0, -2.0, 0.5);
            let distance = (vp * axis.extend(1.0)).w;
            let least = WIRE_LEAST_PX * 2.0 * distance / (focal * h);
            // Pushed so far across the eye's view, a corner stands so many pixels off its axis.
            let up = view.inverse().transform_vector3(Vec3::Y);
            let screen_y = |p: Vec3| {
                let clip = vp * p.extend(1.0);
                clip.y / clip.w * h * 0.5
            };
            let pixels = screen_y(axis + up * least) - screen_y(axis);
            assert!((pixels - WIRE_LEAST_PX).abs() < 1e-3, "{pixels} pixels");
        }
        let wgsl = include_str!("shaders/pbr.wgsl");
        assert!(wgsl.contains(&format!("const WIRE_LEAST_PX: f32 = {WIRE_LEAST_PX};")));
    }

    /// `x` from unit vectors may round over 1, and DXC's pow of a negative base is NaN (ADR 0053).
    #[test]
    fn no_shader_raises_an_unheld_one_less_to_a_power() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shaders");
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&dir).expect("the shaders") {
            let path = entry.expect("a shader").path();
            if path.extension().and_then(|e| e.to_str()) != Some("wgsl") {
                continue;
            }
            let src = std::fs::read_to_string(&path).expect("its source");
            for (n, line) in src.lines().enumerate() {
                if line.replace(' ', "").contains("pow(1.0-") {
                    found.push(format!("{}:{}", path.display(), n + 1));
                }
            }
        }
        assert!(
            found.is_empty(),
            "pow(1.0 - x, ...) not held to [0, 1]: {found:?}"
        );
    }
}
