//! A frame: its globals written, its items batched, its passes recorded in runs (ADR 0018),
//! its tail, and its submission to the window; and a room probe's six faces drawn the same way.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3};

use crate::{
    camera, post, probe, record, taa, Antialias, Camera, DrawItem, Dropped, FrameStats, Lighting,
    MeshHandle, OverlayTarget, Renderer, RoomProbe, CASCADES, PROBE_SIZE, SHADOW_DISTANCE,
    SHADOW_SIZE,
};

/// Where the globals were last written from (a frame's camera, or a probe face's): what
/// culling, the cascades, the levels of detail and the see-through order see.
pub(crate) struct ViewState {
    /// The unjittered view-projection culling sees.
    pub view_proj: Mat4,
    /// The eye see-through items are sorted from.
    pub eye: Vec3,
    /// The eye levels are chosen from, and its pixels per metre at a metre's distance.
    pub lod_eye: (Vec3, f32),
    /// Whether the sun gives any light: below the horizon its cascades are skipped.
    pub sun_casts: bool,
    /// Last frame's cascade view-projections, for culling shadow casters.
    pub cascade_mats: [Mat4; CASCADES],
}

impl Default for ViewState {
    fn default() -> ViewState {
        ViewState {
            view_proj: Mat4::IDENTITY,
            eye: Vec3::ZERO,
            lod_eye: (Vec3::ZERO, 1.0),
            sun_casts: true,
            cascade_mats: [Mat4::IDENTITY; CASCADES],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct GlobalsU {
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
pub(crate) struct PostU {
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
    /// `LocalExposure::packed`: its lift, then its lower; zeros for none.
    local: [[f32; 4]; 2],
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

impl Renderer {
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
        // The jitter is a share of the scene's pixel; the picture keeps the window's shape.
        let ndc = taa::jitter_ndc(jitter, self.scene.0, self.scene.1);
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
                size: self.scene,
                capture: false,
                jitter: ndc,
                noise_frame: noise_frame as f32,
            },
            light,
        );
        let vp = self.view.view_proj;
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
        self.view.sun_casts = light.sun_color.max_element() > 1e-3;
        // Culling and the cascades see the unjittered projection; the passes draw with the
        // jittered one.
        let vp = setup.proj * setup.view;
        self.view.view_proj = vp;
        // A metre at a metre's distance spans the projection's y scale over half the height.
        self.view.lod_eye = (
            setup.position,
            setup.proj.y_axis.y.abs() * setup.size.1 as f32 * 0.5,
        );
        let jvp = taa::jittered(vp, setup.jitter);
        self.view.eye = setup.position;
        let sun = light.sun_dir.normalize();
        let mut cascade_vp = [[[0.0; 4]; 4]; CASCADES];
        for (i, m) in setup.cascades.iter().enumerate() {
            cascade_vp[i] = m.to_cols_array_2d();
            self.view.cascade_mats[i] = *m;
            self.ctx.queue.write_buffer(
                &self.shadow.uniforms[i],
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
        self.post_gpu.grade_lut.write(&self.ctx.queue, &self.grade);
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
            local: crate::LocalExposure::packed(light.local_exposure),
        };
        self.ctx
            .queue
            .write_buffer(&self.post_gpu.uniform, 0, bytemuck::bytes_of(&p));
        if let Some(o) = &self.ocean {
            self.ocean_gpu
                .write(&self.ctx.queue, o, &self.foam_patches, &self.dry_boxes);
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
            let vp = self.view.view_proj;
            let lf = self.lights_gpu.prepare(
                &self.ctx.queue,
                crate::lights::LightEye {
                    position: p.capture,
                    view: &view,
                    view_proj: &vp,
                    fov_y: std::f32::consts::FRAC_PI_2,
                    aspect: 1.0,
                    size: (PROBE_SIZE, PROBE_SIZE),
                },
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
            self.recycle(prep);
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

    /// Record a frame to `output`: its command buffers, to submit in this order, and its
    /// stats.
    pub(crate) fn encode(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
        output: &wgpu::TextureView,
    ) -> (Vec<wgpu::CommandBuffer>, FrameStats) {
        let clock = std::time::Instant::now();
        let mut marks = std::mem::take(&mut self.scratch.encode_marks);
        marks.clear();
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
            crate::lights::LightEye {
                position: cam.position,
                view: &cam.view(),
                view_proj: &self.view.view_proj,
                fov_y: cam.fov_y,
                aspect,
                size: self.scene,
            },
        );
        stats.lights = lf.lights;
        stats.dropped = Dropped {
            lights: lf.dropped,
            ..self.dropped
        };
        stats.dropped.warn_once(&mut self.dropped_warned);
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
        self.timings.prepared_in = preparing.elapsed();
        self.reset = false;
        mark("prepared");
        let textures = &self.tables.textures;
        let stale_sprites =
            self.sprites_gpu
                .prepare(&self.ctx.device, &self.ctx.queue, cam.position, |h| {
                    textures.get(h.key()).map(|t| &t.view)
                });
        debug_assert!(stale_sprites == 0, "a sprite of a removed texture");
        stats.stale += stale_sprites;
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
        self.encode_tail(
            &mut tail,
            output,
            dt,
            &taa_frame,
            light.bloom_strength != 0.0,
            light.local_exposure.is_some(),
        );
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
        // `Profile::passes`: the profiled frames record a pass at a time, to time each.
        let each_pass = profile && self.profile.passes;
        let runs = if each_pass {
            plan.each_pass()
        } else {
            plan.runs(self.record_jobs, self.jobs.threads())
        };
        let (mut cmds, commands, times) =
            self.record_runs(&plan, &runs, &prep, &targets, &mut stats, !each_pass);
        self.timings.recorded_draws = commands;
        mark("passes");
        self.screen_gpu
            .advance(&self.indirect, self.view.view_proj, cam.position);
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
        self.recycle(prep);
        self.scratch.encode_marks = marks;
        self.frame += 1;
        (cmds, stats)
    }

    /// Draw a frame to the window. Returns `None` for a frame not drawn: the window hidden, its
    /// surface out of date (reconfigured) or lost ([`Renderer::surface_lost`]), or the device
    /// failed ([`Renderer::device_failure`]).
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
        if self.surface_lost || self.device_failure().is_some() {
            return None;
        }
        let acquiring = std::time::Instant::now();
        let acquired = surface.get_current_texture();
        self.timings.acquired_in = acquiring.elapsed();
        let (frame, suboptimal) = match acquired {
            wgpu::CurrentSurfaceTexture::Success(f) => (f, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => (f, true),
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return None;
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Validation => {
                self.reconfigure_surface();
                return None;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                log::warn!("the window's surface was lost");
                self.surface_lost = true;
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
        self.timings.encoded_in = encoding.elapsed();
        let over = self.overlay_commands(&view, overlay);
        cmds.push(over);
        cmds.extend(self.timer.close(&self.ctx.device));
        let submitting = std::time::Instant::now();
        self.ctx.queue.submit(cmds);
        self.timings.queued_in = submitting.elapsed();
        self.timer.submitted();
        let presenting = std::time::Instant::now();
        self.ctx.queue.present(frame);
        self.timings.presented_in = presenting.elapsed();
        self.timings.submitted_in = self.timings.queued_in + self.timings.presented_in;
        let set_up = self.surface_config.as_ref().map(set_up_of);
        if suboptimal && once_per_set_up(&mut self.suboptimal_for, set_up) {
            self.reconfigure_surface();
        }
        Some(stats)
    }

    /// The surface configured again as it was (it no longer matches the window).
    fn reconfigure_surface(&self) {
        if let (Some(surface), Some(config)) = (&self.ctx.surface, &self.surface_config) {
            surface.configure(&self.ctx.device, config);
        }
    }
}

/// What a surface is configured to: its size, format and present mode.
pub(crate) type SurfaceSetUp = (u32, u32, wgpu::TextureFormat, wgpu::PresentMode);

fn set_up_of(c: &wgpu::SurfaceConfiguration) -> SurfaceSetUp {
    (c.width, c.height, c.format, c.present_mode)
}

/// Whether a suboptimal surface configured to `now` is reconfigured: the first time for a
/// set-up, `last` remembering it.
fn once_per_set_up(last: &mut Option<SurfaceSetUp>, now: Option<SurfaceSetUp>) -> bool {
    if now.is_none() || *last == now {
        return false;
    }
    *last = now;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suboptimal_surface_is_reconfigured_once_per_set_up() {
        let fifo = wgpu::PresentMode::Fifo;
        let at = |w| Some((w, 600, wgpu::TextureFormat::Bgra8UnormSrgb, fifo));
        let mut last = None;
        let asked: Vec<bool> = [at(800), at(800), at(800), at(1024), at(1024), at(800)]
            .into_iter()
            .map(|now| once_per_set_up(&mut last, now))
            .collect();
        assert_eq!(asked, [true, false, false, true, false, true]);
        assert!(!once_per_set_up(&mut last, None));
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
}
