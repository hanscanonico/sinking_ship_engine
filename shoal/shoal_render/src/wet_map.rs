//! What indoor water has wet: frame bindings 16 and 29, `wet_map.wgsl` (ADR 0159).

use crate::texture::{self, layered};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

/// Texels of a layer along x and across z, and how many layers are held.
pub const WET_WIDE: usize = 224;
pub const WET_HIGH: usize = 128;
pub const WET_LAYERS: usize = 4;

/// Metres a layer ends under its `top`, where the next floor lies: rounding would say whose it is.
const SHORT_OF_TOP: f32 = 0.03;

/// A floor and the walls on it up to `top`, in the map's own space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WetLayer {
    /// x and z of its first texel's corner.
    pub low: Vec2,
    pub floor: f32,
    pub top: f32,
}

/// Two bytes a texel, `WET_WIDE` x `WET_HIGH` a layer: the height wet to, then how wet (1 soaked).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WetMap {
    /// The world to the map's space: y up, its floors flat.
    pub to_local: Mat4,
    /// Metres a texel.
    pub texel: f32,
    /// The height byte runs from `under` below a layer's floor over `range` metres.
    pub under: f32,
    pub range: f32,
    pub layers: Vec<WetLayer>,
    pub texels: Vec<u8>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WetMapU {
    to_local: [[f32; 4]; 4],
    /// x how many layers, y 1 / a texel (m), z under, w range.
    scale: [f32; 4],
    /// x and z of its low corner, its floor, its top.
    layers: [[f32; 4]; WET_LAYERS],
}

/// Where something touched the water, its rings running out: world space, seconds since, 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterRing {
    pub at: Vec3,
    pub age: f32,
    pub strength: f32,
}

pub const WATER_RINGS: usize = 24;
/// Past the map itself in its uniform: written on its own.
const RINGS_AT: u64 = std::mem::size_of::<WetMapU>() as u64;
const RINGS_SIZE: u64 = (WATER_RINGS * 32) as u64;
const WATER_BODIES: usize = 8;
const BODIES_AT: u64 = RINGS_AT + RINGS_SIZE;
const BODIES_SIZE: u64 = (WATER_BODIES * 16) as u64;

fn stood(feet: &[Vec3]) -> [[f32; 4]; WATER_BODIES] {
    let mut out = [[0.0; 4]; WATER_BODIES];
    for (slot, feet) in out.iter_mut().zip(feet) {
        *slot = feet.extend(1.0).into();
    }
    out
}

fn packed(rings: &[WaterRing]) -> [[f32; 4]; WATER_RINGS * 2] {
    let mut out = [[0.0; 4]; WATER_RINGS * 2];
    for (slot, ring) in out.as_chunks_mut::<2>().0.iter_mut().zip(rings) {
        slot[0] = [ring.at.x, ring.at.y, ring.at.z, ring.age];
        slot[1] = [ring.strength, 0.0, 0.0, 0.0];
    }
    out
}

fn uniform(map: Option<&WetMap>) -> WetMapU {
    let mut u = WetMapU::zeroed();
    let Some(map) = map.filter(|map| map.texel > 0.0) else {
        return u;
    };
    let held = map.layers.len().min(WET_LAYERS);
    u.to_local = map.to_local.to_cols_array_2d();
    u.scale = [held as f32, 1.0 / map.texel, map.under, map.range];
    for (slot, layer) in u.layers.iter_mut().zip(&map.layers) {
        *slot = [
            layer.low.x,
            layer.low.y,
            layer.floor,
            layer.top - SHORT_OF_TOP,
        ];
    }
    u
}

pub(crate) struct WetMapGpu {
    pub uniform: wgpu::Buffer,
    pub view: wgpu::TextureView,
    texture: wgpu::Texture,
}

impl WetMapGpu {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = texture::made(
            device,
            "wet map",
            layered(WET_WIDE as u32, WET_HIGH as u32, WET_LAYERS as u32),
            1,
            wgpu::TextureFormat::Rg8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        Self {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("wet map"),
                size: BODIES_AT + BODIES_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            view,
            texture,
        }
    }

    pub fn write(&self, queue: &wgpu::Queue, map: Option<&WetMap>) {
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform(map)));
    }

    pub fn write_rings(&self, queue: &wgpu::Queue, rings: &[WaterRing]) {
        let packed = packed(rings);
        queue.write_buffer(&self.uniform, RINGS_AT, bytemuck::cast_slice(&packed));
    }

    pub fn write_bodies(&self, queue: &wgpu::Queue, feet: &[Vec3]) {
        queue.write_buffer(&self.uniform, BODIES_AT, bytemuck::cast_slice(&stood(feet)));
    }

    pub fn write_texels(&self, queue: &wgpu::Queue, map: &WetMap) {
        let whole = WET_WIDE * WET_HIGH * 2;
        let layers = (map.texels.len() / whole).min(WET_LAYERS);
        if layers == 0 {
            return;
        }
        queue.write_texture(
            self.texture.as_image_copy(),
            &map.texels[..layers * whole],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WET_WIDE as u32 * 2),
                rows_per_image: Some(WET_HIGH as u32),
            },
            wgpu::Extent3d {
                width: WET_WIDE as u32,
                height: WET_HIGH as u32,
                depth_or_array_layers: layers as u32,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_past_the_last_are_left_out_and_the_rest_are_still() {
        let ring = WaterRing {
            at: Vec3::new(1.0, 2.0, 3.0),
            age: 0.5,
            strength: 0.7,
        };
        let full = packed(&[ring; WATER_RINGS + 3]);
        assert_eq!(full[WATER_RINGS * 2 - 2], [1.0, 2.0, 3.0, 0.5]);
        assert_eq!(packed(&[ring])[3], [0.0; 4]);
    }

    #[test]
    fn bodies_past_the_last_are_left_out_and_the_rest_are_none() {
        let feet = Vec3::new(1.0, 2.0, 3.0);
        let full = stood(&[feet; WATER_BODIES + 3]);
        assert_eq!(full[WATER_BODIES - 1], [1.0, 2.0, 3.0, 1.0]);
        assert_eq!(stood(&[feet])[1], [0.0; 4]);
    }

    #[test]
    fn a_map_is_packed_and_its_layers_capped() {
        let layer = WetLayer {
            low: Vec2::new(3.0, -4.0),
            floor: 1.0,
            top: 3.5,
        };
        let map = WetMap {
            texel: 0.25,
            under: 1.0,
            range: 5.0,
            layers: vec![layer; WET_LAYERS + 2],
            ..Default::default()
        };
        let u = uniform(Some(&map));
        assert_eq!(u.scale, [WET_LAYERS as f32, 4.0, 1.0, 5.0]);
        assert_eq!(
            u.layers[WET_LAYERS - 1],
            [3.0, -4.0, 1.0, 3.5 - SHORT_OF_TOP]
        );
        assert_eq!(uniform(None).scale[0], 0.0, "none is dry");
    }

    #[test]
    fn a_floor_is_never_taken_for_the_top_of_the_room_under_it() {
        let under = WetLayer {
            floor: -8.5625,
            top: -5.9375,
            ..Default::default()
        };
        for step in 0..4000 {
            let sinks = step as f32 * 1e-4;
            let pose = Mat4::from_translation(Vec3::new(0.0, 1.0 - sinks, 0.0))
                * Mat4::from_rotation_z(0.0145 + sinks * 0.1);
            let map = WetMap {
                to_local: pose.inverse(),
                texel: 0.25,
                layers: vec![under],
                ..Default::default()
            };
            let u = uniform(Some(&map));
            // As `soaked_at` reads it.
            let seen = pose.transform_point3(Vec3::new(-3.0, under.top, -4.0));
            let y = Mat4::from_cols_array_2d(&u.to_local)
                .transform_point3(seen)
                .y;
            assert!(y >= u.layers[0][3], "wet from under at step {step}: {y}");
        }
    }

    #[test]
    fn the_uniform_and_sizes_match_the_wgsl() {
        let src = crate::wgsl::source("wet_map");
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("wet map: {}", e.emit_to_string(&src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("WetMap"))
            .expect("struct WetMap");
        let size = ty.inner.size(module.to_ctx()) as usize;
        assert_eq!(size, (BODIES_AT + BODIES_SIZE) as usize);
        for line in [
            format!("const WET_LAYERS: u32 = {WET_LAYERS}u;"),
            format!("const WATER_BODIES: u32 = {WATER_BODIES}u;"),
            format!("= vec2<f32>({WET_WIDE}.0, {WET_HIGH}.0);"),
        ] {
            assert!(src.contains(&line), "{line}");
        }
    }
}
