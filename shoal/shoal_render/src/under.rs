//! The view with the eye in water: a pass over the HDR target, in her (ADR 0161) or at sea (0615).

use crate::bind;
use crate::raster::{self, Raster};
use crate::targets::Targets;
use crate::wgsl::Sources;
use crate::HDR_FORMAT;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

/// Metres over the face from which the near plane's corners are clear of it.
pub const CLEAR_OF_FACE: f32 = 0.25;

/// The water the eye is in, or just over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Immersion {
    /// The world height of its face over the eye; the open sea's mean level.
    pub face: f32,
    /// How its face leans along x and z; none for the sea, whose waves drawn are read at the eye.
    pub lean: Option<Vec2>,
    /// Lost a metre, and sent back, linear: of her water inside, as the sea has its own.
    pub absorb: Vec3,
    pub scatter: Vec3,
    /// 0 to 1, her water inside only: how full of silt it hangs, and how little it stirs the view.
    pub silt: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct UnderU {
    inv_view_proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    absorb: [f32; 4],
    scatter: [f32; 4],
    waves: [f32; 4],
}

/// What the open sea is drawn from, seen from in it.
#[derive(Clone)]
pub(crate) struct SeaFace {
    /// Its cascades' slopes.
    pub leans: wgpu::TextureView,
    pub lace: wgpu::TextureView,
    pub froth: wgpu::TextureView,
}

pub(crate) struct UnderGpu {
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    pub passes: Passes,
    group: wgpu::BindGroup,
    sea: SeaFace,
}

pub(crate) struct Passes {
    in_her: wgpu::RenderPipeline,
    at_sea: wgpu::RenderPipeline,
}

impl Passes {
    fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        layout: &wgpu::BindGroupLayout,
        sources: &Sources,
    ) -> Passes {
        let pl = bind::pipeline_layout(device, "under", &[frame_layout, layout]);
        let pipeline = |name: &str| {
            let module = crate::shader_module::shader_of(device, name, name, sources);
            Raster {
                label: name,
                layout: Some(&pl),
                module: &module,
                vertex: "vs",
                corners: &[],
                cull: None,
                depth: None,
                fragment: Some(("fs", &[Some(HDR_FORMAT.into())])),
            }
            .made(device)
        };
        Passes {
            in_her: pipeline("under"),
            at_sea: pipeline("under_sea"),
        }
    }
}

impl UnderGpu {
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        targets: &Targets,
        sampler: &wgpu::Sampler,
        sea: SeaFace,
        sources: &Sources,
    ) -> UnderGpu {
        let layout = bind::layout(
            device,
            "under",
            &[
                bind::BOTH.uniform(0),
                bind::BOTH.texture(1, wgpu::TextureViewDimension::D2),
                bind::BOTH.depth(2, wgpu::TextureViewDimension::D2),
                bind::BOTH.sampler(3),
                bind::FRAGMENT.texture(4, wgpu::TextureViewDimension::D2Array),
                bind::BOTH.depth(5, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.texture(6, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.texture(7, wgpu::TextureViewDimension::D2),
            ],
        );
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("under"),
            size: std::mem::size_of::<UnderU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = group(device, &layout, &uniform, targets, sampler, &sea);
        UnderGpu {
            passes: Passes::new(device, frame_layout, &layout, sources),
            uniform,
            layout,
            group,
            sea,
        }
    }

    pub fn passes_from(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        sources: &Sources,
    ) -> Passes {
        Passes::new(device, frame_layout, &self.layout, sources)
    }

    pub fn resize(&mut self, device: &wgpu::Device, targets: &Targets, sampler: &wgpu::Sampler) {
        self.group = group(
            device,
            &self.layout,
            &self.uniform,
            targets,
            sampler,
            &self.sea,
        );
    }

    pub fn write(
        &self,
        queue: &wgpu::Queue,
        water: &Immersion,
        (eye, near): (Vec3, f32),
        vp: Mat4,
        seconds: f32,
    ) {
        let lean = water.lean.unwrap_or(Vec2::ZERO);
        let u = UnderU {
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            view_proj: vp.to_cols_array_2d(),
            eye: eye.extend(near).into(),
            absorb: water.absorb.extend(water.face).into(),
            scatter: water.scatter.extend(seconds).into(),
            waves: [lean.x, lean.y, water.silt.clamp(0.0, 1.0), 0.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// Reads the frame copied, writes over it; with `sea` drawn, the depth before it was is kept.
    pub fn encode(
        &self,
        enc: &mut wgpu::CommandEncoder,
        targets: &Targets,
        frame: &wgpu::BindGroup,
        (water, sea): (&Immersion, bool),
        timer: &crate::timing::GpuTimer,
    ) {
        targets.copy_color(enc);
        if !sea {
            targets.copy_depth(enc);
        }
        let mut pass = raster::begin(
            enc,
            "under",
            &targets.hdr_view,
            wgpu::LoadOp::Load,
            timer.render("under"),
        );
        let at_sea = sea && water.lean.is_none();
        pass.set_pipeline(match at_sea {
            true => &self.passes.at_sea,
            false => &self.passes.in_her,
        });
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    targets: &Targets,
    sampler: &wgpu::Sampler,
    sea: &SeaFace,
) -> wgpu::BindGroup {
    bind::group(
        device,
        "under",
        layout,
        &[
            bind::whole(0, uniform),
            bind::view(1, &targets.scene_color_view),
            bind::view(2, &targets.scene_depth_view),
            bind::sampler(3, sampler),
            bind::view(4, &sea.leans),
            bind::view(5, &targets.depth_view),
            bind::view(6, &sea.lace),
            bind::view(7, &sea.froth),
        ],
    )
}
