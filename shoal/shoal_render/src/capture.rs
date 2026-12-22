//! Frames drawn offscreen and read back: stills, benchmark frames, the exposure.

use crate::{
    taa, Antialias, Camera, DrawItem, Exposure, FrameStats, Lighting, OverlayTarget, Renderer,
};

impl Renderer {
    /// (linear pre-exposure, EV100). Blocks on the GPU: for tools and tests, not the frame loop.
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

    /// The stats, the CPU time spent recording, and the wall time until the GPU finished.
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

    /// Tightly packed RGBA8 (sRGB).
    pub fn capture(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
    ) -> (u32, u32, Vec<u8>, FrameStats) {
        self.capture_with(items, cam, light, |_| {})
    }

    /// `overlay` draws over the tonemapped frame before readback.
    pub fn capture_with(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
        overlay: impl FnOnce(&mut OverlayTarget),
    ) -> (u32, u32, Vec<u8>, FrameStats) {
        let tex = self.capture_target();
        let view = tex.create_view(&Default::default());
        if matches!(self.exposure, Exposure::Auto { .. }) {
            // Metered first: a still adapts at once, a recorded run's frame by its length.
            self.exposure_gpu.snap |= self.fixed_frame.is_none();
            let (cmds, _) = self.encode(items, cam, light, &view);
            self.ctx.queue.submit(cmds);
        }
        // Jittered frames averaged, exposure held: the same still whatever came before (ADR 0037).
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
        self.reset = true;
        cmds.push(self.overlay_commands(&view, overlay));
        (self.width, self.height, self.read_back(&tex, cmds), stats)
    }

    /// One draw, its history kept, as the window's own; `capture_with` takes up to 17 (ADR 0318).
    pub fn capture_live(
        &mut self,
        items: &[DrawItem],
        cam: &Camera,
        light: &Lighting,
        overlay: impl FnOnce(&mut OverlayTarget),
    ) -> (u32, u32, Vec<u8>, FrameStats) {
        let tex = self.capture_target();
        let view = tex.create_view(&Default::default());
        let (mut cmds, stats) = self.encode(items, cam, light, &view);
        cmds.push(self.overlay_commands(&view, overlay));
        (self.width, self.height, self.read_back(&tex, cmds), stats)
    }

    fn capture_target(&self) -> wgpu::Texture {
        self.ctx.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.output_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Submits `cmds`, which draw `tex`, and waits for its pixels.
    fn read_back(&self, tex: &wgpu::Texture, mut cmds: Vec<wgpu::CommandBuffer>) -> Vec<u8> {
        let (w, h) = (self.width, self.height);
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
                texture: tex,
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
        out
    }
}
