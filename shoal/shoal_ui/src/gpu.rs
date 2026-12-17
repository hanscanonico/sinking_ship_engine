//! The UI on the GPU, drawn onto the tonemapped output with `LoadOp::Load`.

use bytemuck::{Pod, Zeroable};

use crate::atlas::Upload;
use crate::draw::{DrawList, ImageId, UiVertex};
use crate::ui::UiContext;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    screen: [f32; 2],
    srgb_target: f32,
    _pad: f32,
}

pub struct UiRenderer {
    pipeline: wgpu::RenderPipeline,
    format: wgpu::TextureFormat,
    globals: wgpu::Buffer,
    sampler: wgpu::Sampler,
    frame_layout: wgpu::BindGroupLayout,
    image_layout: wgpu::BindGroupLayout,
    atlas: Option<(wgpu::Texture, wgpu::BindGroup, u32)>,
    images: Vec<wgpu::BindGroup>,
    /// Bound when a draw has no image (a 1×1 white texel).
    blank: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    vertex_capacity: u64,
    index_capacity: u64,
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl UiRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui frame"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                texture_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui image"),
            entries: &[texture_entry(0)],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(include_str!("ui.wgsl").into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&frame_layout), Some(&image_layout)],
            immediate_size: 0,
        });
        let premultiplied = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(UiVertex::layout())],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(premultiplied),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let globals = buffer(
            device,
            "ui globals",
            std::mem::size_of::<Globals>() as u64,
            wgpu::BufferUsages::UNIFORM,
        );
        let vertex_capacity = 4096;
        let index_capacity = 6144;
        // Never sampled (only image draws read group 1), so its texel stays as wgpu zeroed it.
        let blank = image_group(device, &image_layout, &make_image(device, [1, 1], 1, true));
        Self {
            pipeline,
            format,
            globals,
            sampler,
            frame_layout,
            blank,
            image_layout,
            atlas: None,
            images: Vec::new(),
            vertices: buffer(
                device,
                "ui vertices",
                vertex_capacity * std::mem::size_of::<UiVertex>() as u64,
                wgpu::BufferUsages::VERTEX,
            ),
            indices: buffer(
                device,
                "ui indices",
                index_capacity * 4,
                wgpu::BufferUsages::INDEX,
            ),
            vertex_capacity,
            index_capacity,
        }
    }

    /// Straight alpha; for `Ui::image`.
    pub fn add_image_rgba8(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        rgba: &[u8],
        srgb: bool,
    ) -> ImageId {
        self.add_levels(device, queue, &[([width, height], rgba)], srgb)
    }

    /// sRGB, with its smaller copies: for one drawn well under its size, or turned.
    pub fn add_image_mipped(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> ImageId {
        let smaller = crate::mips::smaller(width, height, rgba, true);
        let mut levels = vec![([width, height], rgba)];
        levels.extend(smaller.iter().map(|(size, rgba)| (*size, rgba.as_slice())));
        self.add_levels(device, queue, &levels, true)
    }

    fn add_levels(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        levels: &[([u32; 2], &[u8])],
        srgb: bool,
    ) -> ImageId {
        for ([width, height], rgba) in levels {
            assert_eq!(rgba.len(), (width * height * 4) as usize);
        }
        let texture = make_image(device, levels[0].0, levels.len() as u32, srgb);
        for (level, (size, rgba)) in levels.iter().enumerate() {
            write_rgba(queue, &texture, level as u32, *size, rgba);
        }
        self.images
            .push(image_group(device, &self.image_layout, &texture));
        ImageId(self.images.len() as u32 - 1)
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        ctx: &mut UiContext,
        list: &DrawList,
    ) {
        let atlas = ctx.atlas_mut();
        let upload = atlas.take_upload();
        let size = atlas.size();
        let needs_new = !matches!(&self.atlas, Some((_, _, s)) if *s == size);
        if needs_new || matches!(upload, Upload::Full { .. }) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ui glyph atlas"),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            write_r8(queue, &texture, size, 0, size, atlas.pixels());
            let view = texture.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ui frame"),
                layout: &self.frame_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.globals.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            self.atlas = Some((texture, group, size));
        } else if let (Upload::Rows { y0, y1 }, Some((texture, _, _))) = (&upload, &self.atlas) {
            let rows = &atlas.pixels()[(y0 * size) as usize..(y1 * size) as usize];
            write_r8(queue, texture, size, *y0, y1 - y0, rows);
        }

        let g = Globals {
            screen: [list.size[0].max(1) as f32, list.size[1].max(1) as f32],
            srgb_target: if self.format.remove_srgb_suffix() != self.format {
                1.0
            } else {
                0.0
            },
            _pad: 0.0,
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));

        if list.vertices.len() as u64 > self.vertex_capacity {
            self.vertex_capacity = (list.vertices.len() as u64).next_power_of_two();
            self.vertices = buffer(
                device,
                "ui vertices",
                self.vertex_capacity * std::mem::size_of::<UiVertex>() as u64,
                wgpu::BufferUsages::VERTEX,
            );
        }
        if list.indices.len() as u64 > self.index_capacity {
            self.index_capacity = (list.indices.len() as u64).next_power_of_two();
            self.indices = buffer(
                device,
                "ui indices",
                self.index_capacity * 4,
                wgpu::BufferUsages::INDEX,
            );
        }
        if !list.vertices.is_empty() {
            queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&list.vertices));
            queue.write_buffer(&self.indices, 0, bytemuck::cast_slice(&list.indices));
        }
    }

    /// Into a pass of `list.size` in this renderer's format; [`UiRenderer::prepare`] first.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, list: &DrawList) {
        let Some((_, frame_group, _)) = &self.atlas else {
            return;
        };
        if list.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, frame_group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for cmd in &list.cmds {
            let group = match cmd.image {
                Some(id) => &self.images[id.0 as usize],
                None => &self.blank,
            };
            pass.set_bind_group(1, group, &[]);
            pass.draw_indexed(cmd.indices.clone(), 0, 0..1);
        }
    }

    /// In a pass of its own over `view`, its contents kept.
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        ctx: &mut UiContext,
        list: &DrawList,
    ) {
        self.prepare(device, queue, ctx, list);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.draw(&mut pass, list);
    }
}

fn make_image(device: &wgpu::Device, size: [u32; 2], levels: u32, srgb: bool) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui image"),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn image_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ui image"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view),
        }],
    })
}

fn write_rgba(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    mip_level: u32,
    size: [u32; 2],
    rgba: &[u8],
) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0] * 4),
            rows_per_image: Some(size[1]),
        },
        wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
    );
}

fn write_r8(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    y0: u32,
    rows: u32,
    data: &[u8],
) {
    if rows == 0 {
        return;
    }
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width),
            rows_per_image: Some(rows),
        },
        wgpu::Extent3d {
            width,
            height: rows,
            depth_or_array_layers: 1,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_validates_and_matches_the_vertex_layout() {
        let module = naga::front::wgsl::parse_str(include_str!("ui.wgsl")).expect("parse");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("validate");
        let vs = module
            .entry_points
            .iter()
            .find(|e| e.name == "vs")
            .expect("vs");
        let arg = &vs.function.arguments[0];
        let naga::TypeInner::Struct { members, .. } = &module.types[arg.ty].inner else {
            panic!("vs takes a struct");
        };
        let layout = UiVertex::layout();
        assert_eq!(members.len(), layout.attributes.len());
        for (m, a) in members.iter().zip(layout.attributes) {
            let Some(naga::Binding::Location { location, .. }) = m.binding else {
                panic!("{:?} has no location", m.name);
            };
            assert_eq!(location, a.shader_location, "{:?}", m.name);
            let comps = match &module.types[m.ty].inner {
                naga::TypeInner::Vector { size, .. } => *size as u64,
                naga::TypeInner::Scalar(_) => 1,
                t => panic!("{t:?}"),
            };
            let expect = match a.format {
                wgpu::VertexFormat::Float32x2 => 2,
                wgpu::VertexFormat::Float32x4 | wgpu::VertexFormat::Unorm8x4 => 4,
                wgpu::VertexFormat::Uint32 => 1,
                f => panic!("{f:?}"),
            };
            assert_eq!(comps, expect, "{:?}", m.name);
        }
        assert_eq!(std::mem::size_of::<Globals>(), 16);
    }
}
