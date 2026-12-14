//! Shown while the renderer's shaders compile, a loader swept on it (ADR 0091, 0147).

use crate::{fullscreen_pipeline, sampler_entry, texture_entry, uniform_entry, GpuContext};
use std::sync::Arc;

/// Seconds a loader takes to sweep its bar once.
pub const SWEEP_SECONDS: f32 = 1.4;

/// Asked once, on the window's thread, with its width and height.
pub type SplashDraw = Arc<dyn Fn(u32, u32) -> Option<SplashPicture> + Send + Sync>;

#[derive(Clone)]
pub struct Splash {
    /// sRGB.
    pub colour: [u8; 3],
    pub picture: Option<SplashDraw>,
}

impl std::fmt::Debug for Splash {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Splash")
            .field("colour", &self.colour)
            .field("picture", &self.picture.is_some())
            .finish()
    }
}

/// RGBA, sRGB, straight alpha, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct SplashPicture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Top left corner in pixels; none, or past the window's edge, for the middle.
    pub at: Option<[u32; 2]>,
    pub bar: Option<SplashBar>,
}

/// A loader: a bar a lit stretch sweeps along, over and over, until the renderer is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplashBar {
    /// Left, top, width, height in the window's pixels; left out where it does not fit.
    pub at: [u32; 4],
    /// sRGB.
    pub track: [u8; 3],
    /// sRGB.
    pub sweep: [u8; 3],
}

impl SplashPicture {
    fn whole(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.rgba.len() as u64 == u64::from(self.width) * u64::from(self.height) * 4
    }
}

/// Left, top, width, height: at `at` where it fits whole, else in the middle, shrunk to fit.
pub fn placed(picture: (u32, u32), at: Option<[u32; 2]>, window: (u32, u32)) -> [u32; 4] {
    let window = (window.0.max(1), window.1.max(1));
    let fits = |[x, y]: [u32; 2]| {
        picture.0 > 0
            && picture.1 > 0
            && u64::from(x) + u64::from(picture.0) <= u64::from(window.0)
            && u64::from(y) + u64::from(picture.1) <= u64::from(window.1)
    };
    if let Some([x, y]) = at.filter(|&at| fits(at)) {
        return [x, y, picture.0, picture.1];
    }
    let (pw, ph) = (picture.0.max(1) as f32, picture.1.max(1) as f32);
    let scale = (window.0 as f32 / pw).min(window.1 as f32 / ph).min(1.0);
    let w = ((pw * scale).round() as u32).clamp(1, window.0);
    let h = ((ph * scale).round() as u32).clamp(1, window.1);
    [(window.0 - w) / 2, (window.1 - h) / 2, w, h]
}

fn linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Whether a box stands whole in a window of this size.
fn fits([x, y, w, h]: [u32; 4], window: (u32, u32)) -> bool {
    w > 0
        && h > 0
        && u64::from(x) + u64::from(w) <= u64::from(window.0)
        && u64::from(y) + u64::from(h) <= u64::from(window.1)
}

/// An sRGB target takes light and writes its bytes; another takes the bytes as they are.
fn channels(srgb: bool, [r, g, b]: [u8; 3]) -> [f64; 3] {
    [r, g, b].map(|byte| match srgb {
        true => linear(byte),
        false => f64::from(byte) / 255.0,
    })
}

/// How far through its sweep a loader is, `seconds` after it began.
pub fn sweep_phase(seconds: f32) -> f32 {
    (seconds.max(0.0) / SWEEP_SECONDS).fract()
}

impl Splash {
    /// The first frame shown; the surface, configured as the renderer will have it, kept.
    pub fn show(&self, ctx: &mut GpuContext, width: u32, height: u32) -> Option<Showing> {
        let (width, height) = (width.max(1), height.max(1));
        let (config, format) = crate::configure_surface(ctx, width, height);
        let config = config?;
        let srgb = format.has_srgb_suffix();
        let picture = self.picture.as_ref().and_then(|draw| draw(width, height));
        let picture = picture.filter(SplashPicture::whole);
        let drawn = picture.as_ref().map(|picture| {
            let at = placed((picture.width, picture.height), picture.at, (width, height));
            (Drawn::new(ctx, picture, format), at)
        });
        let bar = picture.and_then(|picture| picture.bar);
        let bar = bar.filter(|bar| fits(bar.at, (width, height)));
        let [r, g, b] = channels(srgb, self.colour);
        let showing = Showing {
            surface: ctx.surface.take()?,
            config,
            device: ctx.device.clone(),
            queue: ctx.queue.clone(),
            clear: wgpu::Color { r, g, b, a: 1.0 },
            drawn,
            bar: bar.map(|bar| Bar::new(ctx, &bar, format)),
        };
        if showing.present(0.0) {
            return Some(showing);
        }
        ctx.surface = Some(showing.surface);
        None
    }
}

/// The splash on the window, holding its surface until the renderer is made.
pub struct Showing {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    clear: wgpu::Color,
    drawn: Option<(Drawn, [u32; 4])>,
    bar: Option<Bar>,
}

impl Showing {
    /// Whether it moves: shown again, it shows something new.
    pub fn sweeps(&self) -> bool {
        self.bar.is_some()
    }

    pub fn config(&self) -> &wgpu::SurfaceConfiguration {
        &self.config
    }

    pub fn into_surface(self) -> wgpu::Surface<'static> {
        self.surface
    }

    /// Shown again, its loader `seconds` on; false where the surface gave no frame.
    pub fn present(&self, seconds: f32) -> bool {
        let (wgpu::CurrentSurfaceTexture::Success(frame)
        | wgpu::CurrentSurfaceTexture::Suboptimal(frame)) = self.surface.get_current_texture()
        else {
            return false;
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.config.format),
            ..Default::default()
        });
        if let Some(bar) = &self.bar {
            let mut uniform = bar.uniform;
            uniform.phase[0] = sweep_phase(seconds);
            self.queue
                .write_buffer(&bar.buffer, 0, bytemuck::bytes_of(&uniform));
        }
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("splash"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("splash"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let viewport = |pass: &mut wgpu::RenderPass, [x, y, w, h]: [u32; 4]| {
                pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
            };
            if let Some((drawn, at)) = &self.drawn {
                viewport(&mut pass, *at);
                pass.set_pipeline(&drawn.pipeline);
                pass.set_bind_group(0, &drawn.group, &[]);
                pass.draw(0..3, 0..1);
            }
            if let Some(bar) = &self.bar {
                viewport(&mut pass, bar.at);
                pass.set_pipeline(&bar.pipeline);
                pass.set_bind_group(0, &bar.group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(frame);
        true
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BarU {
    track: [f32; 4],
    sweep: [f32; 4],
    phase: [f32; 4],
}

struct Bar {
    at: [u32; 4],
    uniform: BarU,
    buffer: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
}

impl Bar {
    fn new(ctx: &GpuContext, bar: &SplashBar, target: wgpu::TextureFormat) -> Bar {
        let device = &ctx.device;
        let srgb = target.has_srgb_suffix();
        let colour = |rgb| {
            let [r, g, b] = channels(srgb, rgb).map(|c| c as f32);
            [r, g, b, 1.0]
        };
        let uniform = BarU {
            track: colour(bar.track),
            sweep: colour(bar.sweep),
            phase: [0.0; 4],
        };
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("splash bar"),
            size: std::mem::size_of::<BarU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("splash bar"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT)],
        });
        let module = crate::shader(device, "splash bar", "splash_bar");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("splash bar"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = fullscreen_pipeline(device, "splash bar", &module, &pl, "fs", target, None);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("splash bar"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Bar {
            at: bar.at,
            uniform,
            buffer,
            pipeline,
            group,
        }
    }
}

struct Drawn {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
}

impl Drawn {
    fn new(ctx: &GpuContext, picture: &SplashPicture, target: wgpu::TextureFormat) -> Drawn {
        let device = &ctx.device;
        let size = wgpu::Extent3d {
            width: picture.width,
            height: picture.height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("splash"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Read as light for an sRGB target, as its bytes for another: the same picture.
            format: match target.has_srgb_suffix() {
                true => wgpu::TextureFormat::Rgba8UnormSrgb,
                false => wgpu::TextureFormat::Rgba8Unorm,
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        ctx.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &picture.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(picture.width * 4),
                rows_per_image: Some(picture.height),
            },
            size,
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("splash"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("splash"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                sampler_entry(1, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let module = crate::shader(device, "splash", "splash");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("splash"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
        let pipeline = fullscreen_pipeline(device, "splash", &module, &pl, "fs", target, blend);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("splash"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Drawn { pipeline, group }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_stands_in_the_windows_middle_at_its_own_size_or_shrunk_to_fit() {
        assert_eq!(placed((400, 100), None, (1600, 900)), [600, 400, 400, 100]);
        assert_eq!(placed((1600, 900), None, (1600, 900)), [0, 0, 1600, 900]);
        assert_eq!(placed((800, 200), None, (400, 300)), [0, 100, 400, 100]);
        assert_eq!(placed((100, 600), None, (400, 300)), [175, 0, 50, 300]);
        // Never nothing, never past the window.
        assert_eq!(placed((4000, 1), None, (10, 10)), [0, 4, 10, 1]);
        assert_eq!(placed((0, 0), None, (0, 0)), [0, 0, 1, 1]);
        for (picture, window) in [((731, 97), (1366, 768)), ((2000, 500), (1280, 720))] {
            let [x, y, w, h] = placed(picture, None, window);
            assert!(x + w <= window.0 && y + h <= window.1);
        }
    }

    #[test]
    fn a_picture_stands_where_it_is_put_while_it_fits_there_whole() {
        assert_eq!(
            placed((400, 100), Some([0, 0]), (1600, 900)),
            [0, 0, 400, 100]
        );
        assert_eq!(
            placed((400, 100), Some([1200, 800]), (1600, 900)),
            [1200, 800, 400, 100]
        );
        assert_eq!(
            placed((400, 100), Some([1201, 0]), (1600, 900)),
            [600, 400, 400, 100]
        );
        assert_eq!(
            placed((400, 100), Some([0, 801]), (1600, 900)),
            [600, 400, 400, 100]
        );
        assert_eq!(
            placed((800, 200), Some([0, 0]), (400, 300)),
            [0, 100, 400, 100]
        );
        assert_eq!(placed((0, 0), Some([5, 5]), (10, 10)), [4, 4, 1, 1]);
        assert_eq!(placed((4, 4), Some([u32::MAX, 0]), (10, 10)), [3, 3, 4, 4]);
    }

    #[test]
    fn a_picture_is_whole_when_its_bytes_are_its_sizes() {
        let of = |width, height, bytes| SplashPicture {
            width,
            height,
            rgba: vec![0; bytes],
            at: None,
            bar: None,
        };
        assert!(of(3, 2, 24).whole());
        assert!(!of(3, 2, 23).whole());
        assert!(!of(0, 2, 0).whole());
    }

    #[test]
    fn a_loader_sweeps_over_and_over_from_its_start() {
        assert_eq!(sweep_phase(0.0), 0.0);
        assert_eq!(sweep_phase(-3.0), 0.0);
        assert!((sweep_phase(SWEEP_SECONDS * 0.5) - 0.5).abs() < 1e-6);
        assert!((sweep_phase(SWEEP_SECONDS * 2.25) - 0.25).abs() < 1e-5);
        assert!((0..1000).all(|i| (0.0..1.0).contains(&sweep_phase(i as f32 * 0.037))));
    }

    #[test]
    fn a_loader_is_drawn_only_where_it_stands_whole() {
        assert!(fits([10, 10, 100, 4], (1600, 900)));
        assert!(fits([1500, 896, 100, 4], (1600, 900)));
        assert!(!fits([1501, 10, 100, 4], (1600, 900)));
        assert!(!fits([10, 897, 100, 4], (1600, 900)));
        assert!(!fits([10, 10, 0, 4], (1600, 900)));
        assert!(!fits([u32::MAX, 0, 2, 2], (1600, 900)));
    }

    #[test]
    fn an_srgb_byte_is_the_light_it_stands_for() {
        assert_eq!(linear(0), 0.0);
        assert!((linear(255) - 1.0).abs() < 1e-12);
        assert!((linear(188) - 0.5029).abs() < 1e-3);
        assert!((linear(10) - 10.0 / 255.0 / 12.92).abs() < 1e-12);
    }
}
