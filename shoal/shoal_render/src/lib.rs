//! Shoal's renderer: forward PBR on wgpu, HDR with bloom and AgX tonemapping, TAA (FXAA as a
//! fallback), soft cascaded sun shadows, a physically based sky and atmosphere with SH ambient
//! and volumetric fog (ADR 0035), colour grading, and instanced draws batched by material and
//! mesh.

mod antialias;
pub mod atmosphere;
pub mod camera;
mod contact;
mod cull;
mod exposure;
pub mod gpu;
mod gtao;
pub mod lighting;
mod lights;
mod livery;
mod lod;
pub mod mesh;
mod motion;
pub mod noise;
pub mod ocean;
mod ocean_sim;
pub mod ocean_spectrum;
mod overlay;
mod pool;
pub mod post;
mod probe;
mod probe_sh;
mod record;
pub mod rooms;
mod screen;
mod sea_contact;
mod shading;
mod skinned;
mod slots;
mod sprites;
mod ssgi;
mod ssr;
pub mod taa;
mod targets;
mod timing;
mod upload;

pub use antialias::Antialias;
pub use atmosphere::Atmosphere;
pub use camera::Camera;
pub use exposure::{ev100_to_exposure, Exposure, EXPOSURE_CENTRE_WEIGHT};
pub use gpu::{GpuContext, GpuInfo};
pub use lighting::Lighting;
pub use lights::{kelvin, lumens_to_candela, LightKind, LightShadow, LocalLight};
pub use livery::{
    code, glyph_bits, roman, Band, DraftMarks, Letters, Livery, PortRow, ALPHABET, GLYPHS, LETTERS,
    PORT_LINE, PORT_LINE_UNDER, PORT_ROWS, UP_TO_THE_SKY,
};
pub use lod::LodSettings;
pub use mesh::{MeshData, Vertex};
pub use ocean::{DryHold, FoamPatch, OceanSettings, MAX_DRY_HOLDS, MAX_FOAM_PATCHES};
pub use overlay::OverlayTarget;
pub use post::Grade;
pub use probe::{RoomProbe, PROBE_MIPS, PROBE_SIZE};
pub use rooms::{Aperture, Beyond, RoomLight, MAX_APERTURES, MAX_ROOMS};
pub use screen::{IndirectQuality, IndirectSettings};
pub use sea_contact::{HullAfloat, HULL_PAST, HULL_STATIONS};
pub use shading::{Cloth, Eye, Shading};
pub use skinned::{SkinnedItem, SkinnedMeshHandle, SkinnedVertex};
pub use sprites::{Sprite, SpriteShape};
pub use taa::PostFx;
pub use timing::{timing_features, GpuSummary};
pub use upload::{Added, BcFormat};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use wgpu::util::DeviceExt;

use targets::{BloomChain, Targets};

pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SHADOW_SIZE: u32 = 2048;
pub const CASCADES: usize = 4;
const SHADOW_DISTANCE: f32 = 160.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeshHandle(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MaterialHandle(pub u32);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TextureHandle(pub u32);

/// A PBR metallic-roughness material, as glTF defines it.
#[derive(Clone, Debug)]
pub struct MaterialDesc {
    pub base_color: Vec4,
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: Vec3,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    /// 0 = opaque; otherwise fragments with alpha below it are cut.
    pub alpha_cutoff: f32,
    pub base_color_tex: Option<TextureHandle>,
    pub normal_tex: Option<TextureHandle>,
    /// R occlusion, G roughness, B metallic.
    pub orm_tex: Option<TextureHandle>,
    pub uv_scale: [f32; 2],
    pub uv_offset: [f32; 2],
    pub casts_shadow: bool,
    /// Riveted plate and its weathering laid over the material (ADR 0026); none by default.
    pub plating: Option<Plating>,
    /// Ice laid over the material (ADR 0031); none by default. Over plating where both are.
    pub ice: Option<Ice>,
    /// A livery laid over its plating (ADR 0038): paint by height, ports, lettering, rust. Drawn
    /// only over plating; none by default.
    pub livery: Option<Livery>,
    /// Opaque, or seen through (ADR 0028): drawn after the opaque scene, the sea and the sky,
    /// back to front. Opaque by default.
    pub surface: Surface,
    /// How its light is worked out (ADR 0039): standard GGX by default; skin, hair, cloth and
    /// eyes their own.
    pub shading: Shading,
}

/// Whether a material hides what is behind it (ADR 0028).
///
/// A see-through material is drawn in the transparent pass: after the opaque scene, the sea and
/// the sky, its items back to front by their bounding spheres' middles, the depth tested and
/// never written, lit by the sun, the sky and the lamps as the opaque pass lights. It casts no
/// shadow, does not hold the sea off (`LAYER_NO_SEA`) and is left out of a room probe's
/// capture. On a skinned mesh it is drawn opaque.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Surface {
    #[default]
    Opaque,
    /// Thin glass: its body (`base_color`, its textures) covers `base_color.a` of what is
    /// behind it, and the sky, the room and the lights it mirrors are added over that, not
    /// scaled by the cover, so a clear pane still shines at a grazing look. Seen from both faces.
    Glass,
    /// A body of water seen from above, its face the mesh: [`Water`]. `roughness` is its still
    /// face's, `emissive` is added (light from under it). Its back faces are not drawn.
    Water(Water),
    /// A window's glass on a wall with no hole cut behind it (ADR 0034): drawn opaque, in the
    /// lit pass, its body `base_color` as any glossy dark face. In the open air it mirrors the
    /// open air as it is (the sky, its clouds, the sea under the horizon); inside a ship it
    /// mirrors the room (its probe) and, where `through` is not zero, shows the open air
    /// beyond it: [`Window`].
    Window(Window),
}

/// A window's glass (ADR 0034). Seen from inside a ship (`LAYER_INSIDE`) with `through` above
/// zero, it shows what lies beyond it along the view, as far as the eye sees: the sky with its
/// sun and clouds over the horizon, the sea under it (its Fresnel mirror of the sky, its deep
/// body, the haze over the far sea) or, below the sea's face, the dim green under it; a
/// function of the frame's light and the match's clock, as the sky is. The eye that has set
/// its exposure for a dim room sees the day through the glass many stops over white: the view
/// is kept `knee` (pre-exposed, 1 white) and over it to `keep` of its stops, as an eye looking
/// at the window adapts to it, so the sky's gradient, the horizon, the sea and the clouds still
/// read. What the glass mirrors is added over the view, unkept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// How much of the light beyond each channel the glass lets through (linear rgb): zero
    /// for a pane with the dark behind it, which only mirrors.
    pub through: Vec3,
    /// The pre-exposed luminance the view through is kept to as it is (1 white); 0 keeps it all.
    pub knee: f32,
    /// The share of each stop over `knee` the view keeps (1 all of it).
    pub keep: f32,
    /// How far the old glass's waviness turns the view, radians.
    pub wave: f32,
    /// The salt and grime on the glass: the share of the day's light on its outer face it
    /// scatters into the view through.
    pub haze: f32,
}

impl Window {
    /// Old ship's glass, its view through kept as an eye adapted to a lamp-lit room sees a
    /// window by day.
    pub const CLEAR: Window = Window {
        through: Vec3::new(0.8, 0.84, 0.82),
        knee: 0.5,
        keep: 0.3,
        wave: 0.006,
        haze: 0.03,
    };

    /// Glass with the dark behind it, mirroring only.
    pub const DARK: Window = Window {
        through: Vec3::ZERO,
        ..Window::CLEAR
    };
}

impl Default for Window {
    fn default() -> Self {
        Window::CLEAR
    }
}

/// Water seen from above (ADR 0028): it shows the opaque scene behind its face bent by its
/// ripples, less what the water the view crosses absorbs (Beer–Lambert, metres from its face to
/// the scene behind it along the view), plus the light its body scatters, and mirrors the room
/// and the sky by Fresnel. Where the scene behind lies within `contact` of its face (a wall, a
/// leg, a floor coming out of it) a broken line of scum marks the water's edge. Its ripples run
/// on the renderer's `clock`, so a moment of a match always shows the same ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// What a metre of it takes away of each channel (extinction, per metre; linear rgb).
    pub absorb: Vec3,
    /// The light its body sends back as a share of the light falling on it, where it is deep
    /// (linear rgb): the colour it turns to over a dark floor.
    pub scatter: Vec3,
    /// How far the view bends at its face: 0 none, 1 water's (index of refraction 1.333).
    pub refraction: f32,
    /// The ripples' steepest slope (their sum's), and the longest one's length in metres; each
    /// of the others is 0.62 the last's length.
    pub ripple: f32,
    pub ripple_length: f32,
    /// How near its face the scene behind lies for the scum of its edge, metres.
    pub contact: f32,
    /// How much it blurs what is behind it: metres of blur for each metre of water crossed.
    pub murk: f32,
    /// Whether it lies still or flows, and how (ADR 0055).
    pub flow: Flow,
}

/// How a water's face moves (ADR 0055). Water that flows reads its flow at each corner of its
/// mesh: the tangent's direction (its own mesh's axes) and, in the tangent's `w`, its speed in
/// metres a second. Its ripples are carried downstream at that speed (a flow map: two copies of
/// them, each carried from where it started for a period, blended so neither is carried far),
/// shorter and steeper the faster it goes, and whitewater broken up over it where it is fast.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Flow {
    /// Its ripples run every way on the world's level, as on a tank's water: its corners'
    /// tangents are not read.
    #[default]
    Still,
    /// A body of water flowing over its face: whitewater covers about half of it where it goes
    /// `foam` metres a second.
    Body { foam: f32 },
    /// A sheet of water `thick` metres thick falling down its face (a pour), its whitewater
    /// streaked down it as a `Body`'s; its edges (uv x 0 and 1) ragged, what is behind seen
    /// through it as through so much water.
    Sheet { thick: f32, foam: f32 },
    /// Froth over other water: its whitewater alone, the rest of it clear (blended over what is
    /// drawn already); fading out short of its uv's round (0.5 from its uv's middle) where
    /// `round`, else covering its whole face.
    Froth { round: bool },
}

impl Flow {
    /// As clear.wgsl reads it (`Material.see_flow`): the kind (0 still, 1 a body, 2 a sheet,
    /// 3 froth), its foam's speed, a sheet's thickness, and froth's round (1) or not.
    fn packed(&self) -> [f32; 4] {
        match *self {
            Flow::Still => [0.0; 4],
            Flow::Body { foam } => [1.0, foam.max(0.0), 0.0, 0.0],
            Flow::Sheet { thick, foam } => [2.0, foam.max(0.0), thick.max(1e-3), 0.0],
            Flow::Froth { round } => [3.0, 0.0, 0.0, if round { 1.0 } else { 0.0 }],
        }
    }
}

impl Water {
    /// A North-Atlantic water come in through her plating: murky and green-blue, red gone
    /// within a few metres and blue before green (plankton and the silt of her holds), a floor
    /// under a metre of it still seen, its stairs lost below three.
    pub const MURKY: Water = Water {
        absorb: Vec3::new(0.60, 0.24, 0.32),
        scatter: Vec3::new(0.020, 0.070, 0.060),
        refraction: 1.0,
        ripple: 0.06,
        ripple_length: 0.6,
        contact: 0.05,
        murk: 0.04,
        flow: Flow::Still,
    };
}

impl Default for Water {
    fn default() -> Self {
        Water::MURKY
    }
}

impl Surface {
    /// Whether it is drawn in the transparent pass (a window is drawn opaque).
    pub fn see_through(&self) -> bool {
        matches!(self, Surface::Glass | Surface::Water(_))
    }

    /// As the material's uniform carries it (pbr.wgsl's `Material.see_*`): absorb and the kind
    /// (0 opaque, 1 glass, 2 water, 3 window); scatter and murk; refraction, ripple, its
    /// length, contact; its flow (`Flow::packed`). A window's: through and its kind; knee,
    /// keep, wave, haze; zeros.
    fn packed(&self) -> [[f32; 4]; 4] {
        match self {
            Surface::Opaque => [[0.0; 4]; 4],
            Surface::Glass => [[0.0, 0.0, 0.0, 1.0], [0.0; 4], [0.0; 4], [0.0; 4]],
            Surface::Water(w) => [
                w.absorb.max(Vec3::ZERO).extend(2.0).into(),
                w.scatter.max(Vec3::ZERO).extend(w.murk.max(0.0)).into(),
                [
                    w.refraction.clamp(0.0, 1.0),
                    w.ripple.max(0.0),
                    w.ripple_length.max(1e-3),
                    w.contact.max(1e-4),
                ],
                w.flow.packed(),
            ],
            Surface::Window(w) => [
                w.through.max(Vec3::ZERO).extend(3.0).into(),
                [
                    w.knee.max(0.0),
                    w.keep.clamp(0.0, 1.0),
                    w.wave.max(0.0),
                    w.haze.max(0.0),
                ],
                [0.0; 4],
                [0.0; 4],
            ],
        }
    }
}

/// Riveted steel plate laid over a material by its fragment stage (ADR 0026): no texture, so
/// it is crisp up close, fades to its average far off and costs no memory. Laid out on the
/// material's own places, in metres (its `uv` before `uv_scale` and `uv_offset`): `u` along
/// the plates, `v` up across them.
///
/// - **Strakes**: a seam every `strake` up `v` (one at `seam`), a row of rivets `rows` either
///   side of it. The seam itself (its strap or lap) is the material's own textures'.
/// - **Butts**: each strake's plates `length` long, their butts staggered from strake to strake,
///   each a fine groove and two columns of rivets either side.
/// - **Frames**: a column of rivets every `frame` along `u`, and each plate dished in a few
///   millimetres between its frames and seams (a hull's "hungry horse" look in grazing light).
/// - **Weathering**: slow blotches of tone and gloss, each plate a little its own, and grime
///   (`grime`'s colour) in streaks run down from each seam on upright faces and in the seams'
///   crevices; `tide` metres either side of `v = 0` a scum band (her boot line).
///
/// `relief` scales the shape (rivets, dishing, plates' lean), `weather` the weathering; both 0
/// to about 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plating {
    pub strake: f32,
    pub seam: f32,
    pub rows: f32,
    /// A rivet head's radius; rivets are pitched 4.5 radii apart.
    pub rivet: f32,
    pub length: f32,
    pub frame: f32,
    pub relief: f32,
    pub weather: f32,
    /// Linear colour.
    pub grime: Vec3,
    pub tide: f32,
}

impl Plating {
    /// As the material's uniform carries it (pbr.wgsl's `Material.plate`): none is zeros.
    fn packed(plating: Option<&Plating>) -> [[f32; 4]; 3] {
        match plating {
            None => [[0.0; 4]; 3],
            Some(p) => [
                [p.strake, p.seam, p.rows, p.rivet],
                [p.length, p.frame, p.relief, p.weather],
                p.grime.extend(p.tide).into(),
            ],
        }
    }
}

/// An iceberg's ice laid over a material by its fragment stage (ADR 0031, 0049, ice.wgsl), over
/// its base colour (the white of its fresh snow): snow on what faces up, granular (bumps `grain`
/// metres across and finer, leaning its normal by `relief`) and rough; bare glacial ice on steep
/// and overhanging faces, glossy, pale blue-cyan by `glaze`; creases and crevasses toward `deep`
/// by `blue`, shaded; wet up to `band` metres over the sea (world y = 0), darker and bluer by
/// `wet`, nearly a mirror; light coming through it by `through`, cyan through thin ice and blue
/// through thick (its path through the ice read off the sun's shadow map); and flakes that
/// sparkle in the sun by `sparkle`. `snow` (0…1) is how much what faces up is snow. Strengths 0
/// to about 1.
///
/// Its mesh lays it out in metres on its `uv`, and carries each corner's curve in its tangent's
/// w: 2 plus a number from −1 (deep in a crease) to 1 (a thin, sharp edge), its bitangent
/// (n × t) along `v`. A material with ice has no normal map (`normal_scale` 0). Under the sea
/// the ocean shows it through the water as a pale turquoise body (ocean.wgsl, the sea mask's
/// `SEA_MASK_ICE`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ice {
    pub grain: f32,
    pub relief: f32,
    pub blue: f32,
    pub glaze: f32,
    pub band: f32,
    pub wet: f32,
    pub through: f32,
    pub snow: f32,
    /// Linear colour.
    pub deep: Vec3,
    pub sparkle: f32,
}

impl Ice {
    /// As the material's uniform carries it, in plating's place (pbr.wgsl's `Material.plate`):
    /// its grain negated, which no plating's strake is.
    fn packed(&self) -> [[f32; 4]; 3] {
        [
            [-self.grain.max(1e-4), self.relief, self.blue, self.glaze],
            [self.band, self.wet, self.through, self.snow],
            self.deep.extend(self.sparkle).into(),
        ]
    }
}

impl Default for MaterialDesc {
    fn default() -> Self {
        Self {
            base_color: Vec4::ONE,
            metallic: 0.0,
            roughness: 0.6,
            emissive: Vec3::ZERO,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            alpha_cutoff: 0.0,
            base_color_tex: None,
            normal_tex: None,
            orm_tex: None,
            uv_scale: [1.0, 1.0],
            uv_offset: [0.0, 0.0],
            casts_shadow: true,
            plating: None,
            surface: Surface::Opaque,
            ice: None,
            shading: Shading::Standard,
            livery: None,
        }
    }
}

/// Rendering layers (bit masks), as HDRP's: what stands in the open air, and what is inside
/// a ship, which the sky barely lights (`Lighting::inside_sky`) and her lamps do.
pub const LAYER_OPEN_AIR: u32 = 1;
pub const LAYER_INSIDE: u32 = 2;
/// The sea is not drawn where this is the nearest surface: her inside, open wells included
/// (Unity: the sea's excluder, HDRP's water exclusion), so the sea's surface does not cut
/// through her rooms and holds.
pub const LAYER_NO_SEA: u32 = 4;
/// The format of the mask the depth prepass writes for `LAYER_NO_SEA`.
pub(crate) const SEA_MASK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// How wet an item is (ADR 0016): `amount` (0 dry … 1 soaked) of its faces lower than the
/// world height `below` — a band fading over `WET_EDGE` metres there — darkened and made glossy
/// as wet paint, steel and wood are (Lagarde's wet surfaces: albedo toward its square, roughness
/// toward `WET_ROUGHNESS`). `below` infinite wets it all (a soaked deck).
///
/// With `sea` set (`Wet::sea`, ADR 0048) `below` is a reach over the sea as drawn instead: wet
/// up to that far, and a share of the waves' height more, over the live sea's face at each
/// point, its top edge ragged; and, for her (`Renderer::set_hull_afloat`), wherever the sea has
/// stood on her over the last minutes, drying since.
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
    /// Drawn as a wire (ADR 0025): its mesh modelled along its +X, each corner's y and z its
    /// offset from that axis, its paint's u along X and v round it in units of its own space.
    /// Far off, the lit passes push each corner out from the axis to `WIRE_LEAST_PX` of a
    /// pixel, so a stay or an aerial thinner than a pixel is still drawn whole, a pixel wide,
    /// rather than broken into dashes or lost; near, it is drawn as modelled. Its paint is laid
    /// on in metres however far its transform stretches it. Shadows are cast at its true
    /// thickness.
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

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlobalsU {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    sun_dir: [f32; 4],
    sun_color: [f32; 4],
    sky_params: [f32; 4],
    fog: [f32; 4],
    sh: [[f32; 4]; 9],
    cascade_vp: [[[f32; 4]; 4]; CASCADES],
    cascade_splits: [f32; 4],
    shadow_params: [f32; 4],
    screen: [f32; 4],
    clouds: [f32; 4],
    /// x: `Renderer::clock`; y: the frame's place in the TAA sequence, which steps the
    /// shadows' blue noise (0 without TAA).
    clock: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct InstanceU {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialU {
    base_color: [f32; 4],
    emissive: [f32; 4],
    params: [f32; 4],
    uv_xform: [f32; 4],
    /// `Plating::packed`.
    plate: [[f32; 4]; 3],
    /// `Surface::packed`.
    see: [[f32; 4]; 4],
    /// `Shading::packed`.
    shading: [[f32; 4]; 2],
    /// `Livery::packed`.
    livery: [[f32; 4]; livery::LIVERY_VEC4S],
}

impl MaterialU {
    /// A material's uniform as pbr.wgsl's `Material` reads it.
    fn of(m: &MaterialDesc) -> MaterialU {
        MaterialU {
            base_color: m.base_color.into(),
            emissive: m.emissive.extend(m.alpha_cutoff).into(),
            params: [
                m.metallic,
                m.roughness,
                m.normal_scale,
                m.occlusion_strength,
            ],
            uv_xform: [m.uv_scale[0], m.uv_scale[1], m.uv_offset[0], m.uv_offset[1]],
            plate: m
                .ice
                .as_ref()
                .map_or_else(|| Plating::packed(m.plating.as_ref()), Ice::packed),
            see: m.surface.packed(),
            shading: m.shading.packed(),
            livery: Livery::packed(m.livery.as_ref()),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PostU {
    exposure: f32,
    bloom_strength: f32,
    vignette: f32,
    frame: f32,
    grain: f32,
    /// 1 when the grade's table is read.
    graded: f32,
    lut_size: f32,
    /// How far the rods take over where the frame is dim (`Lighting::purkinje`).
    purkinje: f32,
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
    pub(crate) pooled: Option<(u32, u32)>,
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

pub(crate) struct GpuMaterial {
    bind_group: wgpu::BindGroup,
    /// Its uniform (`MaterialU`), written again by `update_material`.
    uniform: wgpu::Buffer,
    casts_shadow: bool,
    /// What it was made from, for a copy made with a change (`material_desc`).
    desc: MaterialDesc,
}

struct GpuTexture {
    view: wgpu::TextureView,
}

/// What the globals are written from: a frame's camera, or a probe face's.
struct GlobalsSetup {
    view: Mat4,
    proj: Mat4,
    position: Vec3,
    cascades: [Mat4; CASCADES],
    splits: [f32; CASCADES],
    size: (u32, u32),
    capture: bool,
    /// The projection's jitter in NDC (TAA), and the frame's place in its sequence.
    jitter: Vec2,
    noise_frame: f32,
}

struct Prepared {
    main: Vec<Batch>,
    shadow: Vec<Vec<Batch>>,
    faces: Vec<Vec<Batch>>,
    skin: Vec<SkinBatch>,
    /// The see-through items the eye sees, back to front (ADR 0028).
    clear: Vec<Batch>,
    /// Whether any of them is water, which reads the scene behind it (the colour copy).
    refracts: bool,
}

struct SkinBatch {
    mesh: SkinnedMeshHandle,
    material: MaterialHandle,
    start: u32,
    count: u32,
}

struct Batch {
    mesh: MeshHandle,
    material: MaterialHandle,
    start: u32,
    count: u32,
    /// Its draw's arguments' place in the frame's (`Renderer::draw_args`): a pass's batches
    /// follow one another there, so a stretch of them is one multi-draw (ADR 0047).
    draw: u32,
    /// The level of detail its mesh is drawn at (ADR 0051): 0 the mesh as added.
    lod: u8,
}

pub struct Renderer {
    pub ctx: GpuContext,
    /// How long the last frame `render_with` drew took to record on the CPU (culling, sorting,
    /// instances, passes), apart from waiting for its target.
    pub encoded_in: std::time::Duration,
    /// How much of that the last frame's culling, batching and instance upload took
    /// (`prepare_instances`).
    pub prepared_in: std::time::Duration,
    /// How much of that the queue took to hand out the instances' staging memory (on wgpu's
    /// noop backend a fresh zeroed allocation; on D3D12 placed memory).
    pub staged_in: std::time::Duration,
    /// How long the last frame `render_with` drew took to submit its command buffers and
    /// present (wgpu's checks of the buffers' resources and the backend's submission):
    /// `queued_in` and `presented_in` together.
    pub submitted_in: std::time::Duration,
    /// How long the last frame `render_with` drew waited for its target
    /// (`Surface::get_current_texture`): long when the GPU or the swap chain is behind.
    pub acquired_in: std::time::Duration,
    /// How long its `Queue::submit` took.
    pub queued_in: std::time::Duration,
    /// How long its `Queue::present` took.
    pub presented_in: std::time::Duration,
    /// The last batching's phases (`prepare_instances`), each the ms from its start to the
    /// phase's end, as `SHOAL_PROFILE=1` prints them: for benches.
    pub prepare_marks: Vec<(&'static str, f64)>,
    /// How many runs a frame's passes are cut into and recorded in parallel (ADR 0018): 1
    /// records them all on the calling thread, as before; n > 1 cuts n runs however small;
    /// 0 (the default) cuts as many as the pool has threads (at most 8), none too small to be
    /// worth a thread. `SHOAL_SERIAL_RECORD=1` sets 1 and `SHOAL_RECORD_JOBS=n` sets n.
    pub record_jobs: usize,
    surface_config: Option<wgpu::SurfaceConfiguration>,
    output_format: wgpu::TextureFormat,
    /// What `SHOAL_PROFILE` asks for, read once.
    profile: timing::Profile,
    /// The GPU's timestamps (`SHOAL_PROFILE=gpu`, ADR 0050).
    timer: timing::GpuTimer,
    width: u32,
    height: u32,
    frame: u64,

    targets: Targets,
    bloom: BloomChain,

    globals: wgpu::Buffer,
    post: wgpu::Buffer,
    instances: wgpu::Buffer,
    instance_capacity: u64,
    /// Each batch's draw arguments this frame, by `Batch::draw` (ADR 0047), and how many the
    /// buffer holds.
    draw_args: wgpu::Buffer,
    draw_args_capacity: u64,
    /// Whether the batches of a pass are drawn as multi-draws (ADR 0047), and whether the
    /// device can (`multi_draw_supported`).
    multi_draw: bool,
    multi_draw_supported: bool,
    /// Static meshes sub-allocated in a few large buffers (ADR 0047).
    mesh_pool: pool::MeshPool,
    /// Whether meshes added from now on go into the pool (`SHOAL_MESH_POOL=0` turns it off):
    /// a run of draws then binds no buffers between them.
    pub pool_meshes: bool,
    /// How many draw commands the last frame's passes recorded, a multi-draw counted once
    /// (`FrameStats::draw_calls` counts the draws it holds).
    pub recorded_draws: u32,
    /// Which level of detail each pass draws an item at, and which casters a cascade leaves out
    /// (ADR 0051): read every frame. `SHOAL_LOD=0` starts it `LodSettings::OFF`.
    pub lod: LodSettings,
    /// Whether meshes added from now on get coarser levels and a depth chain, and whether the
    /// camera's LOD0 is reordered for the vertex cache too (ADR 0051). `SHOAL_LOD=0` turns the
    /// levels off (each mesh then drawn as given, by every pass); `SHOAL_LOD_REORDER=1` turns
    /// the reordering on (off by default: what is drawn near the eye stays bit for bit).
    pub lod_levels: bool,
    pub lod_reorder: bool,
    /// The eye levels are chosen from, and its pixels per metre at a metre's distance: written
    /// with the globals (a frame's camera, or a probe face's).
    lod_eye: (Vec3, f32),
    /// The last frame's batch order and a hash of the (material, mesh) of each item it was
    /// worked out for: a frame drawing the same items in the same order reuses it.
    order_cache: (u64, Vec<u32>),
    /// What batching keeps from frame to frame.
    scratch: Scratch,

    frame_layout: wgpu::BindGroupLayout,
    frame_bind_group: wgpu::BindGroup,
    material_layout: wgpu::BindGroupLayout,
    shadow_layout: wgpu::BindGroupLayout,
    shadow_bind_groups: Vec<wgpu::BindGroup>,
    shadow_uniforms: Vec<wgpu::Buffer>,
    _shadow_map: wgpu::Texture,
    shadow_layer_views: Vec<wgpu::TextureView>,
    shadow_array_view: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    material_sampler: wgpu::Sampler,
    linear_clamp: wgpu::Sampler,

    pbr_pipeline: wgpu::RenderPipeline,
    sky_pipeline: wgpu::RenderPipeline,
    pbr_depth_pipeline: wgpu::RenderPipeline,
    /// The transparent pass (ADR 0028): its pipeline, and the copies of the scene it reads.
    clear_pipeline: wgpu::RenderPipeline,
    clear_layout: wgpu::BindGroupLayout,
    clear_group: wgpu::BindGroup,
    /// Where the globals were last written from: the eye see-through items are sorted from.
    eye: Vec3,
    screen_gpu: screen::ScreenGpu,
    /// The screen-space indirect light (ADR 0036): GTAO, reflections, the bounce and contact
    /// shadows, read every frame.
    pub indirect: IndirectSettings,
    probe_sh: probe_sh::ProbeSh,
    /// The camera's exposure (ADR 0002).
    pub exposure: Exposure,
    /// The anti-aliasing, read every frame: TAA by default, FXAA the fallback.
    pub antialias: Antialias,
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
    grade_lut: post::GradeLut,
    exposure_gpu: exposure::ExposureGpu,
    lights_gpu: lights::LightsGpu,
    probe_gpu: probe::ProbeGpu,
    rooms_gpu: rooms::RoomsGpu,
    point_shadow_pipeline: wgpu::RenderPipeline,
    tile_clear_pipeline: wgpu::RenderPipeline,
    last_frame: Option<std::time::Instant>,
    bench_target: Option<(u32, u32, wgpu::TextureView)>,
    shadow_pipeline: wgpu::RenderPipeline,
    tonemap_pipeline: wgpu::RenderPipeline,
    tonemap_layout: wgpu::BindGroupLayout,
    tonemap_bind_group: wgpu::BindGroup,
    bloom_down_first: wgpu::RenderPipeline,
    bloom_down: wgpu::RenderPipeline,
    bloom_up: wgpu::RenderPipeline,
    bloom_layout: wgpu::BindGroupLayout,

    /// Meshes, materials and textures by handle; a removed one's slot is taken again (ADR 0016).
    meshes: slots::Slots<MeshSlot>,
    /// The pool culling and batching run on.
    jobs: std::sync::Arc<shoal_jobs::JobPool>,
    /// Whether the sun gives any light: below the horizon its cascades are skipped.
    sun_casts: bool,
    /// Last frame's cascade view-projections, for culling shadow casters.
    cascade_mats: [Mat4; CASCADES],
    view_proj: Mat4,
    materials: slots::Slots<GpuMaterial>,
    textures: slots::Slots<GpuTexture>,
    default_white: TextureHandle,
    default_normal: TextureHandle,

    /// The sky, the atmosphere and the fog's tables and volumes (ADR 0035).
    air: atmosphere::AirGpu,
    ocean_gpu: ocean::OceanGpu,
    /// Where the sea meets her (ADR 0048): the frame's bindings 34 to 36, and the hull given.
    sea_contact_gpu: sea_contact::SeaContactGpu,
    hull_afloat: Option<HullAfloat>,
    sprites_gpu: sprites::SpritesGpu,
    foam_patches: Vec<FoamPatch>,
    dry_holds: Vec<DryHold>,
    skin: skinned::SkinGpu,
    /// The open sea, drawn when set.
    pub ocean: Option<OceanSettings>,
    /// Seconds, for waves and other animated shading.
    pub time: f32,
    /// Seconds of the match shown (its ticks' clock, not the wall's), for shading that must be
    /// the same at the same moment of a match: water's ripples (ADR 0028). 0 by default.
    pub clock: f32,
}

/// An instance's bytes in the instance buffer.
const INSTANCE_SIZE: usize = std::mem::size_of::<InstanceU>();
/// A draw's arguments in `Renderer::draw_args` (`wgpu::util::DrawIndexedIndirectArgs`).
const DRAW_ARGS_SIZE: u64 = 20;
/// Instances one job of the upload copies.
const INSTANCES_PER_UPLOAD_JOB: usize = 4096;
/// A model matrix's bytes: the first half of an instance, all a shadow pass reads of it.
const MODEL_SIZE: usize = std::mem::size_of::<[[f32; 4]; 4]>();
/// Items one job of the culling works through.
const SEEN_PER_JOB: usize = 1024;

/// Bits of an item's mask beside its passes (bit 0 the camera, bit 1 + c shadow cascade c):
/// whether it casts at all, whether the camera sees it as a see-through item (which no other
/// pass draws), and whether that is water.
const CASTS: u8 = 0x80;
const SEEN_CLEAR: u8 = 0x20;
const WATER: u8 = 0x40;

/// An item as the passes read it after culling, by its place in the batch order: its bounding
/// sphere in the world, its mesh and material, and which passes see it.
#[derive(Clone, Copy)]
struct Seen {
    sphere: Vec4,
    mesh: MeshHandle,
    material: MaterialHandle,
    mask: u8,
    /// Drawn at LOD0 by every pass (a wire, ADR 0025: its corners are its axis's offsets).
    fixed: bool,
}

impl Seen {
    /// Seen by no pass.
    const NONE: Seen = Seen {
        sphere: Vec4::ZERO,
        mesh: MeshHandle(0),
        material: MaterialHandle(0),
        mask: 0,
        fixed: false,
    };

    /// Item `it` culled: `bounds` holds each mesh's sphere (none for a removed or empty mesh),
    /// `looks` each material's (casts a shadow, is seen through, is water).
    fn of(
        it: &DrawItem,
        bounds: &[Option<Vec4>],
        looks: &[Option<(bool, bool, bool)>],
        cam_f: &cull::Frustum,
        cascade_f: &[cull::Frustum],
    ) -> Seen {
        let drawn = bounds.get(it.mesh.0 as usize).copied().flatten();
        let look = looks.get(it.material.0 as usize).copied().flatten();
        let (Some(bound), Some((casts, clear, water))) = (drawn, look) else {
            return Seen {
                mesh: it.mesh,
                material: it.material,
                ..Seen::NONE
            };
        };
        let sphere = cull::world_sphere(bound, &it.transform);
        let mut mask = match (cam_f.sees(sphere), clear) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) if water => SEEN_CLEAR | WATER,
            (true, true) => SEEN_CLEAR,
        };
        if casts {
            mask |= CASTS;
            for (c, f) in cascade_f.iter().enumerate() {
                if f.sees(sphere) {
                    mask |= 2 << c;
                }
            }
        }
        Seen {
            sphere,
            mesh: it.mesh,
            material: it.material,
            mask,
            fixed: it.wire,
        }
    }
}

/// The lists `prepare_instances` fills every frame, kept for their memory (ADR 0040).
#[derive(Default)]
struct Scratch {
    /// Each item by its place in the batch order.
    seen: Vec<Seen>,
    masks: Vec<u8>,
    /// Each item's model by its place in the batch order, and last frame's (a frame's, not a
    /// probe face's): the motion's last models when the list is the same.
    models: Vec<[[f32; 4]; 4]>,
    last_models: Vec<[[f32; 4]; 4]>,
    /// The camera's pass and each cascade's: their places and batches.
    passes: Vec<(Vec<u32>, Vec<Batch>)>,
    casters: Vec<u32>,
    /// Last frame's models of the prepass's instances.
    prev: Vec<[[f32; 4]; 4]>,
    /// Each item's (material << 16 | mesh), in the list's order, and the keys the batch
    /// order is sorted on (ADR 0044).
    pairs: Vec<u32>,
    sort: SortScratch,
}

/// The item at place `k` of the batch order appended to a pass, drawn at level `lod`: `k` kept
/// in `slots` for its instance, and the pass's last batch grown when it draws the same mesh,
/// material and level, else a new one begun.
fn add_to_batches(
    slots: &mut Vec<u32>,
    batches: &mut Vec<Batch>,
    mesh: MeshHandle,
    material: MaterialHandle,
    lod: u8,
    k: u32,
) {
    slots.push(k);
    let n = slots.len() as u32 - 1;
    match batches.last_mut() {
        Some(b) if b.mesh == mesh && b.material == material && b.lod == lod => b.count += 1,
        _ => batches.push(Batch {
            mesh,
            material,
            start: n,
            count: 1,
            draw: 0,
            lod,
        }),
    }
}

/// A pass's items gathered into batches, in batch order, each at the level the pass chose for
/// it (ADR 0051). The items of one mesh and material follow one another in the batch order;
/// those at LOD0 are batched as they come, as without levels, and those at coarser levels held
/// until the mesh or material changes, then batched level by level after them. So a pass whose
/// items are all at LOD0 has the batches it had without levels, in the same order.
struct Gather {
    held: [Vec<u32>; lod::MAX_LEVELS],
    run: Option<(MeshHandle, MaterialHandle)>,
    /// `lod::DEPTH` for a depth-only pass (its levels the depth chain's), else 0.
    chain: u8,
}

impl Gather {
    fn new(chain: u8) -> Gather {
        Gather {
            held: Default::default(),
            run: None,
            chain,
        }
    }

    /// Item `k` drawn at level `level` of the pass's chain.
    fn add(&mut self, slots: &mut Vec<u32>, batches: &mut Vec<Batch>, s: &Seen, level: u8, k: u32) {
        if self.run != Some((s.mesh, s.material)) {
            self.flush(slots, batches);
            self.run = Some((s.mesh, s.material));
        }
        if level == 0 {
            add_to_batches(slots, batches, s.mesh, s.material, self.chain, k);
        } else {
            self.held[level as usize].push(k);
        }
    }

    /// The run's coarser levels batched, each after the last.
    fn flush(&mut self, slots: &mut Vec<u32>, batches: &mut Vec<Batch>) {
        let Some((mesh, material)) = self.run.take() else {
            return;
        };
        for (level, held) in self.held.iter_mut().enumerate().skip(1) {
            for &k in held.iter() {
                let lod = level as u8 | self.chain;
                add_to_batches(slots, batches, mesh, material, lod, k);
            }
            held.clear();
        }
    }
}

/// A list's meshes and materials in order, hashed: the same list hashes the same, and keeps
/// last frame's batch order.
fn list_hash(items: &[DrawItem]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325 ^ items.len() as u64;
    for it in items {
        hash = (hash ^ ((u64::from(it.material.0) << 32) | u64::from(it.mesh.0)))
            .wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// What the batch order needs of a new list (ADR 0044), in one pass over its items.
struct ListKeys {
    /// Whether every handle is under 2^16.
    narrow: bool,
    /// One more than the highest mesh handle.
    meshes: u32,
}

/// The list's keys, and each item's (material << 16 | mesh) into `pairs` (its low 16 bits of
/// each while the handles are not narrow).
fn list_keys(items: &[DrawItem], pairs: &mut Vec<u32>) -> ListKeys {
    pairs.clear();
    let (mut wide, mut meshes) = (0u32, 0u32);
    pairs.extend(items.iter().map(|it| {
        let (mesh, material) = (it.mesh.0, it.material.0);
        wide |= (mesh | material) >> 16;
        meshes = meshes.max(mesh + 1);
        (material << 16) | (mesh & 0xffff)
    }));
    ListKeys {
        narrow: wide == 0,
        meshes,
    }
}

/// The items' batch order: by material then mesh, the item index breaking ties.
#[cfg(test)]
fn batch_order(items: &[DrawItem]) -> Vec<u32> {
    let mut pairs = Vec::new();
    let keys = list_keys(items, &mut pairs);
    let mut order = Vec::new();
    order_into(items, &keys, &pairs, &mut Default::default(), &mut order);
    order
}

/// The keys a radix sort moves between, kept from frame to frame: a fresh list of a crowd's
/// size is mapped and its pages faulted in anew on Windows, which costs as much as the sort.
#[derive(Default)]
struct SortScratch {
    keys: Vec<u64>,
    spare: Vec<u64>,
}

/// The batch order (by material then mesh, the item index breaking ties) into `order`, from
/// the list's keys. While every handle is under 2^16 (as in the game) each item is one 64-bit
/// key, its index in the low word and its (material, mesh) packed into as few bits as the
/// list needs in the high, radix-sorted (ADR 0044); else 128-bit keys, compared. The order is
/// the same either way.
fn order_into(
    items: &[DrawItem],
    keys: &ListKeys,
    pairs: &[u32],
    sort: &mut SortScratch,
    order: &mut Vec<u32>,
) {
    order.clear();
    if keys.narrow {
        // material * meshes + mesh orders as (material, mesh) does, and is under 2^32.
        let meshes = keys.meshes;
        sort.keys.clear();
        sort.keys.extend(pairs.iter().enumerate().map(|(i, &p)| {
            let high = (p >> 16) * meshes + (p & 0xffff);
            (u64::from(high) << 32) | i as u64
        }));
        radix_sort_high(&mut sort.keys, &mut sort.spare);
        order.extend(sort.keys.iter().map(|k| *k as u32));
    } else {
        let mut keys: Vec<u128> = items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                (u128::from(it.material.0) << 64) | (u128::from(it.mesh.0) << 32) | i as u128
            })
            .collect();
        keys.sort_unstable();
        order.extend(keys.iter().map(|k| *k as u32));
    }
}

/// Bits a pass of [`radix_sort_high`] sorts on, at most: its counts (4,096 of them) stay in
/// the cache beside a crowd's 64,000 keys.
const RADIX_BITS: u32 = 12;

/// `keys` sorted, when their low words already rise along the list (an item's index): a
/// stable least-significant-digit radix sort on the high word, in as few passes of at most
/// [`RADIX_BITS`] as its highest key needs (two for a crowd's), a pass where every key has
/// the same digit skipped. Equal high words keep their order, so the low words break the ties
/// as a full comparison would: the result is `sort_unstable`'s.
fn radix_sort_high(keys: &mut Vec<u64>, spare: &mut Vec<u64>) {
    debug_assert!(keys.windows(2).all(|w| (w[0] as u32) < (w[1] as u32)));
    let n = keys.len();
    let highest = keys.iter().map(|k| k >> 32).max().unwrap_or(0);
    let bits = 64 - highest.leading_zeros();
    if bits == 0 {
        return;
    }
    let passes = bits.div_ceil(RADIX_BITS);
    let width = bits.div_ceil(passes);
    let buckets = 1usize << width;
    let mask = buckets as u64 - 1;
    let mut counts = vec![0u32; buckets * passes as usize];
    for &k in keys.iter() {
        let high = k >> 32;
        for (d, c) in counts.chunks_exact_mut(buckets).enumerate() {
            c[((high >> (width * d as u32)) & mask) as usize] += 1;
        }
    }
    spare.resize(n, 0);
    let mut at = vec![0u32; buckets];
    for (d, c) in counts.chunks_exact(buckets).enumerate() {
        if c.iter().any(|&m| m as usize == n) {
            continue;
        }
        let mut sum = 0;
        for (a, &m) in at.iter_mut().zip(c) {
            *a = sum;
            sum += m;
        }
        let shift = 32 + width * d as u32;
        for &k in keys.iter() {
            let b = ((k >> shift) & mask) as usize;
            spare[at[b] as usize] = k;
            at[b] += 1;
        }
        std::mem::swap(keys, spare);
    }
}

/// The places of see-through items (their bounding spheres in the world, by place `k` in the
/// batch order, and whether each lies over other water: froth, ADR 0055) as they are drawn:
/// what lies over other water after all the rest, and among each the one whose sphere's middle
/// lies furthest from `eye` first, a tie to the one first in the batch order, so the order is
/// the same on every run.
fn back_to_front(eye: Vec3, items: impl Iterator<Item = (Vec4, u32, bool)>) -> Vec<u32> {
    let mut far: Vec<(bool, f32, u32)> = items
        .map(|(sphere, k, over)| (over, sphere.truncate().distance_squared(eye), k))
        .collect();
    far.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    far.into_iter().map(|(_, _, k)| k).collect()
}

/// An item's normal matrix as its instance carries it: column 3 of an affine normal matrix is
/// (0, 0, 0, 1), free for its wetness's amount (x), its layers (y), its wetness's height (z)
/// and whether it is a wire (w: 1 for one, else 0). Its row 3 is never read (normals are
/// turned as directions): column 0's w carries whether it is wet against the sea (`Wet::sea`).
fn instance_normal(transform: &Mat4, layers: u32, wet: Wet, wire: bool) -> [[f32; 4]; 4] {
    let mut normal = transform.inverse().transpose().to_cols_array_2d();
    normal[0][3] = if wet.sea { 1.0 } else { 0.0 };
    normal[3][0] = wet.amount.clamp(0.0, 1.0);
    normal[3][1] = layers as f32;
    normal[3][2] = wet.below.min(1e30);
    normal[3][3] = if wire { 1.0 } else { 0.0 };
    normal
}

/// The forward PBR shader with its local-light functions, the people's material models (ADR
/// 0039), its plating and livery (ADR 0038), its windows, the screen-space indirect light it reads (ADR 0036), its
/// motion for TAA, its soft sun shadows (ADR 0037) and her rooms lit through their openings
/// (ADR 0045).
pub(crate) fn pbr_source() -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        include_str!("shaders/pbr.wgsl"),
        include_str!("shaders/lights.wgsl"),
        include_str!("shaders/shading_models.wgsl"),
        include_str!("shaders/plating.wgsl"),
        include_str!("shaders/livery.wgsl"),
        include_str!("shaders/ice.wgsl"),
        include_str!("shaders/window.wgsl"),
        include_str!("shaders/screen.wgsl"),
        include_str!("shaders/indirect.wgsl"),
        include_str!("shaders/motion.wgsl"),
        include_str!("shaders/shadows.wgsl"),
        include_str!("shaders/rooms.wgsl"),
        include_str!("shaders/sea_contact.wgsl")
    )
}

/// The transparent pass's shader: the PBR one with its see-through fragment stage after it.
pub(crate) fn clear_source() -> String {
    format!("{}\n{}", pbr_source(), include_str!("shaders/clear.wgsl"))
}

pub(crate) fn shader(device: &wgpu::Device, label: &str, body: &str) -> wgpu::ShaderModule {
    let src = format!("{}\n{}", include_str!("shaders/common.wgsl"), body);
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(src.into()),
    })
}

pub(crate) fn uniform_entry(binding: u32, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) fn storage_entry(binding: u32, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) fn texture_entry(
    binding: u32,
    dim: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn sampler_entry(
    binding: u32,
    ty: wgpu::SamplerBindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(ty),
        count: None,
    }
}

pub(crate) fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    fs: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Renderer {
    /// A renderer drawing to the context's surface, or offscreen (for captures) when it has none.
    pub fn new(ctx: GpuContext, width: u32, height: u32) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let device = &ctx.device;
        let (surface_config, output_format) = match &ctx.surface {
            Some(surface) => {
                let format = ctx.surface_format().expect("surface format");
                let mut config = surface
                    .get_default_config(&ctx.adapter, width, height)
                    .expect("surface config");
                config.format = format;
                config.present_mode = present_mode(true);
                config.desired_maximum_frame_latency = 2;
                surface.configure(device, &config);
                (Some(config), format)
            }
            None => (None, wgpu::TextureFormat::Rgba8UnormSrgb),
        };

        let vs_fs = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let air_entries = atmosphere::AirGpu::layout_entries();
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                uniform_entry(0, vs_fs),
                storage_entry(1, wgpu::ShaderStages::VERTEX),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                sampler_entry(3, wgpu::SamplerBindingType::Comparison),
                texture_entry(4, wgpu::TextureViewDimension::D2),
                sampler_entry(5, wgpu::SamplerBindingType::Filtering),
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage_entry(7, wgpu::ShaderStages::FRAGMENT),
                storage_entry(8, wgpu::ShaderStages::FRAGMENT),
                storage_entry(9, wgpu::ShaderStages::FRAGMENT),
                uniform_entry(10, wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                texture_entry(12, wgpu::TextureViewDimension::Cube),
                uniform_entry(13, wgpu::ShaderStages::FRAGMENT),
                sampler_entry(14, wgpu::SamplerBindingType::Filtering),
                // The screen-space indirect light (ADR 0036): its uniform, the reflections, the
                // bounce, the contact shadows, the nearest-depth pyramid and the room probe's
                // irradiance. GTAO's result is binding 4.
                uniform_entry(15, wgpu::ShaderStages::FRAGMENT),
                texture_entry(17, wgpu::TextureViewDimension::D2),
                texture_entry(18, wgpu::TextureViewDimension::D2),
                texture_entry(19, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 20,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                uniform_entry(21, wgpu::ShaderStages::FRAGMENT),
                // The air (ADR 0035): bindings 22 to 28.
                air_entries[0],
                air_entries[1],
                air_entries[2],
                air_entries[3],
                air_entries[4],
                air_entries[5],
                air_entries[6],
                // Motion (motion.wgsl) and the shadows' blue noise (ADR 0037): bindings 30 to 32.
                uniform_entry(30, wgpu::ShaderStages::VERTEX),
                storage_entry(31, wgpu::ShaderStages::VERTEX),
                texture_entry(32, wgpu::TextureViewDimension::D2),
                // Her rooms lit through their openings (ADR 0045): binding 33.
                uniform_entry(33, wgpu::ShaderStages::FRAGMENT),
                // Where the sea meets her (ADR 0048): bindings 34 to 36.
                uniform_entry(34, wgpu::ShaderStages::FRAGMENT),
                texture_entry(35, wgpu::TextureViewDimension::D2Array),
                sampler_entry(36, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                uniform_entry(0, vs_fs),
                texture_entry(1, wgpu::TextureViewDimension::D2),
                texture_entry(2, wgpu::TextureViewDimension::D2),
                texture_entry(3, wgpu::TextureViewDimension::D2),
                sampler_entry(4, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX),
                storage_entry(1, wgpu::ShaderStages::VERTEX),
            ],
        });
        let sky_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[uniform_entry(0, vs_fs)],
        });
        let _ = sky_layout;
        let tonemap_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tonemap"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                texture_entry(1, wgpu::TextureViewDimension::D2),
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
                uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
                texture_entry(4, wgpu::TextureViewDimension::D3),
                storage_entry(5, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                sampler_entry(1, wgpu::SamplerBindingType::Filtering),
                uniform_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });

        // Pipelines.
        let pbr_module = shader(device, "pbr", &pbr_source());
        let pbr_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout)],
            immediate_size: 0,
        });
        let pbr_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pbr"),
            layout: Some(&pbr_layout),
            vertex: wgpu::VertexState {
                module: &pbr_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(Vertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &pbr_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(HDR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pbr_depth_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pbr depth"),
            layout: Some(&pbr_layout),
            vertex: wgpu::VertexState {
                module: &pbr_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(Vertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &pbr_module,
                entry_point: Some("fs_depth"),
                compilation_options: Default::default(),
                targets: &[
                    Some(SEA_MASK_FORMAT.into()),
                    Some(screen::NORMAL_FORMAT.into()),
                    Some(taa::VELOCITY_FORMAT.into()),
                ],
            }),
            multiview_mask: None,
            cache: None,
        });

        // The transparent pass (ADR 0028): the PBR vertex stage, the see-through fragment stage,
        // premultiplied alpha over the HDR target, depth tested and never written, both faces
        // (water leaves out its back faces itself).
        let clear_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("clear"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let clear_module = shader(device, "clear", &clear_source());
        let clear_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("clear"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&material_layout),
                Some(&clear_layout),
            ],
            immediate_size: 0,
        });
        let premultiplied = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let clear_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("clear"),
            layout: Some(&clear_pl),
            vertex: wgpu::VertexState {
                module: &clear_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(Vertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &clear_module,
                entry_point: Some("fs_clear"),
                compilation_options: Default::default(),
                // The colour, and the cover into TAA's reactive mask.
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: premultiplied,
                            alpha: premultiplied,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: taa::REACTIVE_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: premultiplied,
                            alpha: premultiplied,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ],
            }),
            multiview_mask: None,
            cache: None,
        });

        let sky_module = shader(device, "sky", include_str!("shaders/sky.wgsl"));
        let sky_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&sky_pl),
            vertex: wgpu::VertexState {
                module: &sky_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sky_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(HDR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });

        let shadow_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/shadow.wgsl").into()),
        });
        let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow"),
            bind_group_layouts: &[Some(&shadow_layout)],
            immediate_size: 0,
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&shadow_pl),
            vertex: wgpu::VertexState {
                module: &shadow_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(Vertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                // Thin geometry (decks, plates) must shadow from both sides.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });

        // Cube faces of local lights, drawn into tiles of the atlas.
        let face_layout_tmp = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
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
                storage_entry(1, wgpu::ShaderStages::VERTEX),
            ],
        });
        let point_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("point shadow"),
            bind_group_layouts: &[Some(&face_layout_tmp)],
            immediate_size: 0,
        });
        let point_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("point shadow"),
                layout: Some(&point_pl),
                vertex: wgpu::VertexState {
                    module: &shadow_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(Vertex::LAYOUT)],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 4,
                        slope_scale: 2.5,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            });
        let clear_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tile clear"),
            source: wgpu::ShaderSource::Wgsl(
                "@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
                    return vec4<f32>(uv * 2.0 - 1.0, 1.0, 1.0);
                }"
                .into(),
            ),
        });
        let clear_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tile clear"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let tile_clear_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tile clear"),
            layout: Some(&clear_pl),
            vertex: wgpu::VertexState {
                module: &clear_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });

        let tonemap_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tonemap"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/tonemap.wgsl").into()),
        });
        let tonemap_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tonemap"),
            bind_group_layouts: &[Some(&tonemap_layout)],
            immediate_size: 0,
        });
        let tonemap_pipeline = fullscreen_pipeline(
            device,
            "tonemap",
            &tonemap_module,
            &tonemap_pl,
            "fs",
            output_format,
            None,
        );

        let bloom_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bloom.wgsl").into()),
        });
        let bloom_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bloom"),
            bind_group_layouts: &[Some(&bloom_layout)],
            immediate_size: 0,
        });
        let bloom_down_first = fullscreen_pipeline(
            device,
            "bloom-down-first",
            &bloom_module,
            &bloom_pl,
            "down",
            HDR_FORMAT,
            None,
        );
        let bloom_down = bloom_down_first.clone();
        // Each level mixed with the wider one below it by the blend constant (`BLOOM_SCATTER`).
        let scatter = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::OneMinusConstant,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let bloom_up = fullscreen_pipeline(
            device,
            "bloom-up",
            &bloom_module,
            &bloom_pl,
            "up",
            HDR_FORMAT,
            Some(scatter),
        );

        // Buffers, samplers and the shadow map.
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<GlobalsU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let post = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("post"),
            size: std::mem::size_of::<PostU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_capacity = 1024u64;
        let instances = Self::make_instance_buffer(device, instance_capacity);

        let shadow_map = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow map"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: CASCADES as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let shadow_array_view = shadow_map.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let shadow_layer_views = (0..CASCADES as u32)
            .map(|i| {
                shadow_map.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let shadow_uniforms: Vec<wgpu::Buffer> = (0..CASCADES)
            .map(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("cascade"),
                    size: 64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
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
        let linear_clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let targets = Targets::new(device, width, height);
        let bloom = BloomChain::new(
            device,
            &bloom_layout,
            &linear_clamp,
            &targets,
            width,
            height,
        );

        let fxaa = antialias::Fxaa::new(device, output_format, width, height);
        let exposure_gpu = exposure::ExposureGpu::new(device, &targets.hdr_view, width, height);
        let lights_gpu = lights::LightsGpu::new(device, &instances);
        let probe_gpu = probe::ProbeGpu::new(device);
        probe_gpu.write(&ctx.queue, false);
        let rooms_gpu = rooms::RoomsGpu::new(device);
        let motion = motion::MotionGpu::new(device, &ctx.queue, instance_capacity);
        let taa = taa::Taa::new(
            device,
            &Self::taa_inputs(&targets, &linear_clamp, &exposure_gpu),
            width,
            height,
        );
        let grade_lut = post::GradeLut::new(device);
        let air = atmosphere::AirGpu::new(
            device,
            &ctx.queue,
            &globals,
            &shadow_array_view,
            &shadow_sampler,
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
            (width, height),
        );
        // The sea before the frame's group: its cascades are bound there too (ADR 0048).
        let ocean_gpu = ocean::OceanGpu::new(
            device,
            &frame_layout,
            &targets.sea_mask_view,
            &targets.scene_depth_view,
        );
        let sea_contact_gpu = sea_contact::SeaContactGpu::new(device);
        let frame_bind_group = Self::make_frame_bind_group(
            device,
            &frame_layout,
            &globals,
            &instances,
            &shadow_array_view,
            &shadow_sampler,
            &linear_clamp,
            &exposure_gpu.state,
            &lights_gpu,
            &probe_gpu,
            (&screen_gpu, &probe_sh),
            &air,
            (&motion, &rooms_gpu),
            (&sea_contact_gpu, &ocean_gpu),
        );
        let shadow_bind_groups =
            Self::make_shadow_bind_groups(device, &shadow_layout, &shadow_uniforms, &instances);
        let tonemap_bind_group = Self::make_tonemap_bind_group(
            device,
            &tonemap_layout,
            &targets,
            &bloom,
            &linear_clamp,
            &post,
            &grade_lut,
            &exposure_gpu.state,
        );

        let clear_group = Self::make_clear_group(device, &clear_layout, &targets, &linear_clamp);
        let sprites_gpu = sprites::SpritesGpu::new(device, &frame_layout);
        let skin = skinned::SkinGpu::new(device, &frame_layout, &material_layout, &shadow_layout);
        let draw_args = Self::make_draw_args_buffer(device, 1024);
        let multi_draw_supported = multi_draw_supported(&ctx);
        let profile = timing::Profile::from_env();
        let timer = timing::GpuTimer::new(&ctx.device, &ctx.queue, profile.gpu);
        let mut r = Self {
            ctx,
            encoded_in: std::time::Duration::ZERO,
            prepared_in: std::time::Duration::ZERO,
            staged_in: std::time::Duration::ZERO,
            submitted_in: std::time::Duration::ZERO,
            acquired_in: std::time::Duration::ZERO,
            queued_in: std::time::Duration::ZERO,
            presented_in: std::time::Duration::ZERO,
            prepare_marks: Vec::new(),
            record_jobs: record_jobs_from_env(),
            surface_config,
            output_format,
            profile,
            timer,
            width,
            height,
            frame: 0,
            targets,
            bloom,
            globals,
            post,
            instances,
            instance_capacity,
            draw_args,
            draw_args_capacity: 1024,
            multi_draw: multi_draw_supported && !env_off("SHOAL_MULTI_DRAW"),
            multi_draw_supported,
            mesh_pool: pool::MeshPool::default(),
            pool_meshes: !env_off("SHOAL_MESH_POOL"),
            recorded_draws: 0,
            order_cache: (0, Vec::new()),
            scratch: Scratch::default(),
            frame_layout,
            frame_bind_group,
            material_layout,
            shadow_layout,
            shadow_bind_groups,
            shadow_uniforms,
            _shadow_map: shadow_map,
            shadow_layer_views,
            shadow_array_view,
            shadow_sampler,
            material_sampler,
            linear_clamp,
            pbr_pipeline,
            sky_pipeline,
            pbr_depth_pipeline,
            clear_pipeline,
            clear_layout,
            clear_group,
            eye: Vec3::ZERO,
            screen_gpu,
            indirect: IndirectSettings::default(),
            probe_sh,
            exposure: Exposure::default(),
            antialias: Antialias::default(),
            fxaa,
            taa,
            last_antialias: Antialias::default(),
            still: None,
            reset: true,
            motion,
            post_fx: PostFx::default(),
            grade: Grade::NEUTRAL,
            grade_lut,
            exposure_gpu,
            lights_gpu,
            probe_gpu,
            rooms_gpu,
            point_shadow_pipeline,
            tile_clear_pipeline,
            last_frame: None,
            bench_target: None,
            shadow_pipeline,
            tonemap_pipeline,
            tonemap_layout,
            tonemap_bind_group,
            bloom_down_first,
            bloom_down,
            bloom_up,
            bloom_layout,
            meshes: slots::Slots::default(),
            lod: LodSettings::from_env(),
            lod_levels: !env_off("SHOAL_LOD"),
            lod_reorder: std::env::var_os("SHOAL_LOD_REORDER").is_some_and(|v| v == "1"),
            lod_eye: (Vec3::ZERO, 1.0),
            jobs: std::sync::Arc::new(shoal_jobs::JobPool::new(
                std::thread::available_parallelism().map_or(4, |n| n.get()),
            )),
            sun_casts: true,
            cascade_mats: [Mat4::IDENTITY; CASCADES],
            view_proj: Mat4::IDENTITY,
            materials: slots::Slots::default(),
            textures: slots::Slots::default(),
            default_white: TextureHandle(0),
            default_normal: TextureHandle(0),
            air,
            ocean_gpu,
            sea_contact_gpu,
            hull_afloat: None,
            sprites_gpu,
            foam_patches: Vec::new(),
            dry_holds: Vec::new(),
            skin,
            ocean: None,
            time: 0.0,
            clock: 0.0,
        };
        r.default_white = r.add_texture_rgba8(1, 1, &[255, 255, 255, 255], false);
        r.default_normal = r.add_texture_rgba8(1, 1, &[128, 128, 255, 255], false);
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
    /// by one. What is drawn is the same either way. `SHOAL_MULTI_DRAW=0` starts it off.
    pub fn set_multi_draw(&mut self, on: bool) {
        self.multi_draw = on && self.multi_draw_supported;
    }

    /// Whether the device can draw the batches as multi-draws.
    pub fn multi_draw_supported(&self) -> bool {
        self.multi_draw_supported
    }

    /// Times the GPU's passes with timestamp queries (ADR 0050), when the device was given
    /// `TIMESTAMP_QUERY` ([`timing_features`]; `GpuContext::new` asks for it under
    /// `SHOAL_PROFILE=gpu`, which also turns this on), or stops. Every 60 frames read, the
    /// averages are printed to stderr. Returns whether the GPU is timed now.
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

    /// The GPU's times as last printed (`SHOAL_PROFILE=gpu`): `None` until 60 frames were read.
    pub fn gpu_summary(&self) -> Option<GpuSummary> {
        self.timer.summary()
    }

    fn make_draw_args_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("draw arguments"),
            size: capacity * DRAW_ARGS_SIZE,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn make_instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: capacity * std::mem::size_of::<InstanceU>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn make_frame_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        globals: &wgpu::Buffer,
        instances: &wgpu::Buffer,
        shadow_view: &wgpu::TextureView,
        shadow_sampler: &wgpu::Sampler,
        linear_sampler: &wgpu::Sampler,
        exposure_state: &wgpu::Buffer,
        lights: &lights::LightsGpu,
        probe: &probe::ProbeGpu,
        (screen, probe_sh): (&screen::ScreenGpu, &probe_sh::ProbeSh),
        air: &atmosphere::AirGpu,
        (motion, rooms): (&motion::MotionGpu, &rooms::RoomsGpu),
        (contact, ocean): (&sea_contact::SeaContactGpu, &ocean::OceanGpu),
    ) -> wgpu::BindGroup {
        let view = |binding, v| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(v),
        };
        let [a0, a1, a2, a3, a4, a5, a6] = air.group_entries();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: instances.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(shadow_sampler),
                },
                view(4, screen.gtao_view()),
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(linear_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: exposure_state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: lights.lights_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: lights.clusters_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: lights.slots_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: lights.grid_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&lights.atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: wgpu::BindingResource::TextureView(&probe.cube_view),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: probe.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::Sampler(&probe.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 15,
                    resource: screen.uniform.as_entire_binding(),
                },
                view(17, screen.ssr_view()),
                view(18, screen.ssgi_view()),
                view(19, screen.contact_view()),
                view(20, screen.hiz_view()),
                wgpu::BindGroupEntry {
                    binding: 21,
                    resource: probe_sh.buffer.as_entire_binding(),
                },
                // The air (ADR 0035): bindings 22 to 28.
                a0,
                a1,
                a2,
                a3,
                a4,
                a5,
                a6,
                // Motion and the shadows' blue noise (ADR 0037): bindings 30 to 32.
                wgpu::BindGroupEntry {
                    binding: 30,
                    resource: motion.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 31,
                    resource: motion.prev_models.as_entire_binding(),
                },
                view(32, &motion.noise_view),
                // Her rooms (ADR 0045).
                wgpu::BindGroupEntry {
                    binding: 33,
                    resource: rooms.buffer.as_entire_binding(),
                },
                // Where the sea meets her (ADR 0048).
                wgpu::BindGroupEntry {
                    binding: 34,
                    resource: contact.uniform.as_entire_binding(),
                },
                view(35, ocean.disp_view()),
                wgpu::BindGroupEntry {
                    binding: 36,
                    resource: wgpu::BindingResource::Sampler(ocean.sampler()),
                },
            ],
        })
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

    /// The frame's bind group made again over its buffers as they are now.
    fn remake_frame_bind_group(&mut self) {
        self.frame_bind_group = Self::make_frame_bind_group(
            &self.ctx.device,
            &self.frame_layout,
            &self.globals,
            &self.instances,
            &self.shadow_array_view,
            &self.shadow_sampler,
            &self.linear_clamp,
            &self.exposure_gpu.state,
            &self.lights_gpu,
            &self.probe_gpu,
            (&self.screen_gpu, &self.probe_sh),
            &self.air,
            (&self.motion, &self.rooms_gpu),
            (&self.sea_contact_gpu, &self.ocean_gpu),
        );
    }

    /// Start TAA's history, each pixel's motion and the screen's reflection and bounce history
    /// (ADR 0036) afresh on the next frame: a cut, a jump of the eye, a new scene. Nothing else
    /// changes.
    pub fn reset_history(&mut self) {
        self.reset = true;
    }

    fn make_shadow_bind_groups(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniforms: &[wgpu::Buffer],
        instances: &wgpu::Buffer,
    ) -> Vec<wgpu::BindGroup> {
        uniforms
            .iter()
            .map(|u| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("shadow"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: u.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: instances.as_entire_binding(),
                        },
                    ],
                })
            })
            .collect()
    }

    /// What the transparent pass reads: the copies of the scene's colour and depth.
    fn make_clear_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        targets: &Targets,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clear"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&targets.scene_color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&targets.scene_depth_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn make_tonemap_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        targets: &Targets,
        bloom: &BloomChain,
        sampler: &wgpu::Sampler,
        post: &wgpu::Buffer,
        grade: &post::GradeLut,
        exposure: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tonemap"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&targets.hdr_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&bloom.mip_views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: post.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&grade.view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: exposure.as_entire_binding(),
                },
            ],
        })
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

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        let device = &self.ctx.device;
        if let (Some(surface), Some(config)) = (&self.ctx.surface, &mut self.surface_config) {
            config.width = width;
            config.height = height;
            surface.configure(device, config);
        }
        self.targets = Targets::new(device, width, height);
        self.ocean_gpu.set_targets(
            device,
            &self.targets.sea_mask_view,
            &self.targets.scene_depth_view,
        );
        self.clear_group = Self::make_clear_group(
            device,
            &self.clear_layout,
            &self.targets,
            &self.linear_clamp,
        );
        self.bloom = BloomChain::new(
            device,
            &self.bloom_layout,
            &self.linear_clamp,
            &self.targets,
            width,
            height,
        );
        self.tonemap_bind_group = Self::make_tonemap_bind_group(
            device,
            &self.tonemap_layout,
            &self.targets,
            &self.bloom,
            &self.linear_clamp,
            &self.post,
            &self.grade_lut,
            &self.exposure_gpu.state,
        );
        self.fxaa.resize(device, width, height);
        self.exposure_gpu
            .resize(device, &self.targets.hdr_view, width, height);
        self.taa.resize(
            device,
            &Self::taa_inputs(&self.targets, &self.linear_clamp, &self.exposure_gpu),
            width,
            height,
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
            (width, height),
        );
        self.remake_frame_bind_group();
    }

    pub fn add_mesh(&mut self, mesh: &MeshData) -> MeshHandle {
        self.add_mesh_slices(&mesh.vertices, &mesh.indices)
    }

    /// Upload an RGBA8 image with a full mip chain made on the CPU (gamma-correct when `srgb`).
    pub fn add_texture_rgba8(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
        srgb: bool,
    ) -> TextureHandle {
        assert_eq!(rgba.len(), (width * height * 4) as usize);
        let mips = mip_chain(width, height, rgba, srgb);
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let device = &self.ctx.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("material texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mips.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        for (level, (w, h, data)) in mips.iter().enumerate() {
            self.ctx.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(*h),
                },
                wgpu::Extent3d {
                    width: *w,
                    height: *h,
                    depth_or_array_layers: 1,
                },
            );
        }
        let view = texture.create_view(&Default::default());
        TextureHandle(self.textures.insert(GpuTexture { view }))
    }

    pub fn add_material(&mut self, m: &MaterialDesc) -> MaterialHandle {
        let u = MaterialU::of(m);
        let device = &self.ctx.device;
        let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("material"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let tex = |h: Option<TextureHandle>, d: TextureHandle| {
            &self
                .textures
                .get(h.unwrap_or(d).0)
                .expect("a material's texture removed")
                .view
        };
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(tex(
                        m.base_color_tex,
                        self.default_white,
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(tex(
                        m.normal_tex,
                        self.default_normal,
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(tex(
                        m.orm_tex,
                        self.default_white,
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.material_sampler),
                },
            ],
        });
        MaterialHandle(self.materials.insert(GpuMaterial {
            bind_group,
            uniform: buf,
            casts_shadow: m.casts_shadow,
            desc: m.clone(),
        }))
    }

    /// A mesh's bounding sphere in its own space: centre (xyz) and radius (w).
    /// Panics for a mesh removed.
    pub fn mesh_sphere(&self, mesh: MeshHandle) -> Vec4 {
        self.mesh_slot(mesh).bounds
    }

    /// A mesh's levels of detail (ADR 0051), LOD0 first, of the camera's chain or (`depth`) the
    /// depth-only passes': each one's triangles, the corners they use, and how far it strays
    /// from LOD0 (metres, in the mesh's own space). Panics for a mesh removed.
    pub fn mesh_levels(&self, mesh: MeshHandle, depth: bool) -> Vec<(u32, u32, f32)> {
        let slot = self.mesh_slot(mesh);
        let chain = if depth { &slot.depth } else { &slot.chain };
        chain.levels[..chain.count as usize]
            .iter()
            .map(|l| (l.index_count / 3, l.vertices, l.error))
            .collect()
    }

    /// What a material was made from, its textures included: a game makes a copy with a
    /// change (a figure's clothes in a seat's colour) by adding the changed description.
    pub fn material_desc(&self, material: MaterialHandle) -> &MaterialDesc {
        &self.material_gpu(material).desc
    }

    /// A material's values made again from a description: its colours, factors, plating, ice,
    /// livery and surface, written into its uniform for the frames after (a livery's lit ports
    /// as the night comes on). Its textures and whether it casts a shadow stay as it was made.
    /// Panics for a material removed.
    pub fn update_material(&mut self, material: MaterialHandle, m: &MaterialDesc) {
        let u = MaterialU::of(m);
        let gpu = self
            .materials
            .get_mut(material.0)
            .expect("update_material: a material removed");
        self.ctx
            .queue
            .write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&u));
        gpu.desc = MaterialDesc {
            base_color_tex: gpu.desc.base_color_tex,
            normal_tex: gpu.desc.normal_tex,
            orm_tex: gpu.desc.orm_tex,
            casts_shadow: gpu.desc.casts_shadow,
            ..m.clone()
        };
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

    /// Foam lying on the sea (at most MAX_FOAM_PATCHES, the first), kept until replaced.
    pub fn set_foam_patches(&mut self, patches: &[FoamPatch]) {
        self.foam_patches.clear();
        self.foam_patches
            .extend_from_slice(&patches[..patches.len().min(MAX_FOAM_PATCHES)]);
    }

    /// The boxes of her hull the sea is held off in (at most MAX_DRY_HOLDS, the first), kept
    /// until replaced: [`DryHold`].
    pub fn set_dry_holds(&mut self, holds: &[DryHold]) {
        self.dry_holds.clear();
        self.dry_holds
            .extend_from_slice(&holds[..holds.len().min(MAX_DRY_HOLDS)]);
    }

    /// The hull afloat in the sea, kept until replaced (ADR 0048): the sea foams round her, more
    /// as she moves through it, and her plating wet against the sea (`Wet::sea`) dries where
    /// the sea has left her. None: no foam of hers, and her plating wet against the sea as it
    /// stands only.
    pub fn set_hull_afloat(&mut self, hull: Option<HullAfloat>) {
        self.hull_afloat = hull;
    }

    /// Her rooms lit through their openings (ADR 0045), at most MAX_ROOMS and MAX_APERTURES
    /// (the first): what a face inside her (`LAYER_INSIDE`) in a room's box takes in place of
    /// the sky's dimmed irradiance. Kept until replaced; none lights nothing.
    pub fn set_rooms(&mut self, rooms: &[RoomLight], apertures: &[Aperture]) {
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

    /// Run culling and batching on `pool` (by default the renderer owns one sized to the
    /// machine), so a game can share one pool between its systems.
    pub fn set_job_pool(&mut self, pool: std::sync::Arc<shoal_jobs::JobPool>) {
        self.jobs = pool;
    }

    /// The pool the renderer culls, batches and records on: idle between frames, so a game
    /// may make its frame's items on it too (ADR 0044).
    pub fn job_pool(&self) -> &std::sync::Arc<shoal_jobs::JobPool> {
        &self.jobs
    }

    /// Sort the items into batches and fill the instance buffer; with `motion` (a frame's, not
    /// a probe face's), last frame's models beside the instances the depth prepass draws.
    fn prepare_instances(
        &mut self,
        items: &[DrawItem],
        faces: &[lights::FaceJob],
        stats: &mut FrameStats,
        motion: bool,
    ) -> Prepared {
        let clock = std::time::Instant::now();
        let mut marks: Vec<(&str, f64)> = Vec::new();
        let mut mark = |name: &'static str| marks.push((name, clock.elapsed().as_secs_f64() * 1e3));
        let cam_f = cull::Frustum::new(&self.view_proj, true);
        let cascade_f: Vec<cull::Frustum> = if self.sun_casts {
            self.cascade_mats
                .iter()
                .map(|m| cull::Frustum::new(m, false))
                .collect()
        } else {
            Vec::new()
        };
        // A removed mesh or material is drawn nowhere (and panics in a debug build: ADR 0016);
        // a mesh with nothing in it is drawn nowhere either.
        debug_assert!(
            items
                .iter()
                .all(|it| self.meshes.live(it.mesh.0) && self.materials.live(it.material.0)),
            "a draw item of a removed mesh or material"
        );
        // Each material's (casts a shadow, is seen through, is water).
        let looks: Vec<Option<(bool, bool, bool)>> = self
            .materials
            .each()
            .map(|m| {
                m.map(|m| {
                    let s = m.desc.surface;
                    (
                        m.casts_shadow && !s.see_through(),
                        s.see_through(),
                        matches!(s, Surface::Water(_)),
                    )
                })
            })
            .collect();
        // Each material's whether it lies over other water (froth, ADR 0055): drawn after it.
        let overs: Vec<bool> = self
            .materials
            .each()
            .map(|m| {
                m.is_some_and(|m| {
                    matches!(
                        m.desc.surface,
                        Surface::Water(Water {
                            flow: Flow::Froth { .. },
                            ..
                        })
                    )
                })
            })
            .collect();
        let bounds: Vec<Option<Vec4>> = self
            .meshes
            .each()
            .map(|m| m.filter(|m| m.gpu.index_count > 0).map(|m| m.bounds))
            .collect();
        // Each mesh's page of the pool (ADR 0047), past them all when it has buffers of its own:
        // a depth-only pass's batches are sorted by it first, so a page's draws follow one
        // another and are one multi-draw.
        let pages: Vec<u32> = self
            .meshes
            .each()
            .map(|m| m.and_then(|m| m.pooled).map_or(u32::MAX, |(_, page)| page))
            .collect();
        // Each mesh's index count, first index and base vertex, for its draws' arguments, and
        // where its levels' are in `levels` (ADR 0051: the camera's chain, then the depth
        // chain; u32::MAX for a mesh whose every level is its LOD0).
        let mut levels: Vec<[[u32; 2]; 2 * lod::MAX_LEVELS]> = Vec::new();
        let ranges: Vec<[u32; 4]> = if self.multi_draw {
            self.meshes
                .each()
                .map(|m| {
                    m.map_or([0; 4], |m| {
                        let at = if m.chain.count > 1 || m.depth != m.chain {
                            let mut r = [[0; 2]; 2 * lod::MAX_LEVELS];
                            let both = m.chain.levels.iter().chain(&m.depth.levels);
                            for (r, l) in r.iter_mut().zip(both) {
                                *r = [l.index_count, l.first_index];
                            }
                            levels.push(r);
                            levels.len() as u32 - 1
                        } else {
                            u32::MAX
                        };
                        [
                            m.gpu.index_count,
                            m.gpu.first_index,
                            m.gpu.base_vertex as u32,
                            at,
                        ]
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        // How levels are chosen this frame (ADR 0051): the eye, and each cascade's texel.
        let choosing = lod::Choosing {
            settings: self.lod,
            eye: self.lod_eye.0,
            pixels_per_metre: self.lod_eye.1,
            texels: self
                .cascade_mats
                .map(|m| lod::cascade_texel(&m, SHADOW_SIZE)),
        };
        // Sorts a depth-only pass's batches by page, then mesh, then level: each batch's page
        // is looked up once and kept in its `draw` (numbered only once the lists are laid).
        let by_buffers = |batches: &mut Vec<Batch>| {
            for b in batches.iter_mut() {
                b.draw = pages.get(b.mesh.0 as usize).copied().unwrap_or(u32::MAX);
            }
            batches.sort_unstable_by_key(|b| (b.draw, b.mesh.0, b.lod));
        };
        // Batch order: by material then mesh, the item index breaking ties. The same items as
        // last frame (her body and fittings, drawn every frame) keep last frame's order.
        let hash = list_hash(items);
        if self.order_cache.0 != hash || self.order_cache.1.len() != items.len() {
            // A new list: its keys read and radix-sorted (ADR 0044).
            let s = &mut self.scratch;
            let keys = list_keys(items, &mut s.pairs);
            order_into(items, &keys, &s.pairs, &mut s.sort, &mut self.order_cache.1);
            self.order_cache.0 = hash;
        }
        let order = std::mem::take(&mut self.order_cache.1);
        mark("sorted");
        // The lists below are kept from frame to frame: a frame like the last allocates none
        // of them again (ADR 0040).
        let mut scratch = std::mem::take(&mut self.scratch);
        let n = order.len();
        scratch.seen.resize(n, Seen::NONE);
        scratch.models.resize(n, [[0.0; 4]; 4]);
        // One parallel pass over the items in batch order: each one's model, bounding sphere
        // and which passes see it. What follows reads them by place in the order, front to back.
        {
            let (order, bounds, looks) = (&order, &bounds, &looks);
            let (cam_f, cascade_f) = (&cam_f, &cascade_f);
            let seen = scratch.seen.chunks_mut(SEEN_PER_JOB);
            let models = scratch.models.chunks_mut(SEEN_PER_JOB);
            self.jobs.scope(|s| {
                for (c, (seen, models)) in seen.zip(models).enumerate() {
                    s.spawn(move |_| {
                        let from = c * SEEN_PER_JOB;
                        let places = seen.iter_mut().zip(models.iter_mut());
                        for ((out, model), &i) in places.zip(&order[from..]) {
                            let it = &items[i as usize];
                            *model = it.transform.to_cols_array_2d();
                            *out = Seen::of(it, bounds, looks, cam_f, cascade_f);
                        }
                    });
                }
            });
        }
        mark("seen");
        let seen = &scratch.seen;
        stats.culled = seen
            .iter()
            .filter(|v| v.mask & (1 | SEEN_CLEAR) == 0)
            .count() as u32;
        // The see-through items the eye sees, back to front (ADR 0028).
        let far_first = back_to_front(
            self.eye,
            seen.iter()
                .enumerate()
                .filter(|(_, v)| v.mask & SEEN_CLEAR != 0)
                .map(|(k, v)| {
                    let over = overs.get(v.material.0 as usize).copied().unwrap_or(false);
                    (v.sphere, k as u32, over)
                }),
        );
        let refracts = far_first
            .iter()
            .any(|&k| seen[k as usize].mask & WATER != 0);
        let mut clear_pass: (Vec<u32>, Vec<Batch>) = (Vec::new(), Vec::new());
        for &k in &far_first {
            let s = &seen[k as usize];
            add_to_batches(
                &mut clear_pass.0,
                &mut clear_pass.1,
                s.mesh,
                s.material,
                0,
                k,
            );
        }
        // Each pass's batches in a scan of its own, the passes side by side: the camera's
        // (bit 0 of an item's mask), then each shadow cascade's (bit 1 + c). A pass keeps the
        // place behind each of its instances; the instances themselves are written once,
        // straight into the upload, at the end. Each item is drawn at the level the pass
        // chooses for it, or left out (ADR 0051): what each pass left out is counted.
        scratch.masks.clear();
        scratch.masks.extend(seen.iter().map(|v| v.mask));
        scratch.passes.resize_with(1 + CASCADES, Default::default);
        let mut left_out = [0u32; 1 + CASCADES];
        {
            let (masks, seen, by_buffers) = (&scratch.masks, &scratch.seen, &by_buffers);
            let (meshes, choosing) = (&self.meshes, &choosing);
            let passes = scratch.passes.iter_mut().zip(left_out.iter_mut());
            let mut passes: Vec<_> = passes.collect();
            self.jobs.par_chunks_mut(&mut passes, 1, |p, pass| {
                let ((slots, batches), out) = &mut pass[0];
                slots.clear();
                batches.clear();
                let bit = 1u8 << p;
                // The camera's chain, or the depth-only passes' (ADR 0051).
                let mut gather = Gather::new(if p == 0 { 0 } else { lod::DEPTH });
                for (k, &mask) in masks.iter().enumerate() {
                    if mask & bit == 0 {
                        continue;
                    }
                    let s = &seen[k];
                    let lod = match meshes.get(s.mesh.0) {
                        Some(m) => {
                            let chain = if p == 0 { &m.chain } else { &m.depth };
                            choosing.choose(p, s.sphere, m.bounds.w, chain, s.fixed)
                        }
                        None => lod::Choice::Level(0),
                    };
                    match lod {
                        lod::Choice::Level(l) => gather.add(slots, batches, s, l, k as u32),
                        lod::Choice::Out => **out += 1,
                    }
                }
                gather.flush(slots, batches);
                // A shadow pass draws depth only, so its draws may go in any order: by the
                // pool's page, then by mesh, the parts of one `add_mesh_parts` (sharing
                // buffers) follow one another and are bound once (ADR 0018, 0047).
                if p > 0 {
                    by_buffers(batches);
                }
            });
        }
        mark("passes");
        // Cube faces being redrawn this frame: what casts within the light's reach (found
        // once for the six faces of a light) and in the face's frustum, over the casters only.
        let seen = &scratch.seen;
        scratch.casters.clear();
        scratch.casters.extend(
            (0..scratch.masks.len() as u32).filter(|&k| scratch.masks[k as usize] & CASTS != 0),
        );
        let casters = &scratch.casters;
        let mut lights_of: Vec<std::ops::Range<usize>> = Vec::new();
        for (k, f) in faces.iter().enumerate() {
            match lights_of.last_mut() {
                Some(r)
                    if faces[r.start].light_pos == f.light_pos
                        && faces[r.start].range == f.range =>
                {
                    r.end = k + 1
                }
                _ => lights_of.push(k..k + 1),
            }
        }
        let by_buffers = &by_buffers;
        let mut per_light: Vec<Vec<(Vec<u32>, Vec<Batch>)>> =
            self.jobs.par_map(&lights_of, 1, |r| {
                let light = &faces[r.start];
                let near: Vec<u32> = casters
                    .iter()
                    .copied()
                    .filter(|&k| {
                        let s = seen[k as usize].sphere;
                        (s.truncate() - light.light_pos).length() <= light.range + s.w
                    })
                    .collect();
                faces[r.clone()]
                    .iter()
                    .map(|job| {
                        let f = cull::Frustum::new(&job.view_proj, true);
                        let mut slots: Vec<u32> = Vec::new();
                        let mut batches: Vec<Batch> = Vec::new();
                        for &k in &near {
                            let s = &seen[k as usize];
                            if f.sees(s.sphere) {
                                // The depth chain's LOD0: the same depth, from welded corners.
                                let (mesh, material, lod) = (s.mesh, s.material, lod::DEPTH);
                                add_to_batches(&mut slots, &mut batches, mesh, material, lod, k);
                            }
                        }
                        by_buffers(&mut batches);
                        (slots, batches)
                    })
                    .collect()
            });
        mark("faces culled");
        // The instance buffer: the camera's pass, each cascade's, the see-through items', each
        // face's, then the skinned. A batch's start, counted from its pass's first instance, is
        // moved to where that pass begins.
        let mut lists: Vec<Vec<Batch>> = Vec::with_capacity(2 + CASCADES + faces.len());
        let mut placed = 0u32;
        let mut lay = |count: usize, mut batches: Vec<Batch>| {
            for b in &mut batches {
                b.start += placed;
            }
            placed += count as u32;
            lists.push(batches);
        };
        for (slots, batches) in scratch.passes.iter_mut() {
            lay(slots.len(), std::mem::take(batches));
        }
        lay(clear_pass.0.len(), clear_pass.1);
        for (slots, batches) in per_light.iter_mut().flatten() {
            lay(slots.len(), std::mem::take(batches));
        }
        let placed = placed as usize;
        stats.shadow_instances += scratch.passes[1..]
            .iter()
            .map(|(slots, _)| slots.len() as u32)
            .sum::<u32>();
        // What each pass draws of the items (ADR 0051): the camera's, each cascade's, the faces'.
        let geometry = |batches: &[Batch]| {
            let mut g = PassGeometry::default();
            for b in batches {
                let Some(m) = self.meshes.get(b.mesh.0) else {
                    continue;
                };
                let l = m.chain_of(b.lod).level(b.lod);
                g.instances += b.count;
                g.batches += 1;
                g.triangles += u64::from(l.index_count / 3) * u64::from(b.count);
                g.vertices += u64::from(l.vertices) * u64::from(b.count);
                if b.lod & !lod::DEPTH != 0 {
                    g.coarser += b.count;
                }
            }
            g
        };
        stats.camera = PassGeometry {
            left_out: left_out[0],
            ..geometry(&lists[0])
        };
        for c in 0..CASCADES {
            stats.cascades[c] = PassGeometry {
                left_out: left_out[1 + c],
                ..geometry(&lists[1 + c])
            };
        }
        for face in &lists[2 + CASCADES..] {
            let g = geometry(face);
            let f = &mut stats.faces;
            f.instances += g.instances;
            f.batches += g.batches;
            f.triangles += g.triangles;
            f.vertices += g.vertices;
        }
        // Each batch's draw arguments, the lists one after another (ADR 0047): a stretch of a
        // pass's batches is a stretch of them, one multi-draw.
        let mut draw = 0u32;
        for b in lists.iter_mut().flatten() {
            b.draw = draw;
            draw += 1;
        }
        if self.multi_draw {
            self.write_draw_args(&lists, draw as u64, &ranges, &levels);
        }
        mark("args");
        let mut lists = lists.into_iter();
        let main = lists.next().unwrap_or_default();
        let shadow: Vec<Vec<Batch>> = lists.by_ref().take(CASCADES).collect();
        let clear = lists.next().unwrap_or_default();
        let face_batches: Vec<Vec<Batch>> = lists.collect();
        // Each pass's places in the buffer's order, and whether the camera draws them (with
        // the normal matrix) or a shadow pass (the model alone).
        let mut segments: Vec<(&[u32], bool)> = Vec::with_capacity(2 + CASCADES + faces.len());
        for (p, (slots, _)) in scratch.passes.iter().enumerate() {
            segments.push((slots, p == 0));
        }
        segments.push((&clear_pass.0, true));
        for (slots, _) in per_light.iter().flatten() {
            segments.push((slots, false));
        }
        mark("faces");
        // Skinned items follow, batched the same way; the palette offset rides in the
        // normal matrix's unused fourth column.
        let mut sk: Vec<SkinnedItem> = std::mem::take(&mut self.skin.pending);
        sk.sort_by_key(|it| (it.material, it.mesh));
        let mut skin_batches: Vec<SkinBatch> = Vec::new();
        let mut skin_instances: Vec<InstanceU> = Vec::new();
        debug_assert!(
            sk.iter().all(|it| self.materials.live(it.material.0)),
            "a skinned item of a removed material"
        );
        for it in sk.iter().filter(|it| self.materials.live(it.material.0)) {
            let mut normal = [[0.0f32; 4]; 4];
            normal[3][0] = it.palette_offset as f32;
            normal[3][1] = it.layers as f32;
            skin_instances.push(InstanceU {
                model: it.transform.to_cols_array_2d(),
                normal,
            });
            let n = (placed + skin_instances.len()) as u32 - 1;
            match skin_batches.last_mut() {
                Some(b) if b.mesh == it.mesh && b.material == it.material => b.count += 1,
                _ => skin_batches.push(SkinBatch {
                    mesh: it.mesh,
                    material: it.material,
                    start: n,
                    count: 1,
                }),
            }
        }
        let skin_models: Vec<[[f32; 4]; 4]> = skin_instances.iter().map(|i| i.model).collect();
        let skin_hash = skinned::skin_hash(
            sk.iter().filter(|it| self.materials.live(it.material.0)),
            self.skin.pending_palette.len(),
        );
        self.skin.pending = sk;
        let skin_prev = self.skin.upload_palette(
            &self.ctx.device,
            &self.ctx.queue,
            skin_hash,
            &skin_models,
            motion,
        );
        let total = placed + skin_instances.len();
        let needed = total.max(1) as u64;
        if needed > self.instance_capacity {
            self.instance_capacity = needed.next_power_of_two();
            let device = &self.ctx.device;
            self.instances = Self::make_instance_buffer(device, self.instance_capacity);
            self.motion.grow(device, self.instance_capacity);
            self.remake_frame_bind_group();
            let device = &self.ctx.device;
            self.lights_gpu.face_group = lights::LightsGpu::make_face_group(
                device,
                &self.lights_gpu.face_layout,
                &self.lights_gpu.face_uniforms,
                &self.instances,
            );
            self.shadow_bind_groups = Self::make_shadow_bind_groups(
                device,
                &self.shadow_layout,
                &self.shadow_uniforms,
                &self.instances,
            );
        }
        if let Some(size) = wgpu::BufferSize::new((total * INSTANCE_SIZE) as u64) {
            // Written where the queue stages it, in slices side by side. The camera's passes
            // read an instance's normal matrix and the shadow passes its model alone
            // (`shaders/shadow.wgsl`): a shadow pass's instance is written its model only, and
            // the normal matrix is worked out only for what the camera draws (ADR 0040).
            let staging = std::time::Instant::now();
            let mut view = self
                .ctx
                .queue
                .write_buffer_with(&self.instances, 0, size)
                .expect("the instance buffer holds this frame's instances");
            self.staged_in = staging.elapsed();
            mark("staged");
            let (mut rest, skinned) = view.slice(..).split_at(placed * INSTANCE_SIZE);
            let mut pieces = Vec::new();
            for &(slots, camera) in &segments {
                for piece in slots.chunks(INSTANCES_PER_UPLOAD_JOB) {
                    let (head, tail) = rest.split_at(piece.len() * INSTANCE_SIZE);
                    pieces.push((piece, camera, head));
                    rest = tail;
                }
            }
            let (models, order) = (&scratch.models, &order);
            self.jobs.scope(|s| {
                for (piece, camera, slice) in pieces {
                    s.spawn(move |_| {
                        if camera {
                            let (whole, _) = slice.into_chunks::<INSTANCE_SIZE>();
                            for (out, &k) in whole.into_iter().zip(piece) {
                                let it = &items[order[k as usize] as usize];
                                let inst = InstanceU {
                                    model: models[k as usize],
                                    normal: instance_normal(
                                        &it.transform,
                                        it.layers,
                                        it.wet,
                                        it.wire,
                                    ),
                                };
                                out.write(bytemuck::cast(inst));
                            }
                        } else {
                            let (halves, _) = slice.into_chunks::<MODEL_SIZE>();
                            for (out, &k) in halves.into_iter().step_by(2).zip(piece) {
                                out.write(bytemuck::cast(models[k as usize]));
                            }
                        }
                    });
                }
            });
            let mut skinned = skinned;
            skinned.copy_from_slice(bytemuck::cast_slice(&skin_instances));
        }
        mark("uploaded");
        if motion {
            // Last frame's model of each instance the prepass draws: the model of the item at
            // the same place in last frame's batch order, when the list is last frame's (ADR
            // 0037): the same list sorts to the same order.
            let same = !self.reset
                && self.motion.same_items(hash, items.len())
                && scratch.last_models.len() == n;
            let (main_slots, models, last) =
                (&scratch.passes[0].0, &scratch.models, &scratch.last_models);
            scratch.prev.clear();
            scratch.prev.extend(
                main_slots
                    .iter()
                    .map(|&k| motion::prev_model(same, last, models[k as usize], k as usize)),
            );
            self.motion.write_models(&self.ctx.queue, 0, &scratch.prev);
            self.motion
                .write_models(&self.ctx.queue, placed, &skin_prev);
            self.motion.keep_items(hash, items.len());
            std::mem::swap(&mut scratch.models, &mut scratch.last_models);
        }
        self.scratch = scratch;
        self.order_cache.1 = order;
        mark("written");
        if self.profile.encode && self.frame.is_multiple_of(60) {
            eprintln!("shoal prepare: {marks:?}, {total} instances");
        }
        self.prepare_marks.clear();
        self.prepare_marks.extend_from_slice(&marks);
        Prepared {
            main,
            shadow,
            faces: face_batches,
            skin: skin_batches,
            clear,
            refracts,
        }
    }

    /// Each batch's draw arguments into `draw_args` at its `draw`: `lists` holds `count` batches
    /// in all, their `draw` numbering them in order; `ranges` each mesh's index count, first
    /// index, base vertex and where `levels` holds its levels' index counts and first indices
    /// (ADR 0051).
    fn write_draw_args(
        &mut self,
        lists: &[Vec<Batch>],
        count: u64,
        ranges: &[[u32; 4]],
        levels: &[[[u32; 2]; 2 * lod::MAX_LEVELS]],
    ) {
        if count > self.draw_args_capacity {
            self.draw_args_capacity = count.next_power_of_two();
            self.draw_args = Self::make_draw_args_buffer(&self.ctx.device, self.draw_args_capacity);
        }
        let Some(size) = wgpu::BufferSize::new(count * DRAW_ARGS_SIZE) else {
            return;
        };
        let Some(mut view) = self.ctx.queue.write_buffer_with(&self.draw_args, 0, size) else {
            return;
        };
        let (args, _) = view.slice(..).into_chunks::<{ DRAW_ARGS_SIZE as usize }>();
        for (out, b) in args.into_iter().zip(lists.iter().flatten()) {
            // A batch's mesh is held (culling draws nothing of a removed one).
            let [mut index_count, mut first_index, base_vertex, at] =
                ranges.get(b.mesh.0 as usize).copied().unwrap_or([0; 4]);
            if b.lod != 0 && at != u32::MAX {
                let depth = if b.lod & lod::DEPTH != 0 {
                    lod::MAX_LEVELS
                } else {
                    0
                };
                [index_count, first_index] =
                    levels[at as usize][depth + (b.lod & !lod::DEPTH) as usize];
            }
            let a = [index_count, b.count, first_index, base_vertex, b.start];
            out.write(bytemuck::cast(a));
        }
    }

    /// The globals and the motion uniform for a frame seen by `cam`, its projection jittered
    /// under TAA (the sample of a still, or the frame's place in the live sequence); returns what
    /// TAA's passes need of it.
    fn write_globals(&mut self, cam: &Camera, light: &Lighting) -> taa::TaaFrame {
        let taa_on = self.antialias == Antialias::Taa;
        let jitter = match (taa_on, self.still) {
            (false, _) => Vec2::ZERO,
            (true, Some(k)) => taa::jitter(k),
            (true, None) => taa::frame_jitter(self.frame),
        };
        let noise_frame = match (taa_on, self.still) {
            (false, _) => 0,
            (true, Some(k)) => k,
            (true, None) => (self.frame % 64) as u32,
        };
        let ndc = taa::jitter_ndc(jitter, self.width, self.height);
        let aspect = self.width as f32 / self.height as f32;
        let splits = camera::cascade_splits(cam.near, SHADOW_DISTANCE, CASCADES, 0.75);
        let sun = light.sun_dir.normalize();
        let mut mats = [Mat4::IDENTITY; CASCADES];
        let mut near = cam.near;
        for (i, &far) in splits.iter().enumerate() {
            mats[i] = camera::cascade_matrix(cam, aspect, near, far, sun, SHADOW_SIZE);
            near = far;
        }
        let view = cam.view();
        let proj = cam.proj(aspect);
        self.write_globals_raw(
            &GlobalsSetup {
                view,
                proj,
                position: cam.position,
                cascades: mats,
                splits: [splits[0], splits[1], splits[2], splits[3]],
                size: (self.width, self.height),
                capture: false,
                jitter: ndc,
                noise_frame: noise_frame as f32,
            },
            light,
        );
        let vp = self.view_proj;
        let prev = self.motion.write_camera(&self.ctx.queue, vp);
        taa::TaaFrame {
            inv_view_proj: taa::jittered(vp, ndc).inverse(),
            view_proj: vp,
            prev_view_proj: prev,
            jitter,
            still: self.still,
            reset: self.reset,
            sea: self.ocean.is_some(),
            near: cam.near,
        }
    }

    fn write_globals_raw(&mut self, setup: &GlobalsSetup, light: &Lighting) {
        self.sun_casts = light.sun_color.max_element() > 1e-3;
        // Culling and the cascades see the unjittered projection; the passes draw with the
        // jittered one.
        let vp = setup.proj * setup.view;
        self.view_proj = vp;
        // A metre at a metre's distance spans the projection's y scale over half the height.
        self.lod_eye = (
            setup.position,
            setup.proj.y_axis.y.abs() * setup.size.1 as f32 * 0.5,
        );
        let jvp = taa::jittered(vp, setup.jitter);
        self.eye = setup.position;
        let sun = light.sun_dir.normalize();
        let mut cascade_vp = [[[0.0; 4]; 4]; CASCADES];
        for (i, m) in setup.cascades.iter().enumerate() {
            cascade_vp[i] = m.to_cols_array_2d();
            self.cascade_mats[i] = *m;
            self.ctx.queue.write_buffer(
                &self.shadow_uniforms[i],
                0,
                bytemuck::bytes_of(&m.to_cols_array_2d()),
            );
        }
        let (w, h) = setup.size;
        let g = GlobalsU {
            view_proj: jvp.to_cols_array_2d(),
            inv_view_proj: jvp.inverse().to_cols_array_2d(),
            view: setup.view.to_cols_array_2d(),
            camera_pos: setup.position.extend(self.time).into(),
            sun_dir: sun.extend(light.sun_angular_radius).into(),
            // w: 1 for a frame, 0 while a room probe is captured.
            sun_color: light
                .sun_color
                .extend(if setup.capture { 0.0 } else { 1.0 })
                .into(),
            sky_params: [
                light.haze,
                light.sky_intensity,
                light.ground_albedo,
                light.inside_sky,
            ],
            fog: [
                light.fog_density,
                light.fog_height_falloff,
                light.fog_base_height,
                light.fog_max_opacity,
            ],
            // The sky's SH is worked out on the GPU from the atmosphere (ADR 0035, `air_sh`).
            sh: [[0.0; 4]; 9],
            cascade_vp,
            cascade_splits: setup.splits,
            shadow_params: [1.0 / SHADOW_SIZE as f32, 0.02, CASCADES as f32, 0.0],
            screen: [w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32],
            clouds: [
                light.cloud_cover.clamp(0.0, 1.0),
                light.cloud_thickness,
                light.cloud_height,
                light.cloud_wind,
            ],
            clock: [self.clock, setup.noise_frame, 0.0, 0.0],
        };
        self.ctx
            .queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        self.rooms_gpu
            .write(&self.ctx.queue, light, &self.lights_gpu.lights);
        self.grade_lut.write(&self.ctx.queue, &self.grade);
        let p = PostU {
            // Luminance arrives pre-exposed (ADR 0002).
            exposure: 1.0,
            bloom_strength: light.bloom_strength,
            vignette: light.vignette,
            // A still's grain and dither are the same however many frames came before it.
            frame: match self.still {
                Some(_) => 0.0,
                None => (self.frame % 1024) as f32,
            },
            grain: self.post_fx.grain.max(0.0),
            graded: if self.grade.is_neutral() { 0.0 } else { 1.0 },
            lut_size: post::LUT_SIZE as f32,
            purkinje: light.purkinje.clamp(0.0, 1.0),
        };
        self.ctx
            .queue
            .write_buffer(&self.post, 0, bytemuck::bytes_of(&p));
        if let Some(o) = &self.ocean {
            self.ocean_gpu
                .write(&self.ctx.queue, o, &self.foam_patches, &self.dry_holds);
        }
        self.sea_contact_gpu.write(
            &self.ctx.queue,
            self.ocean.as_ref(),
            self.hull_afloat.as_ref(),
        );
    }

    /// Mirror `probe`'s room in what is inside (`LAYER_INSIDE`), or nothing with `None`.
    /// The probe shows black until [`Renderer::refresh_room_probe`] captures it.
    pub fn set_room_probe(&mut self, probe: Option<RoomProbe>) {
        self.probe_gpu.probe = probe;
        self.probe_gpu.write(&self.ctx.queue, false);
    }

    /// Capture the room probe from `items` under `light`: six faces through the shadow,
    /// depth and lit passes, then its roughness mips. Unity rendered it as the eye came into
    /// a room and every four seconds after; the game decides when.
    pub fn refresh_room_probe(&mut self, items: &[DrawItem], light: &Lighting) {
        let Some(p) = self.probe_gpu.probe else {
            return;
        };
        // One sun cascade over the room and what stands round it.
        let half = (p.box_max - p.box_min) * 0.5;
        let radius = (half.length() + 6.0).max(8.0);
        let sun_m = camera::sphere_shadow_matrix(
            (p.box_min + p.box_max) * 0.5,
            radius,
            light.sun_dir.normalize(),
            SHADOW_SIZE,
        );
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(
            std::f32::consts::FRAC_PI_2,
            1.0,
            0.05,
        );
        // Its passes are timed with the frame drawn next, apart (ADR 0050).
        self.timer.open(&self.ctx.device);
        self.timer.set_probe(true);
        // Off while capturing, so the probe does not mirror its own old image.
        self.probe_gpu.write(&self.ctx.queue, false);
        for (face, (fwd, up)) in probe::FACES.iter().enumerate() {
            let view = glam::camera::rh::view::look_to_mat4(p.capture, *fwd, *up);
            self.write_globals_raw(
                &GlobalsSetup {
                    view,
                    proj,
                    position: p.capture,
                    cascades: [sun_m; CASCADES],
                    splits: [1.0e9; CASCADES],
                    size: (PROBE_SIZE, PROBE_SIZE),
                    capture: true,
                    jitter: Vec2::ZERO,
                    noise_frame: 0.0,
                },
                light,
            );
            let mut stats = FrameStats::default();
            let vp = self.view_proj;
            let lf = self.lights_gpu.prepare(
                &self.ctx.queue,
                p.capture,
                &view,
                &vp,
                std::f32::consts::FRAC_PI_2,
                1.0,
                PROBE_SIZE,
                PROBE_SIZE,
            );
            let prep = self.prepare_instances(items, &lf.faces, &mut stats, false);
            let targets = record::PassTargets {
                faces: &lf.faces,
                cascades: 1,
                depth: &self.probe_gpu.depth_view,
                mask: &self.probe_gpu.mask_view,
                normal: &self.probe_gpu.normal_view,
                velocity: &self.probe_gpu.velocity_view,
                color: self.probe_gpu.face_view(face),
                screen: false,
                sprites: false,
                clear: None,
                always_clear: false,
                air: false,
            };
            let shape = targets.shape(&prep, false);
            let plan = record::Plan::new(
                &prep,
                &shape,
                0,
                |a, b| self.same_buffers(a, b),
                self.multi_draw,
            );
            let runs = plan.runs(self.record_jobs, self.jobs.threads());
            let (cmds, _, _) = self.record_runs(&plan, &runs, &prep, &targets, &mut stats, true);
            self.ctx.queue.submit(cmds);
        }
        let mut enc = self
            .ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("probe filter"),
            });
        self.timer.step(&mut enc, "probe filter", |enc| {
            self.probe_gpu.filter(&self.ctx.queue, enc, &self.timer);
            self.probe_sh.encode(enc, &self.timer);
        });
        self.timer.set_probe(false);
        self.ctx.queue.submit([enc.finish()]);
        self.probe_gpu.write(&self.ctx.queue, true);
    }

    /// Whether meshes `a` and `b` draw from the same buffers (parts of one `add_mesh_parts`, or
    /// meshes in one page of the pool).
    fn same_buffers(&self, a: MeshHandle, b: MeshHandle) -> bool {
        let (a, b) = (self.mesh_gpu(a), self.mesh_gpu(b));
        a.vertices == b.vertices && a.indices == b.indices
    }

    /// TAA (its resolve and finishing pass, over the HDR target), exposure metering, bloom, the
    /// tonemap and FXAA to `output`, once the HDR target is drawn.
    fn encode_tail(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        output: &wgpu::TextureView,
        dt: f32,
        taa_frame: &taa::TaaFrame,
    ) {
        if self.antialias == Antialias::Taa {
            self.taa.write(
                &self.ctx.queue,
                taa_frame,
                &self.post_fx,
                (self.width, self.height),
            );
            self.taa.encode(enc, &self.targets.hdr_view, &self.timer);
        }
        self.exposure_gpu
            .meter(&self.ctx.queue, enc, &self.exposure, dt, &self.timer);

        // Bloom: down the chain, then back up adding each level into the one above.
        let levels = self.bloom.mip_views.len();
        for i in 0..levels {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom down"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.bloom.mip_views[i],
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.timer.render("bloom down"),
                ..Default::default()
            });
            pass.set_pipeline(if i == 0 {
                &self.bloom_down_first
            } else {
                &self.bloom_down
            });
            pass.set_bind_group(0, &self.bloom.down_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
        for i in (0..levels - 1).rev() {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom up"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.bloom.mip_views[i],
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.timer.render("bloom up"),
                ..Default::default()
            });
            pass.set_pipeline(&self.bloom_up);
            pass.set_blend_constant(wgpu::Color {
                r: post::BLOOM_SCATTER,
                g: post::BLOOM_SCATTER,
                b: post::BLOOM_SCATTER,
                a: post::BLOOM_SCATTER,
            });
            pass.set_bind_group(0, &self.bloom.up_groups[i], &[]);
            pass.draw(0..3, 0..1);
        }

        // Tonemap to the output, or to FXAA's target and FXAA from there to the output.
        let fxaa = self.antialias == Antialias::Fxaa;
        let tonemapped = if fxaa { &self.fxaa.ldr_view } else { output };
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tonemap"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: tonemapped,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: self.timer.render("tonemap"),
            ..Default::default()
        });
        pass.set_pipeline(&self.tonemap_pipeline);
        pass.set_bind_group(0, &self.tonemap_bind_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        if fxaa {
            self.fxaa.encode(enc, output, &self.timer);
        }
    }

    /// Record a frame to `output`: its command buffers, to submit in this order, and its
    /// stats.
    fn encode(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
        output: &wgpu::TextureView,
    ) -> (Vec<wgpu::CommandBuffer>, FrameStats) {
        let clock = std::time::Instant::now();
        let mut marks: Vec<(&str, f64)> = Vec::new();
        let mut mark = |name: &'static str| marks.push((name, clock.elapsed().as_secs_f64() * 1e3));
        // A switch into TAA, or a cut, starts its history and the motion afresh.
        if self.antialias != self.last_antialias {
            self.reset |= self.antialias == Antialias::Taa;
            self.last_antialias = self.antialias;
        }
        if self.reset {
            self.motion.forget();
            self.skin.forget_motion();
            self.screen_gpu.forget();
        }
        let taa_frame = self.write_globals(cam, light);
        self.air.prepare(&self.ctx.queue, light, cam.position);
        self.exposure_gpu.begin(&self.ctx.queue, &self.exposure);
        mark("globals");
        let now = std::time::Instant::now();
        let dt = self
            .last_frame
            .map(|t| (now - t).as_secs_f32().min(0.25))
            .unwrap_or(1.0 / 60.0);
        self.last_frame = Some(now);
        let mut stats = FrameStats::default();
        let aspect = self.width as f32 / self.height as f32;
        let lf = self.lights_gpu.prepare(
            &self.ctx.queue,
            cam.position,
            &cam.view(),
            &self.view_proj,
            cam.fov_y,
            aspect,
            self.width,
            self.height,
        );
        stats.lights = lf.lights;
        stats.shadowed_lights = lf.shadowed;
        stats.shadow_faces_drawn = lf.faces.len() as u32;
        mark("lights");
        self.screen_gpu.prepare(
            &self.ctx.queue,
            &self.indirect,
            cam.proj(aspect),
            cam.position,
            &self.lights_gpu.lights,
        );
        let profile = self.profile.encode && self.frame.is_multiple_of(60);
        let preparing = std::time::Instant::now();
        let prep = self.prepare_instances(items, &lf.faces, &mut stats, true);
        self.prepared_in = preparing.elapsed();
        self.reset = false;
        mark("prepared");
        {
            let views: Vec<Option<&wgpu::TextureView>> =
                self.textures.each().map(|t| t.map(|t| &t.view)).collect();
            self.sprites_gpu
                .prepare(&self.ctx.device, &self.ctx.queue, cam.position, &views);
        }
        mark("sprites");
        // The tail (exposure, bloom, tonemap, FXAA) is cheap and writes the meter's state:
        // recorded here, before the passes borrow the renderer, and submitted after them.
        let mut tail = self
            .ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame tail"),
            });
        let tail_step = self.timer.begin_step(&mut tail, "tail");
        self.encode_tail(&mut tail, output, dt, &taa_frame);
        self.timer.end_step(&mut tail, tail_step);
        mark("tail");

        // Every pass that draws the items, cut into runs recorded in parallel (ADR 0018).
        let targets = record::PassTargets {
            faces: &lf.faces,
            cascades: CASCADES,
            depth: &self.targets.depth_view,
            mask: &self.targets.sea_mask_view,
            normal: &self.targets.normal_view,
            velocity: &self.targets.velocity_view,
            color: &self.targets.hdr_view,
            screen: true,
            sprites: true,
            clear: Some(&self.targets.reactive_view),
            // Under TAA the transparent pass is always drawn: the sprites write the reactive
            // mask there, and it is cleared there.
            always_clear: self.antialias == Antialias::Taa,
            air: true,
        };
        let plan = record::Plan::new(
            &prep,
            &targets.shape(&prep, self.indirect.reads_history()),
            self.sprites_gpu.runs.len(),
            |a, b| self.same_buffers(a, b),
            self.multi_draw,
        );
        // `SHOAL_PROFILE=passes`: the profiled frames record a pass at a time, to time each.
        let each_pass = profile && self.profile.passes;
        let runs = if each_pass {
            plan.each_pass()
        } else {
            plan.runs(self.record_jobs, self.jobs.threads())
        };
        let (mut cmds, commands, times) =
            self.record_runs(&plan, &runs, &prep, &targets, &mut stats, !each_pass);
        self.recorded_draws = commands;
        mark("passes");
        self.screen_gpu
            .advance(&self.indirect, self.view_proj, cam.position);
        cmds.push(tail.finish());
        mark("finished");
        if profile {
            let each: Vec<String> = runs
                .iter()
                .zip(&times)
                .map(|(r, ms)| {
                    let passes: Vec<String> = plan
                        .pieces(r.clone())
                        .map(|(p, s)| format!("{p:?}[{}..{}]", s.start, s.end))
                        .collect();
                    format!(
                        "{ms:.2} ms, cost {}: {}",
                        plan.run_cost(r.clone()),
                        passes.join(" ")
                    )
                })
                .collect();
            eprintln!(
                "shoal encode: {marks:?}; {} items, {} draws in {} runs (cost {})\n  {}",
                items.len(),
                stats.draw_calls,
                runs.len(),
                plan.cost(),
                each.join("\n  ")
            );
        }
        self.frame += 1;
        (cmds, stats)
    }

    /// Draw a frame to the window. Returns `None` when the surface was lost (it is reconfigured).
    pub fn render(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
    ) -> Option<FrameStats> {
        self.render_with(items, cam, light, |_| {})
    }

    /// [`Renderer::render`], with `overlay` drawing over the tonemapped frame before it is shown.
    pub fn render_with(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
        overlay: impl FnOnce(&mut OverlayTarget),
    ) -> Option<FrameStats> {
        let surface = self
            .ctx
            .surface
            .as_ref()
            .expect("render() needs a window; use capture()");
        let acquiring = std::time::Instant::now();
        let acquired = surface.get_current_texture();
        self.acquired_in = acquiring.elapsed();
        let frame = match acquired {
            wgpu::CurrentSurfaceTexture::Success(f)
            | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => {
                if let Some(c) = &self.surface_config {
                    surface.configure(&self.ctx.device, c);
                }
                return None;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.output_format),
            ..Default::default()
        });
        let encoding = std::time::Instant::now();
        self.timer.open(&self.ctx.device);
        let (mut cmds, stats) = self.encode(items, cam, light, &view);
        self.encoded_in = encoding.elapsed();
        let over = self.overlay_commands(&view, overlay);
        cmds.push(over);
        cmds.extend(self.timer.close(&self.ctx.device));
        let submitting = std::time::Instant::now();
        self.ctx.queue.submit(cmds);
        self.queued_in = submitting.elapsed();
        self.timer.submitted();
        let presenting = std::time::Instant::now();
        self.ctx.queue.present(frame);
        self.presented_in = presenting.elapsed();
        self.submitted_in = self.queued_in + self.presented_in;
        Some(stats)
    }

    /// The exposure the GPU holds now: (linear pre-exposure, EV100). Blocks on the GPU; for
    /// tools, tests and benchmark logs, not the frame loop.
    pub fn read_exposure(&self) -> (f32, f32) {
        let device = &self.ctx.device;
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("exposure readback"),
            size: 16,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(&self.exposure_gpu.state, 0, &buf, 0, 16);
        self.ctx.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let v: Vec<f32> = match buf.slice(..).get_mapped_range() {
            Ok(m) => bytemuck::cast_slice(&m).to_vec(),
            Err(_) => vec![0.0; 4],
        };
        (v[0], v[1])
    }

    /// Draw a frame into an offscreen target and wait for the GPU, for benchmarks: returns
    /// the stats, the CPU time spent recording, and the wall time until the GPU finished.
    pub fn bench_frame(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
    ) -> (FrameStats, std::time::Duration, std::time::Duration) {
        if self.bench_target.as_ref().map(|(w, h, _)| (*w, *h)) != Some((self.width, self.height)) {
            let tex = self.ctx.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("bench target"),
                size: wgpu::Extent3d {
                    width: self.width,
                    height: self.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.output_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.bench_target = Some((
                self.width,
                self.height,
                tex.create_view(&Default::default()),
            ));
        }
        let view = self.bench_target.as_ref().expect("bench target").2.clone();
        let t0 = std::time::Instant::now();
        self.timer.open(&self.ctx.device);
        let (mut cmds, stats) = self.encode(items, cam, light, &view);
        let cpu = t0.elapsed();
        cmds.extend(self.timer.close(&self.ctx.device));
        self.ctx.queue.submit(cmds);
        self.timer.submitted();
        let _ = self.ctx.device.poll(wgpu::PollType::wait_indefinitely());
        (stats, cpu, t0.elapsed())
    }

    /// Draw a frame offscreen and read it back as tightly packed RGBA8 (sRGB).
    pub fn capture(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
    ) -> (u32, u32, Vec<u8>, FrameStats) {
        self.capture_with(items, cam, light, |_| {})
    }

    /// [`Renderer::capture`], with `overlay` drawing over the tonemapped frame before readback.
    pub fn capture_with(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
        overlay: impl FnOnce(&mut OverlayTarget),
    ) -> (u32, u32, Vec<u8>, FrameStats) {
        let (w, h) = (self.width, self.height);
        let device = &self.ctx.device;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.output_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = tex.create_view(&Default::default());
        if matches!(self.exposure, Exposure::Auto { .. }) {
            // One metered frame first, adapting at once, so a still is exposed for itself.
            self.exposure_gpu.snap = true;
            let (cmds, _) = self.encode(items, cam, light, &view);
            self.ctx.queue.submit(cmds);
        }
        // Under TAA a still is the average of `SHOT_SAMPLES` frames of its instant, each
        // jittered by the next offset, the exposure held: the same picture on every run, however
        // many frames came before it (ADR 0037).
        let samples = if self.antialias == Antialias::Taa {
            taa::SHOT_SAMPLES
        } else {
            1
        };
        self.exposure_gpu.hold = true;
        for k in 0..samples - 1 {
            self.still = Some(k);
            self.reset |= k == 0;
            let (cmds, _) = self.encode(items, cam, light, &view);
            self.ctx.queue.submit(cmds);
        }
        self.still = (samples > 1).then_some(samples - 1);
        self.reset |= samples == 1 && self.antialias == Antialias::Taa;
        let (mut cmds, stats) = self.encode(items, cam, light, &view);
        self.still = None;
        self.exposure_gpu.hold = false;
        // The live frames after it start their history afresh.
        self.reset = true;
        let over = self.overlay_commands(&view, overlay);
        let row = (w * 4).div_ceil(256) * 256;
        let buf = self.ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.ctx.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        cmds.push(over);
        cmds.push(enc.finish());
        self.ctx.queue.submit(cmds);
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.ctx
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = slice.get_mapped_range().expect("mapped range");
        let bgra = matches!(
            self.output_format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut out = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let line = &data[(y * row) as usize..(y * row + w * 4) as usize];
            if bgra {
                for px in line.as_chunks::<4>().0 {
                    out.extend_from_slice(&[px[2], px[1], px[0], 255]);
                }
            } else {
                for px in line.as_chunks::<4>().0 {
                    out.extend_from_slice(&[px[0], px[1], px[2], 255]);
                }
            }
        }
        drop(data);
        buf.unmap();
        (w, h, out, stats)
    }
}

fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

/// Box-filtered mip chain; colour channels averaged in linear light when `srgb`.
fn mip_chain(width: u32, height: u32, rgba: &[u8], srgb: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let lut: Vec<f32> = (0..=255u8).map(srgb_to_linear).collect();
    let mut out = vec![(width, height, rgba.to_vec())];
    let (mut w, mut h) = (width, height);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let prev = &out.last().unwrap().2;
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut sum = 0.0f32;
                    let mut n = 0.0f32;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let sx = (x * 2 + dx).min(w - 1);
                            let sy = (y * 2 + dy).min(h - 1);
                            let v = prev[((sy * w + sx) * 4 + c) as usize];
                            sum += if srgb && c < 3 {
                                lut[v as usize]
                            } else {
                                v as f32 / 255.0
                            };
                            n += 1.0;
                        }
                    }
                    let avg = sum / n;
                    next[((y * nw + x) * 4 + c) as usize] = if srgb && c < 3 {
                        linear_to_srgb(avg)
                    } else {
                        (avg * 255.0 + 0.5) as u8
                    };
                }
            }
        }
        out.push((nw, nh, next));
        w = nw;
        h = nh;
    }
    out
}

/// The present mode for vsync on or off.
/// Whether an environment variable turns a thing off (set to 0).
fn env_off(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v == "0")
}

/// Whether the device can draw a pass's batches as multi-draws (ADR 0047): indirect draws, and
/// a first instance in their arguments (each batch's instances are found by it). On D3D12 the
/// shader's instance index takes the first instance of an indirect draw only through wgpu's
/// checks of the arguments, which write it beside them; they are on unless
/// `WGPU_VALIDATION_INDIRECT_CALL=0`.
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
        || !env_off("WGPU_VALIDATION_INDIRECT_CALL");
    first_instance && indirect && checked
}

/// `SHOAL_SERIAL_RECORD=1` records a frame on one thread; `SHOAL_RECORD_JOBS=n` in n runs.
fn record_jobs_from_env() -> usize {
    if std::env::var_os("SHOAL_SERIAL_RECORD").is_some_and(|v| v != "0") {
        return 1;
    }
    std::env::var("SHOAL_RECORD_JOBS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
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

    /// A wire's least reach from its axis as pbr.wgsl's `wire_widened` works it out from the
    /// frame's view_proj and height alone (its distance over the focal length in its second
    /// row) is WIRE_LEAST_PX of the frame's pixels there, whichever way the eye looks; and the
    /// shader keeps the renderer's constant.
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

    /// The frame's globals as common.wgsl lays them out (naga's layout of its `Globals`) and as
    /// the renderer writes them: the same size, every member at the same offset.
    #[test]
    fn globals_match_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = include_str!("shaders/common.wgsl");
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("common: {}", e.emit_to_string(src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Globals"))
            .expect("struct Globals");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<GlobalsU>()
        );
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("Globals is a struct");
        };
        let rust = [
            ("view_proj", offset_of!(GlobalsU, view_proj)),
            ("inv_view_proj", offset_of!(GlobalsU, inv_view_proj)),
            ("view", offset_of!(GlobalsU, view)),
            ("camera_pos", offset_of!(GlobalsU, camera_pos)),
            ("sun_dir", offset_of!(GlobalsU, sun_dir)),
            ("sun_color", offset_of!(GlobalsU, sun_color)),
            ("sky_params", offset_of!(GlobalsU, sky_params)),
            ("fog", offset_of!(GlobalsU, fog)),
            ("sh", offset_of!(GlobalsU, sh)),
            ("cascade_vp", offset_of!(GlobalsU, cascade_vp)),
            ("cascade_splits", offset_of!(GlobalsU, cascade_splits)),
            ("shadow_params", offset_of!(GlobalsU, shadow_params)),
            ("screen", offset_of!(GlobalsU, screen)),
            ("clouds", offset_of!(GlobalsU, clouds)),
            ("clock", offset_of!(GlobalsU, clock)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
    }

    /// A material's uniform as pbr.wgsl lays out its `Material` (naga's layout, the module put
    /// together as the renderer does) and as `add_material` writes it: the same size, every
    /// member at the same offset.
    #[test]
    fn a_materials_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = format!(
            "{}\n{}",
            include_str!("shaders/common.wgsl"),
            clear_source()
        );
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("clear: {}", e.emit_to_string(&src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Material"))
            .expect("struct Material");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<MaterialU>()
        );
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("Material is a struct");
        };
        let plate = offset_of!(MaterialU, plate);
        let see = offset_of!(MaterialU, see);
        let rust = [
            ("base_color", offset_of!(MaterialU, base_color)),
            ("emissive", offset_of!(MaterialU, emissive)),
            ("params", offset_of!(MaterialU, params)),
            ("uv_xform", offset_of!(MaterialU, uv_xform)),
            ("plate", plate),
            ("plate_run", plate + 16),
            ("grime", plate + 32),
            ("see_absorb", see),
            ("see_scatter", see + 16),
            ("see_shape", see + 32),
            ("see_flow", see + 48),
            ("shading", offset_of!(MaterialU, shading)),
            ("shading_more", offset_of!(MaterialU, shading) + 16),
            ("livery", offset_of!(MaterialU, livery)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
    }

    /// The see-through kinds as clear.wgsl reads them: opaque all zeros (no change to what pbr
    /// reads), glass 1, water 2 with its parameters where the shader looks for them.
    #[test]
    fn a_surface_is_packed_as_clear_wgsl_reads_it() {
        assert_eq!(Surface::Opaque.packed(), [[0.0; 4]; 4]);
        assert_eq!(Surface::Glass.packed()[0][3], 1.0);
        let w = Water {
            absorb: Vec3::new(0.5, 0.2, 0.3),
            scatter: Vec3::new(0.01, 0.06, 0.05),
            refraction: 2.0,
            ripple: 0.05,
            ripple_length: 0.7,
            contact: 0.04,
            murk: 0.03,
            flow: Flow::Sheet {
                thick: 0.05,
                foam: 2.0,
            },
        };
        assert_eq!(
            Surface::Water(w).packed(),
            [
                [0.5, 0.2, 0.3, 2.0],
                [0.01, 0.06, 0.05, 0.03],
                [1.0, 0.05, 0.7, 0.04],
                [2.0, 2.0, 0.05, 0.0],
            ],
            "refraction kept to 0..1"
        );
        assert_eq!(
            Flow::Still.packed(),
            [0.0; 4],
            "still water reads no tangent"
        );
        assert_eq!(Flow::Body { foam: 1.5 }.packed(), [1.0, 1.5, 0.0, 0.0]);
        assert_eq!(Flow::Froth { round: true }.packed(), [3.0, 0.0, 0.0, 1.0]);
        let wgsl = include_str!("shaders/clear.wgsl");
        assert!(wgsl.contains("const SEE_WATER: f32 = 2.0;"));
        assert!(Surface::Water(Water::MURKY).see_through() && Surface::Glass.see_through());
        assert!(!Surface::default().see_through());
    }

    /// A window as window.wgsl reads it: kind 3 after its through, then knee, keep, wave and
    /// haze; drawn opaque, not in the transparent pass.
    #[test]
    fn a_window_is_packed_as_window_wgsl_reads_it() {
        let w = Window {
            through: Vec3::new(0.8, 0.85, -1.0),
            knee: 0.5,
            keep: 1.5,
            wave: 0.01,
            haze: 0.02,
        };
        assert_eq!(
            Surface::Window(w).packed(),
            [
                [0.8, 0.85, 0.0, 3.0],
                [0.5, 1.0, 0.01, 0.02],
                [0.0; 4],
                [0.0; 4]
            ],
            "through kept to zero or more, keep to 0..1"
        );
        let wgsl = include_str!("shaders/window.wgsl");
        assert!(wgsl.contains("const SEE_WINDOW: f32 = 3.0;"));
        assert!(!Surface::Window(Window::CLEAR).see_through());
        assert_eq!(Window::DARK.through, Vec3::ZERO);
        assert!(Window::CLEAR.through.min_element() > 0.5);
    }

    /// The batch order is by material, then mesh, then the item's index, whether its keys are
    /// sorted narrow or wide.
    #[test]
    fn the_batch_order_is_the_same_narrow_or_wide() {
        let item = |mesh: u32, material: u32| {
            DrawItem::new(MeshHandle(mesh), MaterialHandle(material), Mat4::IDENTITY)
        };
        let narrow = vec![item(3, 1), item(2, 1), item(9, 0), item(2, 1), item(0, 2)];
        assert_eq!(batch_order(&narrow), vec![2, 1, 3, 0, 4]);
        let mut wide = narrow.clone();
        wide.push(item(1 << 20, 0));
        assert_eq!(batch_order(&wide), vec![2, 5, 1, 3, 0, 4]);
    }

    /// The radix sort orders a list as a comparison sort does, whatever bytes its high words
    /// share (ADR 0044).
    #[test]
    fn the_radix_sort_is_a_comparison_sorts_order() {
        let mut seed = 99u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for (n, high_mask) in [
            (0, 0xffff_ffff),
            (1, 0xffff_ffff),
            (7, 0),
            (5000, 0xffff_ffff),
            (5000, 0x00ff_00ff),
            (5000, 0x0003_0fff),
            (65_000, 0x00ff_ffff),
        ] {
            let keys: Vec<u64> = (0..n as u64)
                .map(|i| ((rnd() & high_mask) << 32) | i)
                .collect();
            let mut sorted = keys.clone();
            sorted.sort_unstable();
            let mut keys = keys;
            radix_sort_high(&mut keys, &mut Vec::new());
            assert_eq!(keys, sorted, "{n} keys under {high_mask:#x}");
        }
    }

    /// A crowd's batch order timed, compared and radix-sorted: run with `cargo test --release
    /// -p shoal_render --lib -- --ignored the_batch_order_is_timed --nocapture`.
    #[test]
    #[ignore = "a benchmark"]
    fn the_batch_order_is_timed() {
        let mut seed = 7u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        // 64,000 items over 300 paints and 20,000 meshes: in runs of a mesh and paint (a
        // fitting placed again and again) as a ship lists them, then each item its own.
        for longest in [8, 1] {
            let mut items = Vec::new();
            while items.len() < 64_000 {
                let (mesh, material) = ((rnd() % 20_000) as u32, (rnd() % 300) as u32);
                for _ in 0..1 + rnd() % longest {
                    items.push(DrawItem::new(
                        MeshHandle(mesh),
                        MaterialHandle(material),
                        Mat4::IDENTITY,
                    ));
                }
            }
            let time = |f: &dyn Fn()| {
                let mut ms: Vec<f64> = (0..50)
                    .map(|_| {
                        let t = std::time::Instant::now();
                        f();
                        t.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();
                ms.sort_by(f64::total_cmp);
                ms[25]
            };
            // As it was: the list hashed, then read again for its keys, compared.
            let before = time(&|| {
                std::hint::black_box(list_hash(&items));
                std::hint::black_box(before_order(&items));
            });
            let kept = std::cell::RefCell::new(Vec::new());
            let read = time(&|| {
                std::hint::black_box(list_hash(&items));
                std::hint::black_box(list_keys(&items, &mut kept.borrow_mut()).meshes);
            });
            let mut pairs = Vec::new();
            let keys = list_keys(&items, &mut pairs);
            let sort = std::cell::RefCell::new((SortScratch::default(), Vec::new()));
            let sorted = time(&|| {
                let (scratch, order) = &mut *sort.borrow_mut();
                order_into(&items, &keys, &pairs, scratch, order);
            });
            assert_eq!(batch_order(&items), before_order(&items));
            println!(
                "{} items in runs of 1 to {longest}, median of 50: before (hashed, keyed, compared) {before:.3} ms; now hashed and keyed {read:.3} ms + radix-sorted {sorted:.3} ms",
                items.len()
            );
        }
    }

    /// The batch order as it was sorted before ADR 0044.
    fn before_order(items: &[DrawItem]) -> Vec<u32> {
        let mut keys: Vec<u64> = items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                (u64::from(it.material.0) << 48) | (u64::from(it.mesh.0) << 32) | i as u64
            })
            .collect();
        keys.sort_unstable();
        keys.iter().map(|k| *k as u32).collect()
    }

    /// A shadow pass's instances are written their model alone (ADR 0040): the shader the sun's
    /// cascades and the lamps' cube faces draw with reads nothing else of an instance.
    #[test]
    fn the_shadow_passes_read_an_instances_model_alone() {
        let src = include_str!("shaders/shadow.wgsl");
        let reads: Vec<&str> = src
            .match_indices("instances[")
            .map(|(at, _)| &src[at..])
            .collect();
        assert!(!reads.is_empty());
        for read in reads {
            assert!(read.starts_with("instances[ii].model "), "{}", &read[..40]);
        }
        assert_eq!(INSTANCE_SIZE, 2 * MODEL_SIZE);
    }

    /// See-through items are drawn furthest first, by their spheres' middles; a tie keeps the
    /// batch order.
    #[test]
    fn see_through_items_are_drawn_back_to_front() {
        let eye = Vec3::new(0.0, 1.0, 0.0);
        let at = |x: f32, r: f32| Vec4::new(x, 1.0, 0.0, r);
        let items = [
            (at(2.0, 9.0), 0, false),
            (at(-8.0, 0.1), 1, false),
            (at(5.0, 1.0), 2, false),
            (at(-2.0, 0.5), 3, false),
        ];
        assert_eq!(back_to_front(eye, items.into_iter()), vec![1, 2, 0, 3]);
        assert!(back_to_front(eye, std::iter::empty()).is_empty());
        // Froth over the water, however far, after all of it.
        let frothed = [
            (at(0.5, 1.0), 0, false),
            (at(9.0, 0.5), 1, true),
            (at(-4.0, 9.0), 2, false),
            (at(1.0, 0.5), 3, true),
        ];
        assert_eq!(back_to_front(eye, frothed.into_iter()), vec![2, 0, 1, 3]);
    }

    #[test]
    fn a_material_matches_the_wgsl_layout() {
        // 4 vec4 + the plating's 3 vec4 + the see-through's 4 vec4 + the shading's 2 vec4 +
        // the livery's (pbr.wgsl's Material).
        assert_eq!(
            std::mem::size_of::<MaterialU>(),
            (13 + livery::LIVERY_VEC4S) * 16
        );
        assert_eq!(Plating::packed(None), [[0.0; 4]; 3]);
        let p = Plating {
            strake: 1.8,
            seam: 0.3,
            rows: 0.03,
            rivet: 0.02,
            length: 7.5,
            frame: 0.9,
            relief: 1.0,
            weather: 0.7,
            grime: Vec3::new(0.1, 0.2, 0.3),
            tide: 0.6,
        };
        assert_eq!(
            Plating::packed(Some(&p)),
            [
                [1.8, 0.3, 0.03, 0.02],
                [7.5, 0.9, 1.0, 0.7],
                [0.1, 0.2, 0.3, 0.6]
            ]
        );
    }

    #[test]
    fn ice_rides_in_platings_place_its_grain_negated() {
        let ice = Ice {
            grain: 0.05,
            relief: 1.0,
            blue: 0.8,
            glaze: 0.6,
            band: 1.0,
            wet: 0.5,
            through: 0.6,
            snow: 1.0,
            deep: Vec3::new(0.1, 0.2, 0.4),
            sparkle: 0.7,
        };
        assert_eq!(
            ice.packed(),
            [
                [-0.05, 1.0, 0.8, 0.6],
                [1.0, 0.5, 0.6, 1.0],
                [0.1, 0.2, 0.4, 0.7]
            ]
        );
        assert!(
            Ice { grain: 0.0, ..ice }.packed()[0][0] < 0.0,
            "never read as none"
        );
    }

    #[test]
    fn mips_reach_one_pixel() {
        let m = mip_chain(8, 4, &[200; 8 * 4 * 4], true);
        assert_eq!(m.len(), 4);
        assert_eq!((m[3].0, m[3].1), (1, 1));
        // A flat image stays the same colour at every level.
        assert!(m
            .iter()
            .all(|(_, _, d)| d.iter().all(|&v| (v as i32 - 200).abs() <= 1)));
    }

    #[test]
    fn an_instance_carries_its_layers_wetness_and_wire_beside_its_normal_matrix() {
        let model = Mat4::from_scale_rotation_translation(
            Vec3::new(1.0, 2.0, 0.5),
            glam::Quat::from_rotation_y(0.7),
            Vec3::new(3.0, -1.0, 4.0),
        );
        let wet = Wet {
            amount: 0.8,
            below: 0.6,
            sea: false,
        };
        let normal = Mat4::from_cols_array_2d(&instance_normal(&model, 6, wet, true));
        let n = Vec3::new(0.3, 0.9, -0.2).normalize();
        let want = model.inverse().transpose().transform_vector3(n);
        assert!(normal.transform_vector3(n).abs_diff_eq(want, 1e-5));
        assert_eq!(normal.w_axis, Vec4::new(0.8, 6.0, 0.6, 1.0));
        assert_eq!(normal.x_axis.w, 0.0, "not wet against the sea");
        // Wet against the sea: flagged in column 0's w, the normals turned as before.
        let sea = instance_normal(&model, 1, Wet::sea(1.0, 0.6), false);
        assert_eq!(sea[0][3], 1.0);
        assert_eq!((sea[3][0], sea[3][2]), (1.0, 0.6));
        let normal = Mat4::from_cols_array_2d(&sea);
        assert!(normal.transform_vector3(n).abs_diff_eq(want, 1e-5));
        let all = instance_normal(&model, 1, Wet::all(2.0), false);
        assert_eq!(all[3][3], 0.0, "no wire");
        assert_eq!(all[3][0], 1.0);
        assert!(all[3][2].is_finite() && all[3][2] > 1e29);
        assert_eq!(instance_normal(&model, 1, Wet::DRY, false)[3][0], 0.0);
    }
}
