//! Temporal anti-aliasing (ADR 0037): the projection jittered by a sub-pixel offset each frame
//! (Halton 2, 3), every opaque pixel's motion written by the depth prepass (the camera's and its
//! item's, a skinned figure's bones included), and a resolve that reprojects last frame's
//! picture by that motion, clips it to the neighbourhood's colour spread in YCoCg and blends a
//! tenth of the new frame in. A finishing pass then sharpens the result (AMD's contrast-adaptive
//! sharpening) and, when asked, blurs it along the motion (a short camera shutter) or by depth
//! (depth of field), writing the HDR target the exposure meter, bloom and the tonemap read.
//!
//! The sea is not in the prepass: its pixels reproject by the camera alone and keep less
//! history. See-through surfaces and sprites, drawn after, write how much they cover into a
//! reactive mask that keeps their pixels' history short.
//!
//! The jitter is the frame's index into the sequence, so a run of frames is the same every time.
//! A still (`Renderer::capture`) is `SHOT_SAMPLES` frames of the same instant, each jittered by
//! the next offset, averaged: a supersampled picture, the same on every run.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

/// Offsets in the live jitter sequence before it repeats.
pub const TAA_SAMPLES: u32 = 8;

/// Jittered frames averaged into a still.
pub const SHOT_SAMPLES: u32 = 16;

/// How much of the history a still pixel keeps each frame: the new frame brings the rest.
pub const TAA_KEEP: f32 = 0.9;

/// How much history a sea pixel keeps: the sea moves under its own waves, which the camera's
/// reprojection does not follow.
pub const TAA_SEA_KEEP: f32 = 0.6;

/// How much of a fully reactive pixel's history (a sprite, glass, water drawn over) is dropped.
pub const TAA_REACTIVE: f32 = 0.8;

/// The history a pixel keeps when it moves `TAA_MOTION_PX` pixels or more a frame: a moving
/// pixel's history is resampled between pixels and blurs, so it keeps less.
pub const TAA_MOVING_KEEP: f32 = 0.8;
pub const TAA_MOTION_PX: f32 = 8.0;

/// How many standard deviations of the neighbourhood's colour the history is clipped to.
pub const TAA_CLIP_SIGMA: f32 = 1.25;

/// Contrast-adaptive sharpening after the resolve, 0 none to 1 its strongest.
pub const SHARPEN: f32 = 0.35;

/// What a velocity texel holds where the prepass drew nothing (the sky, the sea): the resolve
/// works the camera's motion out from the depth there instead.
pub const NO_VELOCITY: f32 = 30000.0;

/// The velocity target's format: the motion of each pixel since the last frame, in UV units
/// (where it was minus where it is).
pub const VELOCITY_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// The reactive mask's format: how much of each pixel the see-through pass and sprites cover.
pub const REACTIVE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// The radical inverse of `index` in `base`: the Halton sequence's `index`th value, in [0, 1).
pub fn halton(mut index: u32, base: u32) -> f32 {
    let mut f = 1.0f32;
    let mut r = 0.0f32;
    while index > 0 {
        f /= base as f32;
        r += f * (index % base) as f32;
        index /= base;
    }
    r
}

/// The jitter of sample `index` in pixels, x right and y down, within half a pixel of the
/// pixel's middle: Halton (2, 3) from its first point (index 0 takes Halton's index 1).
pub fn jitter(index: u32) -> Vec2 {
    Vec2::new(halton(index + 1, 2) - 0.5, halton(index + 1, 3) - 0.5)
}

/// The jitter of sample `index` of a live frame: the sequence repeats every `TAA_SAMPLES`.
pub fn frame_jitter(frame: u64) -> Vec2 {
    jitter((frame % TAA_SAMPLES as u64) as u32)
}

/// A pixel jitter `px` (x right, y down) on a `w` x `h` target as an offset in NDC (y up).
pub fn jitter_ndc(px: Vec2, w: u32, h: u32) -> Vec2 {
    Vec2::new(2.0 * px.x / w as f32, -2.0 * px.y / h as f32)
}

/// A view-projection `vp` jittered by `ndc`: every point it projects lands `ndc` further on
/// in NDC (its clip x and y moved by `ndc` times its clip w).
pub fn jittered(vp: Mat4, ndc: Vec2) -> Mat4 {
    Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::new(ndc.x, ndc.y, 0.0, 1.0)) * vp
}

/// A clip-space point's place on the target in UV (x right, y down, 0 to 1).
pub fn clip_to_uv(clip: Vec4) -> Vec2 {
    let ndc = clip.truncate().truncate() / clip.w;
    Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)
}

/// The velocity of a world point from where it was last frame (`prev_world`, seen through
/// `prev_vp`) to where it is (`world`, through `vp`), both unjittered: where it was minus where it
/// is, in UV. A pixel finds its history at its own UV plus this. As `motion.wgsl` and
/// `taa.wgsl` work it out.
pub fn velocity_uv(vp: Mat4, prev_vp: Mat4, world: Vec3, prev_world: Vec3) -> Vec2 {
    clip_to_uv(prev_vp * prev_world.extend(1.0)) - clip_to_uv(vp * world.extend(1.0))
}

/// The resolve's and the finishing pass's parameters, as `taa.wgsl` reads them.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct TaaU {
    /// This frame's jittered inverse view-projection: a pixel's world place from its depth.
    pub inv_view_proj: [[f32; 4]; 4],
    /// This frame's and last frame's view-projections, unjittered.
    pub view_proj: [[f32; 4]; 4],
    pub prev_view_proj: [[f32; 4]; 4],
    /// xy this frame's jitter in pixels (x right, y down); z the still's sample plus one (0 a
    /// live frame); w 1 to drop the history.
    pub jitter: [f32; 4],
    /// Width, height and their inverses.
    pub screen: [f32; 4],
    /// x history kept, y a sea pixel's, z the reactive drop, w a moving pixel's.
    pub blend: [f32; 4],
    /// x sharpening, y motion blur's shutter (a share of the frame's motion, 0 off), z the
    /// focus distance in metres (0 no depth of field), w the widest blur of out of focus, px.
    pub finish: [f32; 4],
    /// x 1 when the sea is drawn, y the clip's sigma, z the motion (px) of least history, w the
    /// near plane (m).
    pub flags: [f32; 4],
}

/// The finishing pass's optional effects (ADR 0037): motion blur and depth of field are off
/// unless set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PostFx {
    /// Contrast-adaptive sharpening after TAA, 0 none to 1 strongest.
    pub sharpen: f32,
    /// Camera motion blur: the shutter as a share of the frame's motion (0.5 a 180 degree
    /// shutter); 0 off. TAA only.
    pub motion_blur: f32,
    /// Depth of field: focused this many metres from the eye, the furthest out of focus blurred
    /// over `dof_blur_px` pixels; `None` off. TAA only.
    pub focus: Option<f32>,
    pub dof_blur_px: f32,
    /// Film grain in the tonemap, a share of the pixel's light.
    pub grain: f32,
}

/// Film grain's amount by default: barely there.
pub const GRAIN: f32 = 0.025;

impl Default for PostFx {
    fn default() -> Self {
        PostFx {
            sharpen: SHARPEN,
            motion_blur: 0.0,
            focus: None,
            dof_blur_px: 8.0,
            grain: GRAIN,
        }
    }
}

/// What the resolve and finishing passes need of a frame.
pub(crate) struct TaaFrame {
    pub inv_view_proj: Mat4,
    pub view_proj: Mat4,
    pub prev_view_proj: Mat4,
    pub jitter: Vec2,
    /// The still's sample, when averaging one.
    pub still: Option<u32>,
    pub reset: bool,
    pub sea: bool,
    pub near: f32,
}

/// Two history targets read and written in turn, the resolve and finishing pipelines, and
/// their bind groups, rebuilt with the screen-sized targets they read.
pub(crate) struct Taa {
    resolve_layout: wgpu::BindGroupLayout,
    finish_layout: wgpu::BindGroupLayout,
    resolve: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    params: wgpu::Buffer,
    /// The resolve's groups by the history it writes: group i reads the other one.
    resolve_groups: [wgpu::BindGroup; 2],
    /// The finishing pass's groups: group i reads history i.
    finish_groups: [wgpu::BindGroup; 2],
    history: [wgpu::TextureView; 2],
    /// Which history the next resolve writes.
    next: usize,
    /// Whether the history holds a frame (false after a resize, a cut or a switch to TAA).
    pub valid: bool,
}

/// The screen-sized targets the resolve and finishing passes read.
pub(crate) struct TaaInputs<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    pub scene_depth: &'a wgpu::TextureView,
    pub velocity: &'a wgpu::TextureView,
    pub reactive: &'a wgpu::TextureView,
    pub sampler: &'a wgpu::Sampler,
    pub exposure: &'a wgpu::Buffer,
}

impl Taa {
    pub fn new(device: &wgpu::Device, inputs: &TaaInputs, w: u32, h: u32) -> Self {
        let frag = wgpu::ShaderStages::FRAGMENT;
        let float = |binding| crate::texture_entry(binding, wgpu::TextureViewDimension::D2);
        let depth = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: frag,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("taa resolve"),
            entries: &[
                float(0),
                float(1),
                depth(2),
                depth(3),
                float(4),
                float(5),
                crate::sampler_entry(6, wgpu::SamplerBindingType::Filtering),
                crate::uniform_entry(7, frag),
                crate::storage_entry(8, frag),
            ],
        });
        let finish_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("taa finish"),
            entries: &[
                float(0),
                depth(1),
                depth(2),
                float(3),
                crate::sampler_entry(4, wgpu::SamplerBindingType::Filtering),
                crate::uniform_entry(5, frag),
            ],
        });
        let module = |label, body: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(
                    format!("{}\n{}", include_str!("shaders/taa_common.wgsl"), body).into(),
                ),
            })
        };
        let resolve_module = module("taa resolve", include_str!("shaders/taa.wgsl"));
        let finish_module = module("taa finish", include_str!("shaders/taa_finish.wgsl"));
        let layout = |label, group: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            })
        };
        let resolve = crate::fullscreen_pipeline(
            device,
            "taa resolve",
            &resolve_module,
            &layout("taa resolve", &resolve_layout),
            "resolve",
            crate::HDR_FORMAT,
            None,
        );
        let finish = crate::fullscreen_pipeline(
            device,
            "taa finish",
            &finish_module,
            &layout("taa finish", &finish_layout),
            "finish",
            crate::HDR_FORMAT,
            None,
        );
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("taa"),
            size: std::mem::size_of::<TaaU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (history, resolve_groups, finish_groups) = Self::targets(
            device,
            &resolve_layout,
            &finish_layout,
            &params,
            inputs,
            w,
            h,
        );
        Taa {
            resolve_layout,
            finish_layout,
            resolve,
            finish,
            params,
            resolve_groups,
            finish_groups,
            history,
            next: 0,
            valid: false,
        }
    }

    /// The history targets and the groups at a new size, or over new targets.
    pub fn resize(&mut self, device: &wgpu::Device, inputs: &TaaInputs, w: u32, h: u32) {
        (self.history, self.resolve_groups, self.finish_groups) = Self::targets(
            device,
            &self.resolve_layout,
            &self.finish_layout,
            &self.params,
            inputs,
            w,
            h,
        );
        self.valid = false;
    }

    /// The history a frame's resolve leaves: last frame's picture, for passes that read it
    /// (screen-space reflections and the like), pre-exposed by the exposure in its alpha's
    /// log2.
    #[allow(dead_code)]
    pub fn history(&self) -> &wgpu::TextureView {
        &self.history[1 - self.next]
    }

    #[allow(clippy::type_complexity)]
    fn targets(
        device: &wgpu::Device,
        resolve_layout: &wgpu::BindGroupLayout,
        finish_layout: &wgpu::BindGroupLayout,
        params: &wgpu::Buffer,
        inputs: &TaaInputs,
        w: u32,
        h: u32,
    ) -> (
        [wgpu::TextureView; 2],
        [wgpu::BindGroup; 2],
        [wgpu::BindGroup; 2],
    ) {
        let make = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: crate::HDR_FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&Default::default())
        };
        let history = [make("taa history 0"), make("taa history 1")];
        let resolve_group = |read: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("taa resolve"),
                layout: resolve_layout,
                entries: &[
                    entry(0, view(inputs.color)),
                    entry(1, view(read)),
                    entry(2, view(inputs.depth)),
                    entry(3, view(inputs.scene_depth)),
                    entry(4, view(inputs.velocity)),
                    entry(5, view(inputs.reactive)),
                    entry(6, wgpu::BindingResource::Sampler(inputs.sampler)),
                    entry(7, params.as_entire_binding()),
                    entry(8, inputs.exposure.as_entire_binding()),
                ],
            })
        };
        let finish_group = |read: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("taa finish"),
                layout: finish_layout,
                entries: &[
                    entry(0, view(read)),
                    entry(1, view(inputs.depth)),
                    entry(2, view(inputs.scene_depth)),
                    entry(3, view(inputs.velocity)),
                    entry(4, wgpu::BindingResource::Sampler(inputs.sampler)),
                    entry(5, params.as_entire_binding()),
                ],
            })
        };
        // Writing history 0 reads history 1, and the other way round; the finishing pass reads
        // what the resolve wrote.
        let resolve_groups = [resolve_group(&history[1]), resolve_group(&history[0])];
        let finish_groups = [finish_group(&history[0]), finish_group(&history[1])];
        (history, resolve_groups, finish_groups)
    }

    /// The frame's parameters, written before its tail is submitted.
    pub fn write(&self, queue: &wgpu::Queue, f: &TaaFrame, fx: &PostFx, size: (u32, u32)) {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let u = TaaU {
            inv_view_proj: f.inv_view_proj.to_cols_array_2d(),
            view_proj: f.view_proj.to_cols_array_2d(),
            prev_view_proj: f.prev_view_proj.to_cols_array_2d(),
            jitter: [
                f.jitter.x,
                f.jitter.y,
                f.still.map_or(0.0, |k| (k + 1) as f32),
                if f.reset || !self.valid { 1.0 } else { 0.0 },
            ],
            screen: [w, h, 1.0 / w, 1.0 / h],
            blend: [TAA_KEEP, TAA_SEA_KEEP, TAA_REACTIVE, TAA_MOVING_KEEP],
            finish: [
                fx.sharpen.clamp(0.0, 1.0),
                fx.motion_blur.max(0.0),
                fx.focus.unwrap_or(0.0).max(0.0),
                fx.dof_blur_px.max(0.0),
            ],
            flags: [
                if f.sea { 1.0 } else { 0.0 },
                TAA_CLIP_SIGMA,
                TAA_MOTION_PX,
                f.near,
            ],
        };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&u));
    }

    /// The resolve into the next history, then the finishing pass from it into `hdr`.
    pub fn encode(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        hdr: &wgpu::TextureView,
        timer: &crate::timing::GpuTimer,
    ) {
        let next = self.next;
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("taa resolve"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.history[next],
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: timer.render("taa resolve"),
                ..Default::default()
            });
            pass.set_pipeline(&self.resolve);
            pass.set_bind_group(0, &self.resolve_groups[next], &[]);
            pass.draw(0..3, 0..1);
        }
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("taa finish"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: hdr,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: timer.render("taa finish"),
            ..Default::default()
        });
        pass.set_pipeline(&self.finish);
        pass.set_bind_group(0, &self.finish_groups[next], &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.next = 1 - next;
        self.valid = true;
    }
}

fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn view(v: &wgpu::TextureView) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::TextureView(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn halton_is_the_radical_inverse() {
        assert_eq!(halton(1, 2), 0.5);
        assert_eq!(halton(2, 2), 0.25);
        assert_eq!(halton(3, 2), 0.75);
        assert!((halton(1, 3) - 1.0 / 3.0).abs() < 1e-6);
        assert!((halton(2, 3) - 2.0 / 3.0).abs() < 1e-6);
        assert!((halton(4, 3) - 4.0 / 9.0).abs() < 1e-6);
        assert!((0..64).all(|i| (0.0..1.0).contains(&halton(i, 2))));
    }

    #[test]
    fn the_jitter_stays_within_half_a_pixel_and_averages_to_the_middle() {
        let mut sum = Vec2::ZERO;
        for i in 0..TAA_SAMPLES {
            let j = jitter(i);
            assert!(j.x.abs() <= 0.5 && j.y.abs() <= 0.5, "{j:?}");
            sum += j;
        }
        let mean = sum / TAA_SAMPLES as f32;
        assert!(
            mean.length() < 0.07,
            "the samples lean to one side: {mean:?}"
        );
        // No two of a run of samples alike.
        for a in 0..SHOT_SAMPLES {
            for b in 0..a {
                assert!(jitter(a).distance(jitter(b)) > 1e-3);
            }
        }
        // The same frame always gets the same offset, and the live sequence repeats.
        assert_eq!(frame_jitter(3), frame_jitter(3 + TAA_SAMPLES as u64));
    }

    #[test]
    fn a_jittered_projection_moves_every_point_by_the_jitter() {
        let cam = Camera::default();
        let (w, h) = (1600, 900);
        let vp = cam.proj(w as f32 / h as f32) * cam.view();
        let px = Vec2::new(0.25, -0.375);
        let jvp = jittered(vp, jitter_ndc(px, w, h));
        for p in [
            cam.position + cam.forward() * 3.0,
            Vec3::new(4.0, 0.5, -30.0),
            Vec3::new(-2.0, 3.0, -0.5),
        ] {
            let a = clip_to_uv(vp * p.extend(1.0)) * Vec2::new(w as f32, h as f32);
            let b = clip_to_uv(jvp * p.extend(1.0)) * Vec2::new(w as f32, h as f32);
            assert!((b - a - px).length() < 1e-3, "{p}: moved {:?}", b - a);
            // Depth does not move.
            let (ca, cb) = (vp * p.extend(1.0), jvp * p.extend(1.0));
            assert!((ca.z / ca.w - cb.z / cb.w).abs() < 1e-6);
        }
    }

    #[test]
    fn a_still_camera_and_item_have_no_motion() {
        let cam = Camera::default();
        let vp = cam.proj(16.0 / 9.0) * cam.view();
        let p = Vec3::new(1.0, 2.0, -6.0);
        assert!(velocity_uv(vp, vp, p, p).length() < 1e-7);
    }

    #[test]
    fn a_camera_stepping_right_moves_the_world_left_on_the_screen() {
        // The eye 2 m from a point straight ahead steps 0.1 m to its right: the point moves to
        // the left of the screen's middle by atan(0.05) over the half field of view's tangent
        // (half the screen is 0.5 in UV).
        let aspect = 16.0 / 9.0;
        let was = Camera::look_at(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.0, -2.0));
        let mut now = was;
        now.position.x += 0.1;
        let (vp_was, vp_now) = (was.proj(aspect) * was.view(), now.proj(aspect) * now.view());
        let p = Vec3::new(0.0, 1.0, -2.0);
        let uv_now = clip_to_uv(vp_now * p.extend(1.0));
        let tan_half_x = (was.fov_y * 0.5).tan() * aspect;
        let want = 0.5 - 0.5 * (0.1 / 2.0) / tan_half_x;
        assert!((uv_now.x - want).abs() < 1e-5, "{uv_now:?} vs {want}");
        assert!((uv_now.y - 0.5).abs() < 1e-5);
        // Its history lies to its right, where it was.
        let v = velocity_uv(vp_now, vp_was, p, p);
        assert!(
            (v.x - (0.5 - want)).abs() < 1e-5 && v.y.abs() < 1e-6,
            "{v:?}"
        );
        // An item moving with the eye does not move on the screen.
        let carried = p + Vec3::new(0.1, 0.0, 0.0);
        assert!(velocity_uv(vp_now, vp_was, carried, p).length() < 1e-6);
    }

    #[test]
    fn the_jitter_does_not_enter_the_motion() {
        // Motion is between unjittered projections: two frames of a still scene, each jittered
        // differently, have none.
        let cam = Camera::default();
        let vp = cam.proj(16.0 / 9.0) * cam.view();
        let p = Vec3::new(0.3, 1.2, -4.0);
        let a = jittered(vp, jitter_ndc(jitter(0), 1600, 900));
        let b = jittered(vp, jitter_ndc(jitter(1), 1600, 900));
        assert!(velocity_uv(a, b, p, p).length() > 1e-5);
        assert!(velocity_uv(vp, vp, p, p).length() < 1e-7);
    }

    #[test]
    fn the_parameters_are_laid_out_as_the_shaders_read_them() {
        // Three matrices and five vec4s.
        assert_eq!(std::mem::size_of::<TaaU>(), 3 * 64 + 5 * 16);
        let wgsl = include_str!("shaders/taa_common.wgsl");
        let start = wgsl.find("struct Taa {").expect("Taa in taa_common.wgsl");
        let body = &wgsl[start..start + wgsl[start..].find("};").unwrap()];
        let fields: Vec<&str> = body
            .lines()
            .skip(1)
            .filter_map(|l| l.trim().split(':').next())
            .filter(|f| !f.is_empty() && !f.starts_with("//"))
            .collect();
        assert_eq!(
            fields,
            [
                "inv_view_proj",
                "view_proj",
                "prev_view_proj",
                "jitter",
                "screen",
                "blend",
                "finish",
                "flags"
            ]
        );
    }
}
