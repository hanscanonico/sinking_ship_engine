//! Materials: what a surface is made of (PBR, plating, ice, baked wear, see-through or not, the
//! caller's extension) and how its uniform and its block carry it to the shaders.

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::{MaterialHandle, Renderer, Shading, TextureHandle};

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
    /// Opaque, or seen through (ADR 0028): drawn after the opaque scene, the sea and the sky,
    /// back to front. Opaque by default.
    pub surface: Surface,
    /// How its light is worked out (ADR 0039): standard GGX by default; skin, hair, cloth and
    /// eyes their own.
    pub shading: Shading,
    /// Its block for the renderer's material extension (ADR 0066), laid over its plating; cut or
    /// padded with zeros to the extension's size. None by default: no block, the hook skipped.
    pub extension: Option<Vec<[f32; 4]>>,
    /// Its wear, baked into a picture on its meshes' second UVs ([`Wear`]). None by default:
    /// no picture read, and it is drawn as it was before there was any.
    pub wear: Option<Wear>,
}

/// A material's wear, read from a picture baked for its meshes and laid on their second UVs
/// (`Vertex::uv1`, glTF's `TEXCOORD_1`; wear.wgsl). The picture holds linear data:
///
/// | channel | what it says of a point | none |
/// |---|---|---|
/// | R | how open it lies to the light round it (occlusion: 1 open, 0 shut) | 1 |
/// | G | how sharp a convex edge it is on (1 sharp), where paint chips and metal polishes | 0 |
/// | B | how deep in a hollow or a crevice it lies (1 the bottom), where grime gathers | 0 |
///
/// A mesh with no second UVs reads its top-left texel, which is to hold none of each. Read in
/// the lit pass and the prepass's roughness, on static and skinned meshes; not by glass or water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wear {
    /// The picture, sampled with its mips and clamped to its edges (it is an atlas).
    pub map: TextureHandle,
    /// How much of its occlusion is taken: 0 none, 1 all of it.
    pub occlusion: f32,
    /// How readily its edges wear: its G times this is broken up by a fine noise and worn
    /// through over a half. 0 never; 1 a sharp edge wholly, a soft one in chips; more, wider.
    pub wears: f32,
    /// What a worn edge shows in place of the material (linear RGB), and how metallic and
    /// how rough it is there.
    pub edge: Vec3,
    pub edge_metallic: f32,
    pub edge_roughness: f32,
    /// What its hollows are stained by: the base colour is multiplied toward it (linear RGB,
    /// white leaves it), and the roughness raised toward this where it is lower.
    pub grime: Vec3,
    pub grime_roughness: f32,
}

impl Wear {
    /// As the material's uniform carries it (material.wgsl's `Material.wear`): 1 for a map, the
    /// occlusion taken, how readily it wears, the edge's metallic; the edge's colour and
    /// roughness; the grime's. None is zeros: the flag that skips the picture.
    fn packed(wear: Option<&Wear>) -> [[f32; 4]; 3] {
        let unit = |v: f32| v.clamp(0.0, 1.0);
        match wear {
            None => [[0.0; 4]; 3],
            Some(w) => [
                [
                    1.0,
                    unit(w.occlusion),
                    w.wears.max(0.0),
                    unit(w.edge_metallic),
                ],
                w.edge.max(Vec3::ZERO).extend(unit(w.edge_roughness)).into(),
                w.grime
                    .clamp(Vec3::ZERO, Vec3::ONE)
                    .extend(unit(w.grime_roughness))
                    .into(),
            ],
        }
    }
}

/// A caller's extension of plated materials (ADR 0066, `RendererConfig::material_extension`).
/// The lit passes run its WGSL where plating is laid, for each material carrying a block
/// (`MaterialDesc::extension`); the renderer binds the block as `mat_ext` and reads none of it.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialExtension {
    /// Defines `fn material_extension(p: vec2<f32>, fw: vec2<f32>, hand: f32, upright: f32,
    /// own: f32, o: ptr<function, Plated>)` (material_extension.wgsl says what each is). It may
    /// `#import` the renderer's files (`common`, `material`, `plated`) and must not reuse a name.
    pub wgsl: String,
    /// How many vec4s a block holds, 1 to 4096.
    pub vec4s: usize,
}

/// The material extension's side of the renderer: a block's size (0 with no extension: blocks
/// are dropped) and the zeros bound for a material with none.
pub(crate) struct Blocks {
    vec4s: usize,
    none: wgpu::Buffer,
}

impl Blocks {
    pub(crate) fn new(device: &wgpu::Device, extension: Option<&MaterialExtension>) -> Blocks {
        let vec4s = extension.map_or(0, |e| e.vec4s);
        assert!(vec4s <= 4096, "a material extension's block over 64 KiB");
        assert!(
            extension.is_none() || vec4s > 0,
            "a material extension of no vec4s"
        );
        Blocks {
            vec4s,
            none: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("no material block"),
                contents: bytemuck::cast_slice(&vec![[0.0f32; 4]; vec4s.max(1)]),
                usage: wgpu::BufferUsages::UNIFORM,
            }),
        }
    }

    /// A material's block as bound: cut or padded to the extension's size; none without one.
    fn of(&self, m: &MaterialDesc) -> Option<Vec<[f32; 4]>> {
        let block = m.extension.as_ref().filter(|_| self.vec4s > 0)?;
        let mut out = vec![[0.0; 4]; self.vec4s];
        for (slot, v) in out.iter_mut().zip(block) {
            *slot = *v;
        }
        Some(out)
    }
}

/// Whether a material hides what is behind it (ADR 0028). A see-through one is drawn after the
/// opaque scene, the sea and the sky, back to front, depth tested and not written; it casts no
/// shadow, does not hold the sea off and stays out of room probes (opaque on a skinned mesh).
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
    /// A window's glass on a wall with no hole behind it (ADR 0034), drawn opaque: it mirrors
    /// the open air or, inside a ship, the room's probe, and shows the day beyond it where its
    /// [`Window::through`] is not zero.
    Window(Window),
}

/// A window's glass (ADR 0034). From inside a ship it shows what lies beyond it along the view
/// (the sky, the sea, or the green under it), its brightness kept as an eye adapted to a dim
/// room sees a window by day (`knee`, `keep`); what the glass mirrors is added over that.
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

/// Water seen from above (ADR 0028): the scene behind bent by its ripples and dimmed by what
/// the view crosses (Beer–Lambert), the light its body scatters, the room and sky mirrored, scum
/// where the scene meets its face. Its ripples run on the renderer's `clock`.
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

/// How a water's face moves (ADR 0055). Flowing water reads its flow at each corner: the
/// tangent's direction and, in its `w`, metres a second; its ripples are carried downstream by
/// a flow map, steeper and broken white where it is fast.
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

    /// As material.wgsl's `Material.see_*` reads it: water's absorb and kind (0 opaque, 1 glass,
    /// 2 water, 3 window), scatter and murk, refraction, ripple, length, contact, then its flow;
    /// a window's through and kind, then knee, keep, wave and haze.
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

/// Riveted steel plate laid over a material by its fragment stage (ADR 0026), with no texture.
/// Laid out in metres on the material's `uv` before its scale and offset: `u` along the plates,
/// `v` up across them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plating {
    /// A seam every `strake` up `v`, one at `seam`, a row of rivets `rows` either side of it.
    pub strake: f32,
    pub seam: f32,
    pub rows: f32,
    /// A rivet head's radius; rivets are pitched 4.5 radii apart.
    pub rivet: f32,
    /// Each strake's plates `length` long, their butts staggered; a column of rivets every
    /// `frame` along `u`, each plate dished between its frames and seams.
    pub length: f32,
    pub frame: f32,
    /// How much shape (rivets, dishing, the plates' lean) and weathering: 0 to about 1.
    pub relief: f32,
    pub weather: f32,
    /// The colour of the grime streaked down from the seams (linear).
    pub grime: Vec3,
    /// A scum band so many metres either side of `v = 0` (her boot line).
    pub tide: f32,
}

impl Plating {
    /// As the material's uniform carries it (material.wgsl's `Material.plate`): none is zeros.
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

/// An iceberg's ice laid over a material's base colour (ADR 0031, 0049, ice.wgsl). Its mesh lays
/// it out in metres on `uv` and carries each corner's curve in its tangent's w (2 plus −1 deep
/// in a crease to 1 a sharp edge); it has no normal map. Strengths 0 to about 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ice {
    /// The snow's bumps, metres across, and how far they lean its normal.
    pub grain: f32,
    pub relief: f32,
    /// Creases shaded toward `deep`; bare ice on steep faces glossy and blue-cyan.
    pub blue: f32,
    pub glaze: f32,
    /// Wet up to `band` metres over the sea, darker and bluer by `wet`.
    pub band: f32,
    pub wet: f32,
    /// Light come through it (its path read off the sun's shadow map), and how much of what
    /// faces up is snow.
    pub through: f32,
    pub snow: f32,
    /// Linear colour.
    pub deep: Vec3,
    /// Flakes that sparkle in the sun.
    pub sparkle: f32,
}

impl Ice {
    /// As the material's uniform carries it, in plating's place (material.wgsl's `Material.plate`):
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
            extension: None,
            wear: None,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct MaterialU {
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
    /// x 1 where it carries a block for the material extension (ADR 0066).
    extension: [f32; 4],
    /// `Wear::packed`.
    wear: [[f32; 4]; 3],
}

impl MaterialU {
    /// A material's uniform as material.wgsl's `Material` reads it, `block` whether it carries
    /// one for the material extension.
    fn of(m: &MaterialDesc, block: bool) -> MaterialU {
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
            extension: [if block { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            wear: Wear::packed(m.wear.as_ref()),
        }
    }
}

pub(crate) struct GpuMaterial {
    pub(crate) bind_group: wgpu::BindGroup,
    /// Its uniform (`MaterialU`), written again by `update_material`.
    uniform: wgpu::Buffer,
    /// Its block for the material extension, if it carries one (ADR 0066).
    block: Option<wgpu::Buffer>,
    pub(crate) casts_shadow: bool,
    /// What it was made from, for a copy made with a change (`material_desc`).
    pub(crate) desc: MaterialDesc,
}

impl Renderer {
    pub fn add_material(&mut self, m: &MaterialDesc) -> MaterialHandle {
        let block = self.blocks.of(m);
        let u = MaterialU::of(m, block.is_some());
        let buf = self
            .ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material"),
                contents: bytemuck::bytes_of(&u),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let block = block.map(|b| self.block_buffer(&b));
        let bind_group = self.material_group(&buf, block.as_ref(), m);
        MaterialHandle::of(self.tables.materials.insert(GpuMaterial {
            bind_group,
            uniform: buf,
            block,
            casts_shadow: m.casts_shadow,
            desc: m.clone(),
        }))
    }

    /// A material extension's block's buffer.
    fn block_buffer(&self, block: &[[f32; 4]]) -> wgpu::Buffer {
        self.ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material block"),
                contents: bytemuck::cast_slice(block),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
    }

    /// A material's bind group: its uniform, `m`'s textures (or the defaults), its block (or
    /// the renderer's zeros), its wear's picture (or the renderer's texel of none).
    fn material_group(
        &self,
        uniform: &wgpu::Buffer,
        block: Option<&wgpu::Buffer>,
        m: &MaterialDesc,
    ) -> wgpu::BindGroup {
        let tex = |h: Option<TextureHandle>, d: TextureHandle| {
            &self
                .tables
                .textures
                .get(h.unwrap_or(d).key())
                .expect("a material's texture removed")
                .view
        };
        self.ctx
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("material"),
                layout: &self.layouts.material,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(tex(
                            m.base_color_tex,
                            self.tables.default_white,
                        )),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(tex(
                            m.normal_tex,
                            self.tables.default_normal,
                        )),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(tex(
                            m.orm_tex,
                            self.tables.default_white,
                        )),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::Sampler(&self.material_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: block.unwrap_or(&self.blocks.none).as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::TextureView(tex(
                            m.wear.map(|w| w.map),
                            self.tables.default_wear,
                        )),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::Sampler(&self.wear_sampler),
                    },
                ],
            })
    }

    /// What a material was made from, its textures included: a game makes a copy with a
    /// change (a figure's clothes in a seat's colour) by adding the changed description.
    pub fn material_desc(&self, material: MaterialHandle) -> &MaterialDesc {
        &self.material_gpu(material).desc
    }

    /// A material's values made again from a description (a block's lights lit as night comes
    /// on), its extension's block and its wear with them: its three textures and whether it
    /// casts a shadow stay as made. Panics for one removed.
    pub fn update_material(&mut self, material: MaterialHandle, m: &MaterialDesc) {
        let block = self.blocks.of(m);
        let u = MaterialU::of(m, block.is_some());
        let gpu = self.material_gpu(material);
        let desc = MaterialDesc {
            base_color_tex: gpu.desc.base_color_tex,
            normal_tex: gpu.desc.normal_tex,
            orm_tex: gpu.desc.orm_tex,
            casts_shadow: gpu.desc.casts_shadow,
            ..m.clone()
        };
        let queue = &self.ctx.queue;
        queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&u));
        // A block given or taken away: a buffer made or dropped.
        let reblock = match (&block, &gpu.block) {
            (Some(b), Some(buf)) => {
                queue.write_buffer(buf, 0, bytemuck::cast_slice(b));
                None
            }
            (None, None) => None,
            (b, _) => Some(b.as_ref().map(|b| self.block_buffer(b))),
        };
        // The group made again for that, or for another wear picture (given, taken, changed).
        let picture = |d: &MaterialDesc| d.wear.map(|w| w.map);
        let regroup = (reblock.is_some() || picture(&desc) != picture(&gpu.desc)).then(|| {
            let block = reblock.as_ref().map_or(gpu.block.as_ref(), Option::as_ref);
            self.material_group(&gpu.uniform, block, &desc)
        });
        let gpu = self
            .tables
            .materials
            .get_mut(material.key())
            .expect("update_material: a material removed");
        if let Some(group) = regroup {
            gpu.bind_group = group;
        }
        if let Some(block) = reblock {
            gpu.block = block;
        }
        gpu.desc = desc;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A material's uniform as material.wgsl lays out its `Material` (naga's layout, the module put
    /// together as the renderer does) and as `add_material` writes it: the same size, every
    /// member at the same offset.
    #[test]
    fn a_materials_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = crate::wgsl::source("clear");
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
            ("extension", offset_of!(MaterialU, extension)),
            ("wear", offset_of!(MaterialU, wear)),
            ("wear_edge", offset_of!(MaterialU, wear) + 16),
            ("wear_grime", offset_of!(MaterialU, wear) + 32),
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

    #[test]
    fn a_material_matches_the_wgsl_layout() {
        // 4 vec4 + the plating's 3 vec4 + the see-through's 4 vec4 + the shading's 2 vec4 +
        // the extension's flag + the wear's 3 vec4 (material.wgsl's Material); its block apart.
        assert_eq!(std::mem::size_of::<MaterialU>(), 17 * 16);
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

    /// A material with no wear carries zeros for it, its flag among them, and the rest of its
    /// uniform is what it is with one: the picture is skipped and nothing else is told of it.
    #[test]
    fn a_material_without_wear_is_flagged_as_none() {
        let bytes = |u: &MaterialU| bytemuck::bytes_of(u).to_vec();
        let wear = std::mem::offset_of!(MaterialU, wear);
        let plain = MaterialDesc {
            base_color: Vec4::new(0.5, 0.4, 0.3, 1.0),
            roughness: 0.35,
            extension: Some(vec![[1.0; 4]]),
            ..Default::default()
        };
        for block in [false, true] {
            let none = MaterialU::of(&plain, block);
            assert_eq!(none.wear, [[0.0; 4]; 3]);
            assert_eq!(none.extension, [f32::from(u8::from(block)), 0.0, 0.0, 0.0]);
            let worn = MaterialU::of(
                &MaterialDesc {
                    wear: Some(Wear {
                        map: TextureHandle::placeholder(3),
                        occlusion: 0.8,
                        wears: 1.5,
                        edge: Vec3::new(0.3, 0.29, 0.28),
                        edge_metallic: 0.9,
                        edge_roughness: 0.35,
                        grime: Vec3::new(0.55, 0.48, 1.4),
                        grime_roughness: 0.9,
                    }),
                    ..plain.clone()
                },
                block,
            );
            assert_eq!(
                worn.wear,
                [
                    [1.0, 0.8, 1.5, 0.9],
                    [0.3, 0.29, 0.28, 0.35],
                    [0.55, 0.48, 1.0, 0.9]
                ],
                "the flag, then its values, a stain kept to white at the most"
            );
            assert_eq!(bytes(&none)[..wear], bytes(&worn)[..wear]);
        }
        // The flag the shaders skip the picture by is the wear's first number.
        let wgsl = include_str!("shaders/pbr.wgsl");
        assert_eq!(wgsl.matches("if (mat.wear.x > 0.0) {").count(), 2);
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
}
