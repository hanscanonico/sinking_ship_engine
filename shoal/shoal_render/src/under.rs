//! The view with the eye in water: a pass over the HDR target, in her (ADR 0161) or at sea (0615).

use crate::bind;
use crate::raster::{self, Raster};
use crate::targets::{Targets, VELOCITY_FORMAT};
use crate::wgsl::Sources;
use crate::HDR_FORMAT;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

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
    prev_view_proj: [[f32; 4]; 4],
    went: [f32; 4],
}

/// What the eye looks by now, what it looked by the frame before, and what the sea went by since.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Looks {
    pub view_proj: Mat4,
    pub prev_view_proj: Mat4,
    /// `TaaU::went`.
    pub went: Vec4,
}

/// What the open sea is drawn from, seen from in it.
#[derive(Clone)]
pub(crate) struct SeaFace {
    /// Its cascades' slopes.
    pub leans: wgpu::TextureView,
    /// Their displacement the frame before.
    pub was: wgpu::TextureView,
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
        let pipeline = |name: &str, onto: &[Option<wgpu::ColorTargetState>]| {
            let module = crate::shader_module::shader_of(device, name, name, sources);
            Raster {
                label: name,
                layout: Some(&pl),
                module: &module,
                vertex: "vs",
                corners: &[],
                cull: None,
                depth: None,
                fragment: Some(("fs", onto)),
            }
            .made(device)
        };
        // Its alpha tells where there is a motion to write.
        let moved = wgpu::ColorTargetState {
            format: VELOCITY_FORMAT,
            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        Passes {
            in_her: pipeline("under", &[Some(HDR_FORMAT.into())]),
            at_sea: pipeline("under_sea", &[Some(HDR_FORMAT.into()), Some(moved)]),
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
                bind::FRAGMENT.texture(8, wgpu::TextureViewDimension::D2Array),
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
        looks: &Looks,
        seconds: f32,
    ) {
        let lean = water.lean.unwrap_or(Vec2::ZERO);
        let u = UnderU {
            inv_view_proj: looks.view_proj.inverse().to_cols_array_2d(),
            view_proj: looks.view_proj.to_cols_array_2d(),
            eye: eye.extend(near).into(),
            absorb: water.absorb.extend(water.face).into(),
            scatter: water.scatter.extend(seconds).into(),
            waves: [lean.x, lean.y, water.silt.clamp(0.0, 1.0), 0.0],
            prev_view_proj: looks.prev_view_proj.to_cols_array_2d(),
            went: looks.went.to_array(),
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
        let at_sea = sea && water.lean.is_none();
        let onto = [
            raster::onto(&targets.hdr_view, wgpu::LoadOp::Load),
            raster::onto(&targets.velocity_view, wgpu::LoadOp::Load),
        ];
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("under"),
            color_attachments: &onto[..if at_sea { 2 } else { 1 }],
            timestamp_writes: timer.render("under"),
            ..Default::default()
        });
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
            bind::view(8, &sea.was),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_uniform_matches_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = crate::wgsl::source("under_sea");
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("under sea: {}", e.emit_to_string(&src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Under"))
            .expect("struct Under");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<UnderU>()
        );
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            panic!("Under is a struct");
        };
        let rust = [
            ("inv_view_proj", offset_of!(UnderU, inv_view_proj)),
            ("view_proj", offset_of!(UnderU, view_proj)),
            ("eye", offset_of!(UnderU, eye)),
            ("absorb", offset_of!(UnderU, absorb)),
            ("scatter", offset_of!(UnderU, scatter)),
            ("waves", offset_of!(UnderU, waves)),
            ("prev_view_proj", offset_of!(UnderU, prev_view_proj)),
            ("went", offset_of!(UnderU, went)),
        ];
        assert_eq!(members.len(), rust.len(), "a member on one side only");
        for (m, (name, offset)) in members.iter().zip(rust) {
            assert_eq!(m.name.as_deref(), Some(name));
            assert_eq!(m.offset as usize, offset, "{name}");
        }
    }
}
