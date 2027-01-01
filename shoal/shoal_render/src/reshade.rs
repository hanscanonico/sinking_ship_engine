//! One moment drawn by other shader files than the built-in ones, in the same run (ADR 0648).

use std::mem::swap;

use crate::pipelines::{Beside, Pipelines};
use crate::wgsl::ShaderFiles;
use crate::{skinned, sprites, under, Camera, DrawItem, Lighting, Renderer};

/// The modules a set makes anew; whatever else is drawn or stepped stays as built.
const REMADE: [&str; 11] = [
    "pbr",
    "clear",
    "sky",
    "shadow",
    "tile_clear",
    "ocean",
    "under",
    "under_sea",
    "sprites",
    "skin_pbr",
    "skin_shadow",
];

pub struct ShaderSet {
    pipelines: Pipelines,
    ocean: wgpu::RenderPipeline,
    under: under::Passes,
    sprites: sprites::Passes,
    skin: skinned::Passes,
    /// Modules its files change that it does not make: seen in a build alone.
    pub left_as_built: Vec<&'static str>,
}

impl Renderer {
    /// `files` checked first by `broken_shaders_with`: a bad import panics here.
    pub fn shader_set(&self, files: ShaderFiles) -> ShaderSet {
        let sources = self.sources.with(files);
        let (device, frame) = (&self.ctx.device, &self.layouts.frame);
        let groups = skinned::Groups {
            layouts: &self.layouts,
            lamp_face: &self.lights_gpu.face_layout,
        };
        let mut left_as_built = self.sources.changed_in(&sources);
        left_as_built.retain(|name| !REMADE.contains(name));
        ShaderSet {
            pipelines: Pipelines::new(device, &self.layouts, &sources, Beside::of(&self.ctx)),
            ocean: self.ocean_gpu.pipeline_from(device, frame, &sources),
            under: self.under_gpu.passes_from(device, frame, &sources),
            sprites: self.sprites_gpu.passes_from(device, frame, &sources),
            skin: self.skin.passes_from(device, groups, &sources),
            left_as_built,
        }
    }

    /// As `capture`, by `set`'s shaders; the exposure is left where the moment found it.
    pub fn capture_by(
        &mut self,
        set: &mut ShaderSet,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
    ) -> (u32, u32, Vec<u8>) {
        let snap = self.exposure_gpu.snap;
        let met = self.exposure_gpu.kept(&self.ctx.device, &self.ctx.queue);
        self.swap_shaders(set);
        let (w, h, px, _) = self.capture(items, cam, light);
        self.swap_shaders(set);
        self.exposure_gpu
            .put_back(&self.ctx.device, &self.ctx.queue, &met);
        self.exposure_gpu.snap = snap;
        (w, h, px)
    }

    fn swap_shaders(&mut self, set: &mut ShaderSet) {
        swap(&mut self.pipelines, &mut set.pipelines);
        swap(&mut self.ocean_gpu.pipeline, &mut set.ocean);
        swap(&mut self.under_gpu.passes, &mut set.under);
        swap(&mut self.sprites_gpu.passes, &mut set.sprites);
        swap(&mut self.skin.passes, &mut set.skin);
    }
}
