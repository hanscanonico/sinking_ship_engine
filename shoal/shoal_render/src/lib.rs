//! Shoal's renderer: forward PBR on wgpu, HDR with bloom and AgX tonemapping, TAA (FXAA as a
//! fallback), soft cascaded sun shadows, a physical sky with SH ambient and volumetric fog
//! (ADR 0035), colour grading, and instanced draws batched by material and mesh.

mod antialias;
mod atmosphere;
mod batch;
mod camera;
mod capture;
mod config;
mod contact;
mod cull;
mod exposure;
mod frame;
mod frame_group;
mod gpu;
mod gtao;
mod lighting;
mod lights;
mod local;
mod lod;
mod material;
mod mesh;
mod motion;
pub mod noise;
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
mod record;
mod rooms;
mod screen;
mod sea_contact;
mod shading;
mod shadow;
mod skinned;
mod slots;
mod splash;
mod sprites;
mod ssgi;
mod ssr;
mod taa;
mod tail;
mod targets;
mod timing;
mod upload;
mod upscale;
mod wgsl;

pub use antialias::Antialias;
pub use atmosphere::Atmosphere;
pub use camera::Camera;
pub use config::RendererConfig;
pub use exposure::{ev100_to_exposure, Exposure, Highlights, EXPOSURE_CENTRE_WEIGHT};
pub use gpu::{required_limits, wanted_features, GpuContext, GpuError, GpuInfo, GpuOptions};
pub use lighting::{Lighting, FULL_MOON_LUX, SUN_LUX};
pub use lights::{kelvin, lumens_to_candela, LightKind, LightShadow, LocalLight};
pub use local::{LocalExposure, LocalSide};
pub use lod::{LodSettings, Making as LodMaking};
pub use material::{
    Flow, Ice, MaterialDesc, MaterialExtension, Plating, Surface, Water, Wear, Window,
};
pub use mesh::{
    AttrFormat, MaterialFactors, MeshData, SkinnedVertex, Vertex, VertexAttr, VertexLayout,
};
pub use ocean::{
    DryBox, FoamPatch, OceanSettings, Wave, MAX_DRY_BOXES, MAX_FOAM_PATCHES, MAX_WAVES,
};
pub use overlay::OverlayTarget;
pub use post::Grade;
pub use probe::{RoomProbe, PROBE_MIPS, PROBE_SIZE};
pub use rooms::{Aperture, Beyond, RoomLight, MAX_APERTURES, MAX_ROOMS};
pub use screen::{IndirectQuality, IndirectSettings};
pub use sea_contact::{HullAfloat, HULL_PAST, HULL_STATIONS};
pub use shading::{Cloth, Eye, Shading};
/// The pool a renderer works on (ADR 0063): its caller's.
pub use shoal_jobs::JobPool;
pub use skinned::{SkinnedItem, SkinnedMeshHandle};
pub use splash::{Splash, SplashDraw, SplashPicture};
pub use sprites::{Sprite, SpriteShape};
pub use taa::PostFx;
pub use timing::{timing_features, GpuSummary, Profile};
pub use upload::{Added, BcFormat, MeshLevels};
pub use upscale::LEAST_RENDER_SCALE;

use std::time::Duration;

use glam::{Mat4, Vec4};

pub(crate) use batch::{Batch, Prepared, DRAW_ARGS_SIZE};
pub(crate) use material::GpuMaterial;
pub(crate) use pipelines::{
    fullscreen_pipeline, sampler_entry, shader, storage_entry, texture_entry, uniform_entry,
};
use targets::Targets;

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SHADOW_SIZE: u32 = 2048;
pub const CASCADES: usize = 4;
const SHADOW_DISTANCE: f32 = 160.0;

slots::handle!(
    /// A mesh the renderer holds: its slot and the slot's generation (ADR 0016, 0063). Kept
    /// after the mesh is removed, it is stale: drawn, it is skipped and counted
    /// (`FrameStats::stale`), and panics in a debug build.
    MeshHandle
);
slots::handle!(
    /// A material the renderer holds, as [`MeshHandle`] a mesh.
    MaterialHandle
);
slots::handle!(
    /// A texture the renderer holds, as [`MeshHandle`] a mesh.
    TextureHandle
);

/// Rendering layers (bit masks), as HDRP's: what stands in the open air, and what is inside
/// a ship, which the sky barely lights (`Lighting::inside_sky`) and her lamps do.
pub const LAYER_OPEN_AIR: u32 = 1;
pub const LAYER_INSIDE: u32 = 2;
/// The sea is not drawn where this is the nearest surface (a hull's inside, open wells included;
/// Unity: the sea's excluder, HDRP's water exclusion), so its surface does not cut through dry
/// rooms. [`DryBox`]es narrow it.
pub const LAYER_NO_SEA: u32 = 4;
/// The format of the mask the depth prepass writes for `LAYER_NO_SEA`.
pub(crate) const SEA_MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// How wet an item is (ADR 0016): `amount` (0 dry … 1 soaked) of its faces under world height
/// `below` (infinite: all of it), fading over `WET_EDGE` metres; darkened and glossed after
/// Lagarde's wet surfaces. With `sea` set (ADR 0048), `below` is a reach over the live sea.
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

    /// Wet all over, so much.
    pub fn all(amount: f32) -> Wet {
        Wet {
            amount,
            below: f32::MAX,
            sea: false,
        }
    }

    /// Wet so much up to `reach` metres over the sea drawn, and where the sea has stood on her.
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

/// How far, in metres, a wet band fades out over its `below`, and how rough a soaked face is.
pub const WET_EDGE: f32 = 0.05;
pub const WET_ROUGHNESS: f32 = 0.12;

/// How far from its axis, in pixels, the lit passes keep every corner of a wire (ADR 0025):
/// over half a pixel, so an eight-sided wire's narrowest silhouette still spans one and its
/// run of pixels never breaks up (pbr.wgsl's `WIRE_LEAST_PX`).
pub const WIRE_LEAST_PX: f32 = 0.6;

/// One mesh drawn once with one material at one place.
#[derive(Clone, Copy, Debug)]
pub struct DrawItem {
    pub mesh: MeshHandle,
    pub material: MaterialHandle,
    pub transform: Mat4,
    /// `LAYER_*` bits: which lights reach it, and whether the sky does.
    pub layers: u32,
    /// How wet it is: dry by default.
    pub wet: Wet,
    /// Drawn as a wire (ADR 0025): modelled along +X, corners' y and z their offset from the axis,
    /// paint's u along X and v round it, in metres. Far off, corners are pushed out to
    /// `WIRE_LEAST_PX` so a sub-pixel stay is drawn whole, not dashed; shadows keep its thickness.
    pub wire: bool,
}

impl DrawItem {
    /// An item in the open air.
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

/// What a frame cost, for the HUD and benchmarks.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub draw_calls: u32,
    pub instances: u32,
    pub triangles: u64,
    /// Items drawn into any shadow cascade (an item in two cascades counts twice).
    pub shadow_instances: u32,
    /// Items culled from the camera view.
    pub culled: u32,
    /// Local lights sent to the GPU, how many of them had a shadow, and cube faces drawn.
    pub lights: u32,
    pub shadowed_lights: u32,
    pub shadow_faces_drawn: u32,
    /// Sprites drawn, and the runs (draw calls) they took.
    pub sprites: u32,
    pub sprite_runs: u32,
    /// What the camera's passes drew of the items (the depth prepass and the lit pass each),
    /// each sun cascade, and the cube faces together; the skinned and the see-through apart
    /// (ADR 0051).
    pub camera: PassGeometry,
    pub cascades: [PassGeometry; CASCADES],
    pub faces: PassGeometry,
    /// What was given but left out for want of room in the GPU's tables.
    pub dropped: Dropped,
    /// Draw items, skinned items and sprites given with a stale handle (a mesh, material or
    /// texture removed since): not drawn, and a panic in a debug build (ADR 0063).
    pub stale: u32,
}

/// What a frame left out of what it was given, for want of room: foam patches past
/// MAX_FOAM_PATCHES, dry boxes past MAX_DRY_BOXES, rooms past MAX_ROOMS and the openings
/// that lost their room or came past MAX_APERTURES, lights in view past `MAX_LIGHTS`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dropped {
    pub foam_patches: u32,
    pub dry_boxes: u32,
    pub rooms: u32,
    pub apertures: u32,
    pub lights: u32,
}

impl Dropped {
    /// Each kind of thing (foam patches, dry holds...) something was dropped of.
    fn kinds(&self) -> [(&'static str, u32); 5] {
        [
            ("foam patches", self.foam_patches),
            ("dry boxes", self.dry_boxes),
            ("rooms", self.rooms),
            ("room openings", self.apertures),
            ("lights in view", self.lights),
        ]
    }

    /// Logs each kind the first time some of it is dropped (`warned` keeps which were).
    fn warn_once(&self, warned: &mut [bool; 5]) {
        for ((kind, n), warned) in self.kinds().into_iter().zip(warned) {
            if n > 0 && !*warned {
                *warned = true;
                log::warn!("shoal_render: {n} {kind} left out, past what the GPU's tables hold");
            }
        }
    }
}

/// What one pass drew of the items: their instances, its batches, and the triangles and corners
/// they took (each instance counted with its mesh's level: the corners its triangles use, so the
/// vertex shader's work at best).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PassGeometry {
    pub instances: u32,
    pub batches: u32,
    pub triangles: u64,
    pub vertices: u64,
    /// Instances drawn at a coarser level than LOD0, and items left out for being too small.
    pub coarser: u32,
    pub left_out: u32,
}

impl FrameStats {
    /// Adds what a run of recorded passes drew (draws, instances, triangles, sprites).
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
    /// A mesh in the pool, or a part of a mesh whose parts share their buffers
    /// ([`Renderer::add_mesh_parts`]): where its indices start in them.
    pub(crate) first_index: u32,
    pub(crate) index_count: u32,
    /// Where its corners start in its vertex buffer: 0 but in the pool (ADR 0047).
    pub(crate) base_vertex: i32,
}

/// A mesh as the renderer keeps it: its buffers and range, its triangles, its bounding sphere
/// in its own space, and how much its buffers hold.
pub(crate) struct MeshSlot {
    pub(crate) gpu: GpuMesh,
    pub(crate) triangles: u32,
    pub(crate) bounds: Vec4,
    pub(crate) room: slots::Room,
    /// The place it holds in the mesh pool (`MeshPool::release` when it goes or is rewritten),
    /// and the pool's page it is in.
    pub(crate) pooled: Option<(slots::Key, u32)>,
    /// Its levels of detail (ADR 0051): the camera's chain, LOD0 its `gpu` range, and the depth
    /// chain the depth-only passes draw (its corners welded by position); their index ranges in
    /// the same buffers after LOD0's. Without levels, both LOD0 alone.
    pub(crate) chain: lod::Chain,
    pub(crate) depth: lod::Chain,
}

impl MeshSlot {
    /// The chain a batch's level `lod` is of: the depth chain's with `lod::DEPTH`.
    pub(crate) fn chain_of(&self, lod: u8) -> &lod::Chain {
        if lod & lod::DEPTH != 0 {
            &self.depth
        } else {
            &self.chain
        }
    }

    /// Level `lod`'s first index and index count.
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
    /// One texel of no wear (open, no edge, no hollow), bound for a material with none.
    pub(crate) default_wear: TextureHandle,
    /// Static meshes sub-allocated in a few large buffers (ADR 0047).
    pub(crate) mesh_pool: pool::MeshPool,
}

/// What the last frame drawn took on the CPU, part by part: for profiling and benches.
#[derive(Clone, Debug, Default)]
pub struct FrameTimings {
    /// Waiting for the window's target (`Surface::get_current_texture`): long when the GPU or
    /// the swap chain is behind.
    pub acquired_in: Duration,
    /// Recording (culling, sorting, instances, passes), apart from waiting for its target.
    pub encoded_in: Duration,
    /// How much of that culling, batching and the instances' upload took.
    pub prepared_in: Duration,
    /// How much of that the queue took to hand out the instances' staging memory.
    pub staged_in: Duration,
    /// `Queue::submit`, `Queue::present`, and the two together.
    pub queued_in: Duration,
    pub presented_in: Duration,
    pub submitted_in: Duration,
    /// The batching's phases, each the ms from its start to the phase's end
    /// (`Profile::encode` prints them).
    pub prepare_marks: Vec<(&'static str, f64)>,
    /// Draw commands the passes recorded, a multi-draw counted once (`FrameStats::draw_calls`
    /// counts the draws it holds).
    pub recorded_draws: u32,
}

pub struct Renderer {
    pub ctx: GpuContext,
    timings: FrameTimings,
    /// How many runs a frame's passes are recorded in, in parallel (ADR 0018): 1 on the calling
    /// thread, n > 1 exactly n, 0 (the default) one per pool thread (at most 8) worth one.
    pub record_jobs: usize,
    surface_config: Option<wgpu::SurfaceConfiguration>,
    /// The device's loss or fatal error, once it has had one (`gpu::watch`).
    failure: gpu::Failure,
    /// The last acquire found the surface lost: it wants making again ([`Renderer::set_surface`]).
    surface_lost: bool,
    /// The surface's set-up last reconfigured for being suboptimal: once per set-up, not
    /// every frame a surface stays so.
    suboptimal_for: Option<frame::SurfaceSetUp>,
    /// How often the targets and the frame's group were made again since the renderer was.
    remade: (u32, u32),
    output_format: wgpu::TextureFormat,
    /// What is printed of the frame's times (`RendererConfig::profile`).
    profile: timing::Profile,
    /// The GPU's timestamps (ADR 0050).
    timer: timing::GpuTimer,
    /// The window's size (what is shown and the overlay drawn over), and the scene's: the
    /// window's at a render scale of 1, else a share of it brought up to it (ADR 0063).
    width: u32,
    height: u32,
    render_scale: f32,
    scene: (u32, u32),
    upscale_pipe: Option<upscale::UpscalePipe>,
    upscale: Option<upscale::Upscale>,
    frame: u64,

    targets: Targets,
    globals: wgpu::Buffer,
    /// The instances and each batch's draw arguments (ADR 0047).
    instances: batch::Instances,
    /// Whether the batches of a pass are drawn as multi-draws (ADR 0047), and whether the
    /// device can (`multi_draw_supported`).
    multi_draw: bool,
    multi_draw_supported: bool,
    /// What the scene given leaves out (its lights' apart: they are culled each frame), and
    /// which kinds have been logged.
    dropped: Dropped,
    dropped_warned: [bool; 5],
    /// Whether meshes added from now on go into the pool (`set_pool_meshes`).
    pool_meshes: bool,
    /// Which level of detail each pass draws an item at, and which casters a cascade leaves out
    /// (ADR 0051): read every frame.
    pub lod: LodSettings,
    /// What meshes added from now on are given (`set_lod_levels`, `set_lod_reorder`).
    lod_levels: bool,
    lod_reorder: bool,
    /// The last frame's batch order and a hash of the (material, mesh) of each item it was
    /// worked out for: a frame drawing the same items in the same order reuses it.
    order_cache: (u64, Vec<u32>),
    /// What batching keeps from frame to frame.
    scratch: batch::Scratch,

    layouts: pipelines::Layouts,
    pipelines: pipelines::Pipelines,
    frame_bind_group: wgpu::BindGroup,
    /// The sun's cascaded shadow map and what its passes bind.
    shadow: shadow::ShadowGpu,
    material_sampler: wgpu::Sampler,
    /// A wear picture's (`Wear::map`): as the materials', but clamped to the picture's edges.
    wear_sampler: wgpu::Sampler,
    /// The material extension's block size and the zeros bound for no block (ADR 0066).
    blocks: material::Blocks,
    linear_clamp: wgpu::Sampler,
    /// What the transparent pass reads: the copies of the scene (ADR 0028).
    clear_group: wgpu::BindGroup,
    /// Where the globals were last written from: what culling and levels of detail see.
    view: frame::ViewState,
    screen_gpu: screen::ScreenGpu,
    /// The screen-space indirect light (ADR 0036): GTAO, reflections, the bounce and contact
    /// shadows, read every frame.
    pub indirect: IndirectSettings,
    probe_sh: probe_sh::ProbeSh,
    /// The camera's exposure (ADR 0002).
    pub exposure: Exposure,
    /// The anti-aliasing, read every frame: TAA by default, FXAA the fallback.
    pub antialias: Antialias,
    /// The fog's volume (ADR 0035), lit by the shadowed sun, the lamps and a ship's glow; off,
    /// the height fog lit by the sun and the sky alone, for less (ADR 0063). Read every frame.
    pub volumetrics: bool,
    fxaa: antialias::Fxaa,
    taa: taa::Taa,
    /// The anti-aliasing the last frame had: a switch to TAA starts its history afresh.
    last_antialias: Antialias,
    /// The sample of a still being averaged (`capture`), or `None` for a live frame.
    still: Option<u32>,
    /// Start the next frame's TAA history and motion afresh (`reset_history`).
    reset: bool,
    /// Each pixel's motion's inputs: the cameras, last frame's models, the blue noise.
    motion: motion::MotionGpu,
    /// What follows TAA: sharpening, the optional motion blur and depth of field, film grain.
    pub post_fx: PostFx,
    /// The colour grade laid over the tonemap's picture (neutral by default; `Grade::NIGHT`
    /// and `Grade::INTERIOR` for the game to blend between).
    pub grade: Grade,
    /// Bloom, the grade's table and the tonemap.
    post_gpu: tail::PostGpu,
    exposure_gpu: exposure::ExposureGpu,
    lights_gpu: lights::LightsGpu,
    probe_gpu: probe::ProbeGpu,
    rooms_gpu: rooms::RoomsGpu,
    last_frame: Option<std::time::Instant>,
    bench_target: Option<(u32, u32, wgpu::TextureView)>,

    tables: SceneTables,
    /// The pool culling, batching and recording run on: its caller's (ADR 0063).
    jobs: std::sync::Arc<shoal_jobs::JobPool>,

    /// The sky, the atmosphere and the fog's tables and volumes (ADR 0035).
    air: atmosphere::AirGpu,
    ocean_gpu: ocean::OceanGpu,
    /// Where the sea meets a hull (ADR 0048): the frame's bindings 34 to 36, and the hull given.
    sea_contact_gpu: sea_contact::SeaContactGpu,
    hull_afloat: Option<HullAfloat>,
    sprites_gpu: sprites::SpritesGpu,
    foam_patches: Vec<FoamPatch>,
    dry_boxes: Vec<DryBox>,
    skin: skinned::SkinGpu,
    /// The open sea, drawn when set.
    pub ocean: Option<OceanSettings>,
    /// Seconds, for waves and other animated shading.
    pub time: f32,
    /// Seconds of the match shown (its ticks' clock, not the wall's), for shading that must be
    /// the same at the same moment of a match: water's ripples (ADR 0028). 0 by default.
    pub clock: f32,
}

impl Renderer {
    /// A renderer drawing to the context's surface, or offscreen (for captures) when it has none,
    /// culling, batching and recording on `jobs`, as tuned (`RendererConfig::default`).
    pub fn new(
        ctx: GpuContext,
        width: u32,
        height: u32,
        jobs: std::sync::Arc<shoal_jobs::JobPool>,
    ) -> Self {
        Self::with_config(ctx, width, height, jobs, &RendererConfig::default())
    }

    /// [`Renderer::new`], made as `config` says.
    pub fn with_config(
        ctx: GpuContext,
        width: u32,
        height: u32,
        jobs: std::sync::Arc<shoal_jobs::JobPool>,
        config: &RendererConfig,
    ) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let render_scale = upscale::held(config.render_scale);
        let scene = upscale::scene_size((width, height), render_scale);
        let device = &ctx.device;
        let (surface_config, output_format) = configure_surface(&ctx, width, height);
        let failure = gpu::watch(device);
        let layouts = pipelines::Layouts::new(device);
        let extension = wgsl::extension_file(config.material_extension.as_ref());
        // The scene's pipelines are a second and more of the shader compiler's: made aside
        // while the rest is, where the compiler allows it, and taken at the end (ADR 0093).
        let beside = pipelines::Beside::of(&ctx);
        let pipelines = pipelines::Pipelines::aside(device, &layouts, &extension, beside);
        let blocks = material::Blocks::new(device, config.material_extension.as_ref());

        // Buffers, samplers and the shadow map.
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
        let rooms_gpu = rooms::RoomsGpu::new(device);
        let motion = motion::MotionGpu::new(device, &ctx.queue, instances.capacity);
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
        let ocean_gpu = ocean::OceanGpu::new(
            device,
            &layouts.frame,
            &targets.sea_mask_view,
            &targets.scene_depth_view,
        );
        let sea_contact_gpu = sea_contact::SeaContactGpu::new(device);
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
                screen: &screen_gpu,
                probe_sh: &probe_sh,
                air: &air,
                motion: &motion,
                rooms: &rooms_gpu,
                contact: &sea_contact_gpu,
                ocean: &ocean_gpu,
            },
        );
        let clear_group =
            frame_group::make_clear_group(device, &layouts.clear, &targets, &linear_clamp);
        let sprites_gpu = sprites::SpritesGpu::new(device, &layouts.frame);
        let skin = skinned::SkinGpu::new(
            device,
            &layouts.frame,
            &layouts.material,
            &layouts.shadow,
            &extension,
        );
        let multi_draw_supported = multi_draw_supported(&ctx);
        let profile = config.profile;
        let timer = timing::GpuTimer::new(&ctx.device, &ctx.queue, profile.gpu);
        let pipelines = pipelines.take();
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
            view: frame::ViewState::default(),
            screen_gpu,
            indirect: IndirectSettings::default(),
            probe_sh,
            exposure: Exposure::default(),
            antialias: Antialias::default(),
            volumetrics: true,
            fxaa,
            taa,
            last_antialias: Antialias::default(),
            still: None,
            reset: true,
            motion,
            post_fx: PostFx::default(),
            grade: Grade::NEUTRAL,
            post_gpu,
            exposure_gpu,
            lights_gpu,
            probe_gpu,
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
            jobs,
            air,
            ocean_gpu,
            sea_contact_gpu,
            hull_afloat: None,
            sprites_gpu,
            foam_patches: Vec::new(),
            dry_boxes: Vec::new(),
            skin,
            ocean: None,
            time: 0.0,
            clock: 0.0,
        };
        r.tables.default_white = r.add_texture_rgba8(1, 1, &[255, 255, 255, 255], false);
        r.tables.default_normal = r.add_texture_rgba8(1, 1, &[128, 128, 255, 255], false);
        r.tables.default_wear = r.add_texture_rgba8(1, 1, &[255, 0, 0, 255], false);
        r
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Whether the batches are drawn as multi-draws (ADR 0047).
    pub fn multi_draw(&self) -> bool {
        self.multi_draw
    }

    /// Draws the batches as multi-draws, when the device can (`multi_draw_supported`), or one
    /// by one. What is drawn is the same either way.
    pub fn set_multi_draw(&mut self, on: bool) {
        self.multi_draw = on && self.multi_draw_supported;
    }

    /// Whether the device can draw the batches as multi-draws.
    pub fn multi_draw_supported(&self) -> bool {
        self.multi_draw_supported
    }

    /// Times the GPU's passes with timestamp queries (ADR 0050) when the device has
    /// `TIMESTAMP_QUERY` ([`timing_features`]), printing averages to stderr every 60 frames, or
    /// stops. Returns whether the GPU is timed now.
    pub fn set_gpu_timing(&mut self, on: bool) -> bool {
        if on != self.timer.on() {
            self.timer = timing::GpuTimer::new(&self.ctx.device, &self.ctx.queue, on);
        }
        self.timer.on()
    }

    /// Whether the GPU's passes are timed (ADR 0050).
    pub fn gpu_timing(&self) -> bool {
        self.timer.on()
    }

    /// How many timestamps the last frame timed wrote (0 when the GPU is not timed): for tests.
    #[doc(hidden)]
    pub fn gpu_queries_last_frame(&self) -> u32 {
        self.timer.last_used()
    }

    /// The GPU's times as last printed: `None` until 60 frames were read.
    pub fn gpu_summary(&self) -> Option<GpuSummary> {
        self.timer.summary()
    }

    /// What TAA's passes read of the screen-sized targets.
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

    /// Start TAA's history, each pixel's motion and the screen's reflection and bounce history
    /// (ADR 0036) afresh on the next frame: a cut, a jump of the eye, a new scene. Nothing else
    /// changes.
    pub fn reset_history(&mut self) {
        self.reset = true;
    }

    /// Whether frames wait on the screen's refresh (vsync), or are shown as soon as drawn
    /// (`AutoNoVsync`: mailbox or immediate where the surface has them, else still fifo).
    /// Nothing for an offscreen renderer.
    pub fn set_vsync(&mut self, vsync: bool) {
        let mode = present_mode(vsync);
        if let (Some(surface), Some(config)) = (&self.ctx.surface, &mut self.surface_config) {
            if config.present_mode != mode {
                config.present_mode = mode;
                surface.configure(&self.ctx.device, config);
            }
        }
    }

    /// Whether frames wait on the screen's refresh: true offscreen.
    pub fn vsync(&self) -> bool {
        self.surface_config
            .as_ref()
            .is_none_or(|c| c.present_mode == wgpu::PresentMode::AutoVsync)
    }

    /// Why the GPU can no longer draw (its device lost, or out of memory), once it cannot: the
    /// frames after draw nothing.
    pub fn device_failure(&self) -> Option<String> {
        self.failure
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Whether the window's surface was lost at the last frame: frames draw nothing until a new
    /// one is made on the window and given to [`Renderer::set_surface`].
    pub fn surface_lost(&self) -> bool {
        self.surface_lost
    }

    /// Draw to `surface` from now on, configured as the lost one was.
    pub fn set_surface(&mut self, surface: wgpu::Surface<'static>) {
        if let Some(config) = &self.surface_config {
            surface.configure(&self.ctx.device, config);
        }
        self.ctx.surface = Some(surface);
        self.surface_lost = false;
    }

    /// What the last frame drawn took on the CPU, part by part.
    pub fn timings(&self) -> &FrameTimings {
        &self.timings
    }

    /// Whether meshes added from now on go into the shared pool, so that a run of draws binds
    /// no buffers between them (ADR 0047); meshes already added stay where they are.
    pub fn set_pool_meshes(&mut self, pool: bool) {
        self.pool_meshes = pool;
    }

    pub fn pool_meshes(&self) -> bool {
        self.pool_meshes
    }

    /// Whether meshes added from now on get coarser levels and a depth chain (ADR 0051);
    /// meshes already added keep theirs. Without, each is drawn as given by every pass.
    pub fn set_lod_levels(&mut self, levels: bool) {
        self.lod_levels = levels;
    }

    /// Whether meshes added from now on have their LOD0 reordered for the vertex cache too
    /// (what is drawn near the eye then changes in its triangles' order).
    pub fn set_lod_reorder(&mut self, reorder: bool) {
        self.lod_reorder = reorder;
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

    /// The share of the window's size across and down the scene is drawn at, brought up to the
    /// window's before the tonemap (ADR 0063): held to `LEAST_RENDER_SCALE` ..= 1. The overlay
    /// is drawn at the window's size whatever it is. A change starts the history afresh.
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

    pub fn render_scale(&self) -> f32 {
        self.render_scale
    }

    /// How often the screen's targets and the frame's bind group were made again since the
    /// renderer was made: a size or a scale changed, the instances outgrew their buffer.
    pub fn remade(&self) -> (u32, u32) {
        self.remade
    }

    /// The size the scene is drawn at: the window's ([`Renderer::size`]) at a render scale of 1.
    pub fn scene_size(&self) -> (u32, u32) {
        self.scene
    }

    /// Every target sized by the window or the scene made again at their sizes now.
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
        self.ocean_gpu.set_targets(
            device,
            &self.targets.sea_mask_view,
            &self.targets.scene_depth_view,
        );
        self.clear_group = frame_group::make_clear_group(
            device,
            &self.layouts.clear,
            &self.targets,
            &self.linear_clamp,
        );
        self.post_gpu.resize(
            device,
            &self.targets,
            self.upscale.as_ref().map(|u| &u.view),
            &self.linear_clamp,
            &self.exposure_gpu.state,
            scene,
        );
        self.fxaa.resize(device, width, height);
        self.air.set_depth(device, &self.targets.depth_view);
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
        self.remake_frame_bind_group();
    }

    pub fn add_skinned_mesh(
        &mut self,
        vertices: &[SkinnedVertex],
        indices: &[u32],
    ) -> SkinnedMeshHandle {
        self.skin.add_mesh(&self.ctx.device, vertices, indices)
    }

    /// Skinned draws, with the joint palette their offsets index: drawn every frame until
    /// replaced by the next call.
    pub fn set_skinned(&mut self, items: &[SkinnedItem], palette: &[Mat4]) {
        self.skin.pending.clear();
        self.skin.pending.extend_from_slice(items);
        self.skin.pending_palette.clear();
        self.skin
            .pending_palette
            .extend(palette.iter().map(|m| m.to_cols_array_2d()));
    }

    /// The sprites of the next frames (lit transparent cards, drawn back to front after the
    /// sky and the sea), kept until replaced by the next call.
    pub fn set_sprites(&mut self, sprites: &[Sprite]) {
        self.sprites_gpu.pending.clear();
        self.sprites_gpu.pending.extend_from_slice(sprites);
    }

    /// Foam lying on the sea (at most MAX_FOAM_PATCHES, the first: the rest counted in
    /// `FrameStats::dropped`), kept until replaced.
    pub fn set_foam_patches(&mut self, patches: &[FoamPatch]) {
        self.dropped.foam_patches = patches.len().saturating_sub(MAX_FOAM_PATCHES) as u32;
        self.foam_patches.clear();
        self.foam_patches
            .extend_from_slice(&patches[..patches.len().min(MAX_FOAM_PATCHES)]);
    }

    /// The boxes the sea may be held off in (at most MAX_DRY_BOXES, the first: the rest counted
    /// in `FrameStats::dropped`), kept until replaced: [`DryBox`].
    pub fn set_dry_boxes(&mut self, holds: &[DryBox]) {
        self.dropped.dry_boxes = holds.len().saturating_sub(MAX_DRY_BOXES) as u32;
        self.dry_boxes.clear();
        self.dry_boxes
            .extend_from_slice(&holds[..holds.len().min(MAX_DRY_BOXES)]);
    }

    /// The hull afloat in the sea, kept until replaced (ADR 0048, 0066): the sea foams round it,
    /// and its plating wet against the sea (`Wet::sea`) dries where the sea has left it. None: no
    /// foam, and that plating wet against the sea as it stands only.
    pub fn set_hull_afloat(&mut self, hull: Option<HullAfloat>) {
        self.hull_afloat = hull;
    }

    /// Her rooms lit through their openings (ADR 0045), at most MAX_ROOMS and MAX_APERTURES
    /// (the first; the rest counted in `FrameStats::dropped`): what a face inside her in a
    /// room's box takes in place of the sky's dimmed irradiance. Kept until replaced.
    pub fn set_rooms(&mut self, rooms: &[RoomLight], apertures: &[Aperture]) {
        (self.dropped.rooms, self.dropped.apertures) = rooms::dropped(rooms, apertures);
        self.rooms_gpu.rooms.clear();
        self.rooms_gpu.rooms.extend_from_slice(rooms);
        self.rooms_gpu.apertures.clear();
        self.rooms_gpu.apertures.extend_from_slice(apertures);
    }

    /// Local lights, kept until replaced by the next call.
    pub fn set_lights(&mut self, lights: &[LocalLight]) {
        self.lights_gpu.lights.clear();
        self.lights_gpu.lights.extend_from_slice(lights);
    }

    /// How many lights keep cube shadows (nearest first), how far from the eye they still
    /// do, and how many atlas faces may be drawn per frame (six per light).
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

    /// The pool the renderer culls, batches and records on: idle between frames, so a game
    /// may make its frame's items on it too (ADR 0044).
    pub fn job_pool(&self) -> &std::sync::Arc<shoal_jobs::JobPool> {
        &self.jobs
    }
}

/// A pool of a thread per core, for a caller with none of its own to share (tools, examples):
/// a game makes one pool for its frame and hands it to the renderer and its own work alike.
pub fn pool_per_core() -> std::sync::Arc<JobPool> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::sync::Arc::new(JobPool::new(threads))
}

/// Whether the device can draw batches as multi-draws (ADR 0047): indirect draws with a first
/// instance. On D3D12 that first instance reaches the shader only through wgpu's
/// `VALIDATION_INDIRECT_CALL` (on unless `WGPU_VALIDATION_INDIRECT_CALL=0`).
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

/// The surface configured for the frame's size, and the format drawn to (an offscreen
/// renderer's, without a surface).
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

/// The present mode for vsync on or off.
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

    /// pbr.wgsl's `wire_widened`, from the frame's view_proj and height alone, reaches
    /// WIRE_LEAST_PX of the frame's pixels whichever way the eye looks, and keeps the constant.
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

    /// No shader raises `1 - x` to a power unheld: `x` from two unit vectors may round a hair
    /// over 1 (a lamp at the eye: the half vector is the view), and DXC's pow of the negative
    /// base is NaN (ADR 0053), a pixel black or white and blinking with the jitter.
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
