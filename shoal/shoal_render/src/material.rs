use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::{MaterialHandle, Renderer, Shading, TextureHandle};

/// PBR metallic-roughness, as glTF defines it.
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
    /// ADR 0026.
    pub plating: Option<Plating>,
    /// ADR 0162; over plating where both are.
    pub planking: Option<Planking>,
    /// ADR 0031; over plating where both are.
    pub ice: Option<Ice>,
    pub surface: Surface,
    /// ADR 0039: standard GGX by default; skin, hair, cloth and eyes their own.
    pub shading: Shading,
    /// ADR 0066: cut or padded with zeros to the extension's size; none skips the hook.
    pub extension: Option<Vec<[f32; 4]>>,
    pub wear: Option<Wear>,
}

impl MaterialDesc {
    /// Read on its meshes' second UVs: its wear's, or how what is worn is folded.
    fn second_picture(&self) -> Option<TextureHandle> {
        self.wear.map(|w| w.map).or_else(|| self.shading.picture())
    }
}

/// Baked for its meshes, read on their second UVs (glTF's `TEXCOORD_1`; wear.wgsl), linear:
///
/// | channel | what it says of a point | none |
/// |---|---|---|
/// | R | how open it lies to the light round it (occlusion: 1 open, 0 shut) | 1 |
/// | G | how sharp a convex edge it is on (1 sharp), where paint chips and metal polishes | 0 |
/// | B | how deep in a hollow or a crevice it lies (1 the bottom), where grime gathers | 0 |
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wear {
    /// Mipped and clamped (an atlas); its top-left texel holds none, for meshes without uv1.
    pub map: TextureHandle,
    /// 0 none, 1 all of it.
    pub occlusion: f32,
    /// G times this, broken by a fine noise, worn through over a half; 0 never, more wider.
    pub wears: f32,
    /// Linear RGB, shown where an edge is worn.
    pub edge: Vec3,
    pub edge_metallic: f32,
    pub edge_roughness: f32,
    /// Linear RGB the hollows' base colour is multiplied toward (white leaves it).
    pub grime: Vec3,
    pub grime_roughness: f32,
}

impl Wear {
    /// material.wgsl's `Material.wear`; none is zeros, the flag that skips the picture.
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

/// ADR 0066: its WGSL runs where plating is laid; the renderer binds a block as `mat_ext`.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialExtension {
    /// Defines `fn material_extension` (material_extension.wgsl); may `#import`, reuses no name.
    pub wgsl: String,
    /// 1 to 4096.
    pub vec4s: usize,
}

/// `vec4s` 0 with no extension (blocks dropped); `none` the zeros bound for a material without.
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

    fn of(&self, m: &MaterialDesc) -> Option<Vec<[f32; 4]>> {
        let block = m.extension.as_ref().filter(|_| self.vec4s > 0)?;
        let mut out = vec![[0.0; 4]; self.vec4s];
        for (slot, v) in out.iter_mut().zip(block) {
            *slot = *v;
        }
        Some(out)
    }
}

/// See-through: depth tested not written, casts no shadow; opaque on a skinned mesh (ADR 0028).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Surface {
    #[default]
    Opaque,
    /// Its mirror is added over its body's cover, not scaled by it; seen from both faces.
    Glass,
    /// `emissive` is added (light from under it); its back faces are not drawn.
    Water(Water),
    /// On a wall with no hole behind it (ADR 0034), drawn opaque.
    Window(Window),
}

/// Shows the view beyond as an eye adapted to a dim room sees a window by day (ADR 0034).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Linear rgb; zero for a pane with the dark behind it, which only mirrors.
    pub through: Vec3,
    /// Pre-exposed luminance kept as it is (1 white); 0 keeps it all.
    pub knee: f32,
    /// Share of each stop over `knee` kept.
    pub keep: f32,
    /// Radians the old glass's waviness turns the view.
    pub wave: f32,
    /// Share of the day's light on its outer face its salt and grime scatter into the view.
    pub haze: f32,
}

impl Window {
    /// Old ship's glass, seen from a lamp-lit room.
    pub const CLEAR: Window = Window {
        through: Vec3::new(0.8, 0.84, 0.82),
        knee: 0.5,
        keep: 0.3,
        wave: 0.006,
        haze: 0.03,
    };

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

/// Beer–Lambert under ripples that run on the renderer's `clock` (ADR 0028).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// Extinction per metre, linear rgb.
    pub absorb: Vec3,
    /// Share of the light sent back where deep, linear rgb: its colour over a dark floor.
    pub scatter: Vec3,
    /// 0 none, 1 water's (index of refraction 1.333).
    pub refraction: f32,
    /// Steepest slope of the ripples' sum; each is 0.62 the last's length.
    pub ripple: f32,
    /// The longest ripple's, metres.
    pub ripple_length: f32,
    /// Metres: how near its face the scene lies for its edge's scum.
    pub contact: f32,
    /// Metres of blur per metre of water crossed.
    pub murk: f32,
    pub flow: Flow,
}

/// Flowing water reads each corner's tangent: direction, and metres a second in w (ADR 0055).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Flow {
    /// Ripples every way on the world's level; tangents not read.
    #[default]
    Still,
    /// Whitewater covers about half of it at `foam` m/s.
    Body { foam: f32 },
    /// A pour `thick` metres thick, ragged at uv x 0 and 1.
    Sheet { thick: f32, foam: f32 },
    /// A splash's sheet, torn under `tears` m: tangent w its water (m), uv its lean, uv1 its grain.
    Thrown { tears: f32 },
    /// Whitewater alone, blended over; faded short of 0.5 from its uv's middle if `round`.
    Froth { round: bool },
    /// A `Body` whose corners' uv say how much foam lies on it and how choppy it is, 0 to 1.
    Field,
    /// Simulated whole, `grows` times a room's: corners as a `Field`'s, uv1 its hollow and its fade.
    Torrent {
        grows: f32,
        /// The slope of the ripples on it where it lies calm.
        stirs: f32,
        /// How far its froth gathers and parts, 0 to 1: not at all, it lies as evenly as it was made.
        parts: f32,
    },
}

impl Flow {
    /// Drawn after all that is lower, however far: a level's face paints out what falls before it.
    pub(crate) fn over(&self) -> u8 {
        match self {
            Flow::Sheet { .. } => 1,
            Flow::Froth { .. } => 2,
            _ => 0,
        }
    }

    /// clear.wgsl's `see_flow`: kind (0 to 5), foam or grows, thick, tears or stirs, a flag or parts.
    fn packed(&self) -> [f32; 4] {
        match *self {
            Flow::Still => [0.0; 4],
            Flow::Body { foam } => [1.0, foam.max(0.0), 0.0, 0.0],
            Flow::Sheet { thick, foam } => [2.0, foam.max(0.0), thick.max(1e-3), 0.0],
            Flow::Thrown { tears } => [2.0, 0.0, tears.max(1e-5), 1.0],
            Flow::Froth { round } => [3.0, 0.0, 0.0, if round { 1.0 } else { 0.0 }],
            Flow::Field => [4.0, 0.0, 0.0, 0.0],
            Flow::Torrent {
                grows,
                stirs,
                parts,
            } => [5.0, grows.max(1.0), stirs.max(0.0), parts.clamp(0.0, 1.0)],
        }
    }
}

impl Water {
    /// North-Atlantic water in her holds: a floor under a metre still seen, stairs lost below 3.
    pub const MURKY: Water = Water {
        absorb: Vec3::new(0.62, 0.36, 0.38),
        scatter: Vec3::new(0.026, 0.062, 0.058),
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
    /// Drawn in the transparent pass (a window is drawn opaque).
    pub fn see_through(&self) -> bool {
        matches!(self, Surface::Glass | Surface::Water(_))
    }

    /// material.wgsl's `Material.see_*`; the kind (0 opaque, 1 glass, 2 water, 3 window) in [0].w.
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

/// Riveted steel, no texture (ADR 0026): metres on `uv` before scale and offset, `u` along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plating {
    /// A seam every `strake` up `v`, one at `seam`, a row of rivets `rows` either side of it.
    pub strake: f32,
    pub seam: f32,
    pub rows: f32,
    /// Head radius; rivets are pitched 4.5 radii apart.
    pub rivet: f32,
    /// Plates `length` long, butts staggered; rivet columns every `frame`, dished between.
    pub length: f32,
    pub frame: f32,
    /// 0 to about 1, as is `weather`.
    pub relief: f32,
    pub weather: f32,
    /// Linear, streaked down from the seams.
    pub grime: Vec3,
    /// Metres of scum band either side of `v = 0` (her boot line).
    pub tide: f32,
}

impl Plating {
    /// material.wgsl's `Material.plate`; none is zeros.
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

/// Laid planks, each its own tone over a tiled picture of them: metres on `uv`, `u` along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planking {
    /// A plank every `wide` up `v`, one's edge at 0, as the picture has them.
    pub wide: f32,
    /// Each `long`, butts staggered from row to row.
    pub long: f32,
    /// 0 to about 1: how far plank differs from plank, and how much is worn and stained.
    pub varied: f32,
    pub weather: f32,
    /// Linear, what sun and salt turn it toward.
    pub silver: Vec3,
}

impl Planking {
    /// In plating's place, its rivet the length negated, which no plating's is.
    fn packed(&self) -> [[f32; 4]; 3] {
        [
            [self.wide.max(1e-3), 0.0, 0.0, -self.long.max(1e-2)],
            [0.0, 0.0, self.varied, self.weather],
            self.silver.extend(0.0).into(),
        ]
    }
}

/// ADR 0031/0049: metres on `uv`, curve in tangent w (2 + -1 crease..1 edge), no normal map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ice {
    /// Metres across the snow's bumps; `relief` how far they lean its normal.
    pub grain: f32,
    pub relief: f32,
    /// Creases toward `deep`; `glaze` steep bare ice glossy and blue-cyan.
    pub blue: f32,
    pub glaze: f32,
    /// Wet up to `band` metres over the sea, darker and bluer by `wet`.
    pub band: f32,
    pub wet: f32,
    /// Light through it, its path read off the sun's shadow map.
    pub through: f32,
    pub snow: f32,
    /// Linear colour.
    pub deep: Vec3,
    pub sparkle: f32,
}

impl Ice {
    /// Metres `uv1` x tells apart, from half of them on: a corner's along the way it is laid from.
    pub const ACROSS: f32 = 128.0;
    /// Over the curve in tangent w, times which way round the other side's picture has it (ice.wgsl).
    pub const SIDES: f32 = 8.0;

    /// In plating's place, its grain negated, which no plating's strake is.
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
            planking: None,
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
    plate: [[f32; 4]; 3],
    see: [[f32; 4]; 4],
    shading: [[f32; 4]; 3],
    /// x 1 where it carries a block for the material extension (ADR 0066).
    extension: [f32; 4],
    wear: [[f32; 4]; 3],
}

impl MaterialU {
    /// As material.wgsl's `Material` reads it.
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
                .map(Ice::packed)
                .or_else(|| m.planking.as_ref().map(Planking::packed))
                .unwrap_or_else(|| Plating::packed(m.plating.as_ref())),
            see: m.surface.packed(),
            shading: m.shading.packed(),
            extension: [if block { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            wear: Wear::packed(m.wear.as_ref()),
        }
    }
}

pub(crate) struct GpuMaterial {
    pub(crate) bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    block: Option<wgpu::Buffer>,
    pub(crate) casts_shadow: bool,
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

    fn block_buffer(&self, block: &[[f32; 4]]) -> wgpu::Buffer {
        self.ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material block"),
                contents: bytemuck::cast_slice(block),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
    }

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
                            m.second_picture(),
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

    /// For a copy with a change (a figure's clothes in a seat's colour), added as a new one.
    pub fn material_desc(&self, material: MaterialHandle) -> &MaterialDesc {
        &self.material_gpu(material).desc
    }

    /// Its three textures and whether it casts a shadow stay as made; panics for one removed.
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
        // The group made again for that, or for another picture on its second UVs.
        let anew = reblock.is_some() || desc.second_picture() != gpu.desc.second_picture();
        let regroup = anew.then(|| {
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

    #[test]
    fn a_corner_of_ice_is_told_as_its_shader_reads_it() {
        let src = crate::wgsl::source("pbr");
        for (name, value) in [("ACROSS", Ice::ACROSS), ("SIDES", Ice::SIDES)] {
            let told = format!("const ICE_{name}: f32 = {value:?};");
            assert!(src.contains(&told), "{told}");
        }
    }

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
            ("shading_extra", offset_of!(MaterialU, shading) + 32),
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

    /// Opaque is all zeros: no change to what pbr reads.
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
        assert_eq!(Flow::Thrown { tears: 0.01 }.packed(), [2.0, 0.0, 0.01, 1.0]);
        let torrent = Flow::Torrent {
            grows: 0.2,
            stirs: 0.1,
            parts: 0.7,
        };
        assert_eq!(
            torrent.packed(),
            [5.0, 1.0, 0.1, 0.7],
            "a torrent is never finer than a room's"
        );
        let wgsl = include_str!("shaders/clear.wgsl");
        assert!(wgsl.contains("const SEE_WATER: f32 = 2.0;"));
        assert!(Surface::Water(Water::MURKY).see_through() && Surface::Glass.see_through());
        assert!(!Surface::default().see_through());
    }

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
        // 4 + plating 3 + see-through 4 + shading 3 + extension 1 + wear 3; its block apart.
        assert_eq!(std::mem::size_of::<MaterialU>(), 18 * 16);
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
    fn planking_rides_in_platings_place_its_length_negated() {
        let planks = Planking {
            wide: 0.1,
            long: 5.0,
            varied: 0.6,
            weather: 0.5,
            silver: Vec3::new(0.3, 0.2, 0.1),
        };
        assert_eq!(
            planks.packed(),
            [
                [0.1, 0.0, 0.0, -5.0],
                [0.0, 0.0, 0.6, 0.5],
                [0.3, 0.2, 0.1, 0.0]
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
}
