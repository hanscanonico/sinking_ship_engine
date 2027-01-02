//! A frame's globals, batches, passes recorded in runs (ADR 0018), tail and submission.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::{
    camera, mirror, post, probe, record, taa, Antialias, Camera, DrawItem, Dropped, FrameStats,
    Lighting, MeshHandle, Mirror, OverlayTarget, Renderer, RoomProbe, CASCADES, PROBE_SIZE,
    SHADOW_DISTANCE, SHADOW_SIZE,
};

/// Where the globals were last written from (a frame's camera, or a probe face's).
pub(crate) struct ViewState {
    /// Unjittered: what culling sees.
    pub view_proj: Mat4,
    /// See-through items are sorted from it.
    pub eye: Vec3,
    /// And its pixels per metre at a metre's distance.
    pub lod_eye: (Vec3, f32),
    /// Off below the horizon: the sun's cascades are skipped.
    pub sun_casts: bool,
    /// Last frame's, for culling shadow casters.
    pub cascade_mats: [Mat4; CASCADES],
    /// `camera::casters_reach`, a cascade each; none for a picture drawn off the screen.
    pub reach: Vec<Vec<Vec4>>,
    /// `LAYER_*` bits: an item with any is not drawn from here.
    pub hidden: u32,
    /// And one with any of these throws no shadow of the sun's here.
    pub shadeless: u32,
    /// A mirror's picture ends there: nothing wholly behind the plane is drawn.
    pub far: Option<glam::Vec4>,
    /// The sun's cascades drawn from here: the rest are not culled for.
    pub cascades: usize,
    /// A mirror's glass: only what shows through one is drawn; taken by the frame's culling.
    pub windows: Vec<[glam::Vec4; 4]>,
    /// What is narrower in the picture is left out of it; 0 leaves none out.
    pub least_pixels: f32,
    /// A frame's own view, unjittered projection and near plane.
    pub lens: (Mat4, Mat4, f32),
}

impl Default for ViewState {
    fn default() -> ViewState {
        ViewState {
            view_proj: Mat4::IDENTITY,
            eye: Vec3::ZERO,
            lod_eye: (Vec3::ZERO, 1.0),
            sun_casts: true,
            cascade_mats: [Mat4::IDENTITY; CASCADES],
            reach: Vec::new(),
            hidden: crate::LAYER_MIRRORED_ONLY,
            shadeless: 0,
            far: None,
            cascades: CASCADES,
            windows: Vec::new(),
            least_pixels: 0.0,
            lens: (Mat4::IDENTITY, Mat4::IDENTITY, 0.0),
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
    fill: [f32; 4],
    soft: [f32; 4],
    soft_to: [f32; 4],
    cascade_vp: [[[f32; 4]; 4]; CASCADES],
    cascade_splits: [f32; 4],
    shadow_params: [f32; 4],
    screen: [f32; 4],
    clouds: [f32; 4],
    /// x `Renderer::clock`, z since the last frame; y TAA's place, for blue noise; w 1 by a key.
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
    /// Water on the lens 0 to 1, seconds, the picture's width over its height (ADR 0161).
    lens: [f32; 4],
}

struct GlobalsSetup {
    view: Mat4,
    proj: Mat4,
    position: Vec3,
    cascades: [Mat4; CASCADES],
    splits: [f32; CASCADES],
    size: (u32, u32),
    capture: bool,
    /// In NDC.
    jitter: Vec2,
    noise_frame: f32,
}

impl Renderer {
    /// A share of a pixel and the noise's frame: a still's sample, or the live sequence's frame.
    fn jitter(&self) -> (Vec2, u32) {
        match (self.antialias == Antialias::Taa, self.still) {
            (false, _) => (Vec2::ZERO, 0),
            (true, Some(k)) => (taa::jitter(k), k),
            (true, None) => (taa::frame_jitter(self.frame), (self.frame % 64) as u32),
        }
    }

    /// Under TAA the projection is jittered by a still's sample, or the live sequence's frame.
    fn write_globals(&mut self, cam: &Camera, light: &Lighting) -> taa::TaaFrame {
        let (jitter, noise_frame) = self.jitter();
        // The jitter is a share of the scene's pixel; the picture keeps the window's shape.
        let ndc = taa::jitter_ndc(jitter, self.scene.0, self.scene.1);
        let aspect = self.width as f32 / self.height as f32;
        let splits = camera::cascade_splits(cam.near, SHADOW_DISTANCE, CASCADES, 0.75);
        let sun = light.falling().toward.normalize();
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
        self.view.lens = (view, proj, cam.near);
        self.view.reach = camera::casters_reach(cam, aspect, &splits, &mats, sun, SHADOW_SIZE);
        let vp = self.view.view_proj;
        let sea_went = self.sea_went(light.stars_filmed > 0.0);
        let prev = self.motion.write_camera(&self.ctx.queue, vp, sea_went);
        taa::TaaFrame {
            inv_view_proj: taa::jittered(vp, ndc).inverse(),
            view_proj: vp,
            prev_view_proj: prev,
            jitter,
            still: self.still,
            reset: self.reset,
            sea: self.sea_seen(cam.position),
            sea_went,
            near: cam.near,
        }
    }

    /// None of it in a film, whose shots were lit and judged without.
    fn sea_went(&mut self, filmed: bool) -> Vec4 {
        let Some(sea) = self.ocean.as_ref().filter(|_| !filmed) else {
            return Vec4::ZERO;
        };
        let went = self.motion.sea_went(sea.gone);
        let reach = 2.0 * sea.spectrum().significant_height + 1.5;
        Vec4::new(went.x, sea.sea_level, went.y, reach)
    }

    fn sea_seen(&self, eye: Vec3) -> taa::SeaSeen {
        let Some(sea) = &self.ocean else {
            return taa::SeaSeen::None;
        };
        if self.sea_wets_eye() && eye.y < sea.height_at(Vec2::new(eye.x, eye.z), self.time) {
            taa::SeaSeen::FromIn
        } else {
            taa::SeaSeen::Over
        }
    }

    fn sea_wets_eye(&self) -> bool {
        self.immersion.is_some_and(|water| water.lean.is_none())
    }

    fn write_globals_raw(&mut self, setup: &GlobalsSetup, light: &Lighting) {
        let falling = light.falling();
        self.view.sun_casts = falling.color.max_element() > 1e-3;
        self.view.far = None;
        self.view.windows.clear();
        self.view.reach.clear();
        self.view.least_pixels = 0.0;
        self.view.cascades = CASCADES;
        self.view.shadeless = 0;
        self.view.hidden = match setup.capture {
            true => crate::LAYER_NOT_MIRRORED,
            false => crate::LAYER_MIRRORED_ONLY,
        };
        // Culling and the cascades see the unjittered projection; the passes the jittered one.
        let vp = setup.proj * setup.view;
        self.view.view_proj = vp;
        // A metre at a metre's distance spans the projection's y scale over half the height.
        self.view.lod_eye = (
            setup.position,
            setup.proj.y_axis.y.abs() * setup.size.1 as f32 * 0.5,
        );
        let jvp = taa::jittered(vp, setup.jitter);
        self.view.eye = setup.position;
        let sun = falling.toward.normalize();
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
            sun_dir: sun.extend(falling.angular_radius).into(),
            // w: 1 for a frame, 0 while a room probe is captured.
            sun_color: (falling.color)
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
            fill: light.fill.extend(light.bounce).into(),
            soft: (light.soft)
                .map_or(Vec4::ZERO, |soft| soft.color.extend(soft.round))
                .into(),
            soft_to: (light.soft)
                .map_or(Vec4::ZERO, |soft| soft.toward.extend(soft.seen))
                .into(),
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
            clock: [
                self.clock,
                setup.noise_frame,
                self.since,
                f32::from(light.key.is_some()),
            ],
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
            lens: [
                self.lens_wet.clamp(0.0, 1.0),
                self.clock,
                self.width as f32 / self.height.max(1) as f32,
                0.0,
            ],
        };
        self.ctx
            .queue
            .write_buffer(&self.post_gpu.uniform, 0, bytemuck::bytes_of(&p));
        if let Some(o) = &self.ocean {
            self.ocean_gpu
                .write(&self.ctx.queue, o, &self.foam_patches, &self.dry_boxes);
            if !setup.capture {
                self.ocean_gpu
                    .see(o, setup.position, self.hull_afloat.is_some());
            }
        }
        let eye = (self.sea_wets_eye() && !setup.capture).then_some(setup.position);
        self.sea_contact_gpu.write(
            &self.ctx.queue,
            self.ocean.as_ref(),
            self.hull_afloat.as_ref(),
            light.stars_filmed,
            eye,
        );
    }

    /// Mirrors `probe`'s room in `LAYER_INSIDE`; black until [`Renderer::refresh_room_probe`].
    pub fn set_room_probe(&mut self, probe: Option<RoomProbe>) {
        self.probe_gpu.probe = probe;
        self.probe_gpu.write(&self.ctx.queue, false);
    }

    /// Unity captured it as the eye came into a room and every four seconds; the game decides.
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
            light.falling().toward.normalize(),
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
                    origin: (0.0, 0.0),
                    allots: true,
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
                part: None,
                shut: false,
            };
            let cmds = self.record_aside(&prep, &targets, &mut stats);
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

    /// What lies smooth on their planes shows the scene mirrored from now on, the first the best.
    pub fn set_mirrors(&mut self, mirrors: &[Mirror]) {
        self.mirror_gpu.mirrors.clear();
        self.mirror_gpu.mirrors.extend_from_slice(mirrors);
    }

    /// Mirrors' pictures drawn since the renderer was made.
    pub fn mirror_pictures(&self) -> u64 {
        self.mirror_gpu.slots.pictures
    }

    /// Before the frame that shows them: the first mirror's picture, and one more's in turn.
    fn draw_mirrors(&mut self, items: &[DrawItem], cam: &Camera, light: &Lighting) {
        let aspect = self.width as f32 / self.height as f32;
        let sizes = (self.scene, self.mirror_gpu.size);
        // With the screen's reflections off (a low preset), glass keeps the room's flat light.
        let count = if self.indirect.reflections {
            mirror::MIRRORS
        } else {
            0
        };
        // The first is drawn nearly every frame; the rest are kept longer, so reach further.
        let past = |k: usize| {
            if k == 0 {
                mirror::PAST.0
            } else {
                mirror::PAST.1
            }
        };
        let eyes: Vec<Option<mirror::Behind>> = (self.mirror_gpu.mirrors.iter().enumerate())
            .take(count)
            .map(|(k, glass)| mirror::behind(glass, cam, (aspect, past(k)), sizes))
            .collect();
        let seen: Vec<bool> = eyes.iter().map(Option::is_some).collect();
        let ids: Vec<u64> = self.mirror_gpu.mirrors.iter().map(|m| m.id).collect();
        let pixels = |eye: &mirror::Behind| eye.size.0 * eye.size.1;
        let most = eyes.iter().flatten().map(pixels).max().unwrap_or(0);
        let pace = match self.still {
            // A still's every sample draws them all: none is kept from a frame before.
            Some(_) => mirror::Pace::All,
            None if (most as f32) < mirror::SMALL * (self.scene.0 * self.scene.1) as f32 => {
                mirror::Pace::Halved
            }
            None => mirror::Pace::One,
        };
        let drawn = (self.mirror_gpu.slots).plan(&ids, &seen, pace);
        for (k, slot) in drawn {
            let Some(eye) = eyes[k] else { continue };
            self.draw_mirror(items, light, (cam.fov_y, aspect), (eye, slot));
        }
        self.mirror_gpu
            .write(&self.ctx.queue, &seen, self.indirect.reflections);
    }

    /// The scene from the eye's image behind a glass, kept as `slot`'s (ADR 0189).
    fn draw_mirror(
        &mut self,
        items: &[DrawItem],
        light: &Lighting,
        (fov_y, aspect): (f32, f32),
        (eye, slot): (mirror::Behind, usize),
    ) {
        let size = eye.size;
        let (middle, radius) = eye.shadowed;
        let toward = light.falling().toward.normalize();
        let sun_m = camera::sphere_shadow_matrix(middle, radius, toward, SHADOW_SIZE);
        // Jittered as the frame is, so the frame's TAA takes its edges' steps away too.
        let (jitter, noise_frame) = self.jitter();
        self.timer.open(&self.ctx.device);
        self.timer.set_probe(true);
        self.write_globals_raw(
            &GlobalsSetup {
                view: eye.view,
                proj: eye.proj,
                position: eye.position,
                cascades: [sun_m; CASCADES],
                splits: [1.0e9; CASCADES],
                size,
                capture: true,
                jitter: taa::jitter_ndc(jitter, size.0, size.1),
                noise_frame: noise_frame as f32,
            },
            light,
        );
        self.mirror_gpu.drawing(&self.ctx.queue, slot);
        self.view.shadeless = eye.shadeless;
        self.view.far = Some(eye.far);
        self.view.windows = eye.sides();
        self.view.least_pixels = mirror::LEAST_SHOWN * mirror::DETAIL;
        let rects = eye.rects();
        self.view.cascades = 1;
        self.view.lod_eye.1 *= mirror::DETAIL;
        let mut stats = FrameStats::default();
        let vp = self.view.view_proj;
        // The lamps' clusters lie over the eye's whole sight, the picture a part of it.
        let (whole, origin) = eye.whole();
        let lf = self.lights_gpu.prepare(
            &self.ctx.queue,
            crate::lights::LightEye {
                position: eye.position,
                view: &eye.view,
                view_proj: &vp,
                fov_y,
                aspect,
                size: whole,
                origin,
                allots: false,
            },
        );
        // Its shadows' casters as coarse as the picture's own: none is looked at closely.
        let exact = std::mem::replace(&mut self.lod.exact_cascades, 0);
        let prep = self.prepare_instances(items, &lf.faces, &mut stats, false);
        self.lod.exact_cascades = exact;
        let targets = record::PassTargets {
            faces: &lf.faces,
            cascades: 1,
            depth: &self.mirror_gpu.depth_view,
            mask: &self.mirror_gpu.mask_view,
            normal: &self.mirror_gpu.normal_view,
            velocity: &self.mirror_gpu.velocity_view,
            color: &self.mirror_gpu.drawn_view,
            screen: false,
            sprites: false,
            clear: None,
            always_clear: false,
            air: false,
            part: Some(size),
            shut: !rects.is_empty(),
        };
        let drawn = self.record_aside(&prep, &targets, &mut stats);
        self.recycle(prep);
        let encoder = |label| {
            let desc = wgpu::CommandEncoderDescriptor { label: Some(label) };
            self.ctx.device.create_command_encoder(&desc)
        };
        let mut cmds = Vec::with_capacity(drawn.len() + 2);
        if !rects.is_empty() {
            let mut enc = encoder("mirror windows");
            self.mirror_gpu.open(&mut enc, &rects, size);
            cmds.push(enc.finish());
        }
        cmds.extend(drawn);
        let mut enc = encoder("mirror kept");
        self.mirror_gpu.keep(&mut enc, slot, vp, size);
        cmds.push(enc.finish());
        self.ctx.queue.submit(cmds);
        self.timer.set_probe(false);
    }

    /// Parts of one `add_mesh_parts`, or meshes in one page of the pool.
    pub(crate) fn same_buffers(&self, a: MeshHandle, b: MeshHandle) -> bool {
        record::same_buffers(self.mesh_gpu(a), self.mesh_gpu(b))
    }

    /// Its command buffers are to be submitted in this order.
    pub(crate) fn encode(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
        output: &wgpu::TextureView,
    ) -> (Vec<wgpu::CommandBuffer>, FrameStats) {
        let clock = shoal_os::time::Instant::now();
        let mut marks = std::mem::take(&mut self.scratch.encode_marks);
        marks.clear();
        let mut mark = |name: &'static str| marks.push((name, clock.elapsed().as_secs_f64() * 1e3));
        self.keep_or_forget();
        self.draw_mirrors(items, cam, light);
        let taa_frame = self.write_globals(cam, light);
        self.air.prepare(&self.ctx.queue, light, cam.position);
        self.exposure_gpu.begin(&self.ctx.queue, &self.exposure);
        self.exposure_gpu.balance = light.white_balance;
        mark("globals");
        let dt = self.frame_seconds();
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
                origin: (0.0, 0.0),
                allots: true,
            },
        );
        stats.dropped = Dropped {
            lights: lf.dropped,
            ..self.dropped
        };
        stats.dropped.warn_once(&mut self.dropped_warned);
        mark("lights");
        self.screen_gpu.prepare(
            &self.ctx.queue,
            &self.indirect,
            cam.proj(aspect),
            cam.position,
            &self.lights_gpu.lights,
        );
        let profile = self.profile.encode && self.frame.is_multiple_of(60);
        let preparing = shoal_os::time::Instant::now();
        let prep = self.prepare_instances(items, &lf.faces, &mut stats, true);
        self.timings.prepared_in = preparing.elapsed();
        if self.simulated(&prep).next().is_some() {
            self.targets.hold_front(&self.ctx.device);
        }
        self.reset = false;
        mark("prepared");
        let textures = &self.tables.textures;
        let stale_sprites = self.sprites_gpu.prepare(
            &self.ctx.device,
            &self.ctx.queue,
            &self.jobs,
            cam.position,
            |h| textures.get(h.key()).map(|t| &t.view),
        );
        debug_assert!(stale_sprites == 0, "a sprite of a removed texture");
        stats.stale += stale_sprites;
        mark("sprites");
        // The tail writes the meter's state: recorded before the passes borrow the renderer.
        let mut tail = self
            .ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame tail"),
            });
        let tail_step = self.timer.begin_step(&mut tail, "tail");
        self.encode_under(&mut tail, cam, &taa_frame);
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
            // Under TAA the sprites write and clear the reactive mask in the transparent pass.
            always_clear: self.antialias == Antialias::Taa,
            air: true,
            part: None,
            shut: false,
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
            let drawn = (items.len(), stats.draw_calls);
            say_encoded(&plan, &runs, &times, marks.as_slice(), drawn);
        }
        self.recycle(prep);
        self.scratch.encode_marks = marks;
        self.frame += 1;
        (cmds, stats)
    }

    /// What the last frame left, or none of it: how long since, its motion and its history.
    fn keep_or_forget(&mut self) {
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
        self.since = match self.reset {
            true => 0.0,
            false => (self.clock - self.last_clock).clamp(0.0, 0.25),
        };
        self.last_clock = self.clock;
    }

    fn frame_seconds(&mut self) -> f32 {
        let now = shoal_os::time::Instant::now();
        let dt = self.fixed_frame.unwrap_or_else(|| {
            self.last_frame
                .map(|t| (now - t).as_secs_f32().min(0.25))
                .unwrap_or(1.0 / 60.0)
        });
        self.last_frame = Some(now);
        dt
    }

    fn encode_under(
        &mut self,
        tail: &mut wgpu::CommandEncoder,
        cam: &Camera,
        taa_frame: &taa::TaaFrame,
    ) {
        if let Some(water) = &self.immersion {
            let looks = crate::under::Looks {
                view_proj: self.view.view_proj,
                prev_view_proj: taa_frame.prev_view_proj,
                went: taa_frame.sea_went,
            };
            self.under_gpu.write(
                &self.ctx.queue,
                water,
                (cam.position, cam.near),
                &looks,
                self.clock,
            );
            self.under_gpu.encode(
                tail,
                &self.targets,
                &self.frame_bind_group,
                (water, self.ocean.is_some()),
                &self.timer,
            );
        }
    }

    /// `overlay` draws over the tonemapped frame. `None` when not drawn: window hidden, surface lost.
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
        let acquiring = shoal_os::time::Instant::now();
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
        let encoding = shoal_os::time::Instant::now();
        self.timer.open(&self.ctx.device);
        let (mut cmds, stats) = self.encode(items, cam, light, &view);
        self.timings.encoded_in = encoding.elapsed();
        let over = self.overlay_commands(&view, overlay);
        cmds.push(over);
        cmds.extend(self.timer.close(&self.ctx.device));
        let submitting = shoal_os::time::Instant::now();
        self.ctx.queue.submit(cmds);
        self.timings.queued_in = submitting.elapsed();
        self.timer.submitted();
        let presenting = shoal_os::time::Instant::now();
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

/// `Profile::encode`'s lines: each step's time, then each run's with the passes in it.
fn say_encoded(
    plan: &record::Plan,
    runs: &[std::ops::Range<usize>],
    times: &[f64],
    marks: &[(&'static str, f64)],
    (items, draws): (usize, u32),
) {
    let each: Vec<String> = runs
        .iter()
        .zip(times)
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
        items,
        draws,
        runs.len(),
        plan.cost(),
        each.join("\n  ")
    );
}

pub(crate) type SurfaceSetUp = (u32, u32, wgpu::TextureFormat, wgpu::PresentMode);

fn set_up_of(c: &wgpu::SurfaceConfiguration) -> SurfaceSetUp {
    (c.width, c.height, c.format, c.present_mode)
}

/// A suboptimal surface is reconfigured once per set-up, `last` remembering it.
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

    #[test]
    fn globals_match_the_wgsl_layout() {
        use std::mem::offset_of;
        let src = &crate::wgsl::source("common");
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
            ("fill", offset_of!(GlobalsU, fill)),
            ("soft", offset_of!(GlobalsU, soft)),
            ("soft_to", offset_of!(GlobalsU, soft_to)),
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
