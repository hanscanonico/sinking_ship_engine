//! What a window shows before its renderer is made (ADR 0091): a colour, and a picture the
//! caller draws for the window's size, presented once as soon as the GPU is opened. A
//! renderer's pipelines take seconds of shader compiling; the window is otherwise blank.

use crate::{fullscreen_pipeline, sampler_entry, texture_entry, GpuContext};
use std::sync::Arc;

/// A splash's picture for a window of so many pixels across and down; none for the colour
/// alone. Asked once, on the window's thread, when the window is.
pub type SplashDraw = Arc<dyn Fn(u32, u32) -> Option<SplashPicture> + Send + Sync>;

/// A window's first picture: its colour and what is drawn over it.
#[derive(Clone)]
pub struct Splash {
    /// The window's colour, sRGB.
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

/// A splash's picture: RGBA, sRGB, straight alpha, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct SplashPicture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// Where its top left corner stands in the window, in pixels; none for the window's
    /// middle. One that would pass the window's edge stands in the middle, shrunk to fit.
    pub at: Option<[u32; 2]>,
}

impl SplashPicture {
    /// Whether its bytes are its size's.
    fn whole(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.rgba.len() as u64 == u64::from(self.width) * u64::from(self.height) * 4
    }
}

/// Where a picture of `picture` pixels stands in a window of `window`: its left, top, width and
/// height in whole pixels. At `at` where it fits there whole; else in the middle, at its own
/// size or shrunk to fit with its shape kept.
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

/// One sRGB byte as the light it stands for, 0 to 1.
fn linear(byte: u8) -> f64 {
    let c = f64::from(byte) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

impl Splash {
    /// Shown in the context's window of `width` by `height` now: its surface configured as the
    /// renderer will have it, one frame presented. False where there is no window or its
    /// surface gave no frame; a picture whose bytes are not its size's is left out.
    pub fn show(&self, ctx: &GpuContext, width: u32, height: u32) -> bool {
        let Some(surface) = &ctx.surface else {
            return false;
        };
        let (width, height) = (width.max(1), height.max(1));
        let (_, format) = crate::configure_surface(ctx, width, height);
        let (wgpu::CurrentSurfaceTexture::Success(frame)
        | wgpu::CurrentSurfaceTexture::Suboptimal(frame)) = surface.get_current_texture()
        else {
            return false;
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(format),
            ..Default::default()
        });
        // An sRGB target takes light and writes its bytes; another takes the bytes as they are.
        let srgb = format.has_srgb_suffix();
        let channel = |byte: u8| match srgb {
            true => linear(byte),
            false => f64::from(byte) / 255.0,
        };
        let colour = wgpu::Color {
            r: channel(self.colour[0]),
            g: channel(self.colour[1]),
            b: channel(self.colour[2]),
            a: 1.0,
        };
        let picture = self.picture.as_ref().and_then(|draw| draw(width, height));
        let drawn = picture.filter(SplashPicture::whole).map(|picture| {
            let at = placed((picture.width, picture.height), picture.at, (width, height));
            (Drawn::new(ctx, &picture, format), at)
        });
        let mut enc = ctx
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
                        load: wgpu::LoadOp::Clear(colour),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if let Some((drawn, [x, y, w, h])) = &drawn {
                pass.set_viewport(*x as f32, *y as f32, *w as f32, *h as f32, 0.0, 1.0);
                pass.set_pipeline(&drawn.pipeline);
                pass.set_bind_group(0, &drawn.group, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        ctx.queue.submit([enc.finish()]);
        ctx.queue.present(frame);
        true
    }
}

/// A splash's picture on the GPU, and the one pipeline that draws it.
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
        // Too wide: shrunk by its width, its shape kept.
        assert_eq!(placed((800, 200), None, (400, 300)), [0, 100, 400, 100]);
        // Too tall.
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
        // Past the edge: in the middle, as one put nowhere.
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
        };
        assert!(of(3, 2, 24).whole());
        assert!(!of(3, 2, 23).whole());
        assert!(!of(0, 2, 0).whole());
    }

    #[test]
    fn an_srgb_byte_is_the_light_it_stands_for() {
        assert_eq!(linear(0), 0.0);
        assert!((linear(255) - 1.0).abs() < 1e-12);
        assert!((linear(188) - 0.5029).abs() < 1e-3);
        assert!((linear(10) - 10.0 / 255.0 / 12.92).abs() < 1e-12);
    }
}
