//! The passes' shaders and pipelines, and the bind group layouts they share.

use crate::SHADOW_FORMAT;
use crate::{
    frame_group, screen, taa, Vertex, VertexLayout, DEPTH_FORMAT, HDR_FORMAT, SEA_MASK_FORMAT,
};

/// Of a cascade's depth, 430 to 870 m: 5 to 10 cm, a deck being no thicker.
pub(crate) const SUN_CASTER_MOST: f32 = 1.1e-4;

/// The bind group layouts the scene's passes share (frame: group 0, material: group 1).
#[derive(Clone)]
pub(crate) struct Layouts {
    pub frame: wgpu::BindGroupLayout,
    pub material: wgpu::BindGroupLayout,
    pub shadow: wgpu::BindGroupLayout,
    pub clear: wgpu::BindGroupLayout,
}

impl Layouts {
    pub fn new(device: &wgpu::Device) -> Layouts {
        let vs_fs = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let frame_layout = frame_group::layout(device);
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("material"),
            entries: &[
                uniform_entry(0, vs_fs),
                texture_entry(1, wgpu::TextureViewDimension::D2),
                texture_entry(2, wgpu::TextureViewDimension::D2),
                texture_entry(3, wgpu::TextureViewDimension::D2),
                sampler_entry(4, wgpu::SamplerBindingType::Filtering),
                // Its block for the material extension (ADR 0066), or the renderer's zeros.
                uniform_entry(5, wgpu::ShaderStages::FRAGMENT),
                // Its wear's picture (`Wear::map`), or one texel of none, and its sampler.
                texture_entry(6, wgpu::TextureViewDimension::D2),
                sampler_entry(7, wgpu::SamplerBindingType::Filtering),
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX),
                storage_entry(1, wgpu::ShaderStages::VERTEX),
            ],
        });
        // The transparent pass's (ADR 0028): the scene's colour and depth, the foam's picture.
        let clear_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("clear"),
            entries: &[
                texture_entry(0, wgpu::TextureViewDimension::D2),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
                texture_entry(3, wgpu::TextureViewDimension::D2),
                // The ripples (ADR 0312): her water's corners stand by them, its pixels lean.
                wgpu::BindGroupLayoutEntry {
                    visibility: vs_fs,
                    ..texture_entry(4, wgpu::TextureViewDimension::D2Array)
                },
                storage_entry(5, vs_fs),
                texture_entry(6, wgpu::TextureViewDimension::D2),
            ],
        });
        Layouts {
            frame: frame_layout,
            material: material_layout,
            shadow: shadow_layout,
            clear: clear_layout,
        }
    }
}

pub(crate) struct Pipelines {
    pub pbr: wgpu::RenderPipeline,
    pub pbr_depth: wgpu::RenderPipeline,
    pub clear: wgpu::RenderPipeline,
    /// The depth alone of simulated water, before `clear`: what lies behind it is left out.
    pub clear_front: wgpu::RenderPipeline,
    /// Her water's depth, for the sprites drawn after it.
    pub hides: wgpu::RenderPipeline,
    pub sky: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub point_shadow: wgpu::RenderPipeline,
    pub tile_clear: wgpu::RenderPipeline,
}

impl Pipelines {
    /// As `new`, on a thread of its own (ADR 0093) while the rest of a renderer is made.
    pub fn aside(
        device: &wgpu::Device,
        layouts: &Layouts,
        extension: &str,
        beside: Beside,
    ) -> Aside<Pipelines> {
        let (device, layouts) = (device.clone(), layouts.clone());
        let extension = extension.to_string();
        beside.aside("pipelines", move || {
            Pipelines::new(&device, &layouts, &extension, beside)
        })
    }

    /// `extension`: the material extension's file (`wgsl::extension_file`).
    pub fn new(
        device: &wgpu::Device,
        layouts: &Layouts,
        extension: &str,
        beside: Beside,
    ) -> Pipelines {
        // Each up to a second of the compiler's: made side by side where it allows (ADR 0093).
        let (((pbr, pbr_depth), seen_through), (sky, (shadows, tile_clear))) = beside.both(
            || {
                beside.both(
                    || Self::lit(device, layouts, extension, beside),
                    || Self::transparent(device, layouts, extension, beside),
                )
            },
            || {
                beside.both(
                    || Self::sky(device, layouts),
                    || {
                        let shadows = Self::shadows(device, layouts, beside);
                        (shadows, Self::tile_clear(device))
                    },
                )
            },
        );
        let (clear, (clear_front, hides)) = seen_through;
        let (shadow, point_shadow) = shadows;
        Pipelines {
            pbr,
            pbr_depth,
            clear,
            clear_front,
            hides,
            sky,
            shadow,
            point_shadow,
            tile_clear,
        }
    }

    /// The lit pass and its depth prepass: one module, one layout.
    fn lit(
        device: &wgpu::Device,
        layouts: &Layouts,
        extension: &str,
        beside: Beside,
    ) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
        let (frame_layout, material_layout) = (&layouts.frame, &layouts.material);
        let pbr_module = shader_with(device, "pbr", "pbr", extension);
        let pbr_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr"),
            bind_group_layouts: &[Some(frame_layout), Some(material_layout)],
            immediate_size: 0,
        });
        let pbr = || {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("pbr"),
                layout: Some(&pbr_layout),
                vertex: wgpu::VertexState {
                    module: &pbr_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(Vertex::LAYOUT)],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &pbr_module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(HDR_FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pbr_depth = || {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("pbr depth"),
                layout: Some(&pbr_layout),
                vertex: wgpu::VertexState {
                    module: &pbr_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(Vertex::LAYOUT)],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &pbr_module,
                    entry_point: Some("fs_depth"),
                    compilation_options: Default::default(),
                    targets: &[
                        Some(SEA_MASK_FORMAT.into()),
                        Some(screen::NORMAL_FORMAT.into()),
                        Some(taa::VELOCITY_FORMAT.into()),
                    ],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        beside.both(pbr, pbr_depth)
    }

    // ADR 0028: premultiplied, both faces (water culls its own); the other two write depth alone.
    fn transparent(
        device: &wgpu::Device,
        layouts: &Layouts,
        extension: &str,
        beside: Beside,
    ) -> (
        wgpu::RenderPipeline,
        (wgpu::RenderPipeline, wgpu::RenderPipeline),
    ) {
        let (frame_layout, material_layout) = (&layouts.frame, &layouts.material);
        let clear_layout = &layouts.clear;
        let clear_module = shader_with(device, "clear", "clear", extension);
        let clear_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("clear"),
            bind_group_layouts: &[
                Some(frame_layout),
                Some(material_layout),
                Some(clear_layout),
            ],
            immediate_size: 0,
        });
        let premultiplied = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let premultiplied = wgpu::BlendState {
            color: premultiplied,
            alpha: premultiplied,
        };
        // The colour, the cover into TAA's reactive mask, and simulated water's own motion.
        let targets = [
            (HDR_FORMAT, premultiplied),
            (taa::REACTIVE_FORMAT, premultiplied),
            (taa::VELOCITY_FORMAT, wgpu::BlendState::ALPHA_BLENDING),
        ];
        let make = |label, (vertex, fragment), depth_alone: bool, cull_mode| {
            let targets = targets.map(|(format, blend)| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: match depth_alone {
                        true => wgpu::ColorWrites::empty(),
                        false => wgpu::ColorWrites::ALL,
                    },
                })
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&clear_pl),
                vertex: wgpu::VertexState {
                    module: &clear_module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(Vertex::LAYOUT)],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_alone),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &clear_module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // Seen from under, her water is not drawn: it hides nothing.
        let hides = Some(wgpu::Face::Back);
        beside.both(
            || make("clear", ("vs_clear", "fs_clear"), false, None),
            || {
                beside.both(
                    || make("clear front", ("vs_clear", "fs_front"), true, None),
                    || make("hides", ("vs_hides", "fs_hides"), true, hides),
                )
            },
        )
    }

    fn sky(device: &wgpu::Device, layouts: &Layouts) -> wgpu::RenderPipeline {
        let frame_layout = &layouts.frame;
        let sky_module = shader(device, "sky", "sky");
        let sky_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[Some(frame_layout)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&sky_pl),
            vertex: wgpu::VertexState {
                module: &sky_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sky_module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(HDR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// The sun's shadows and the lamps' (cube faces): one module.
    fn shadows(
        device: &wgpu::Device,
        layouts: &Layouts,
        beside: Beside,
    ) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
        let shadow_layout = &layouts.shadow;
        let shadow_module = shader(device, "shadow", "shadow");
        let shadow_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow"),
            bind_group_layouts: &[Some(shadow_layout)],
            immediate_size: 0,
        });
        let shadow = || {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("shadow"),
                layout: Some(&shadow_pl),
                vertex: wgpu::VertexState {
                    module: &shadow_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(Vertex::LAYOUT)],
                },
                primitive: wgpu::PrimitiveState {
                    // Thin geometry (decks, plates) must shadow from both sides.
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: SHADOW_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: SUN_CASTER_MOST,
                    },
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };

        // Cube faces of local lights, drawn into tiles of the atlas.
        let face_layout_tmp = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("point shadow face"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(64),
                    },
                    count: None,
                },
                storage_entry(1, wgpu::ShaderStages::VERTEX),
            ],
        });
        let point_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("point shadow"),
            bind_group_layouts: &[Some(&face_layout_tmp)],
            immediate_size: 0,
        });
        let point_shadow = || {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("point shadow"),
                layout: Some(&point_pl),
                vertex: wgpu::VertexState {
                    module: &shadow_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(Vertex::LAYOUT)],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 4,
                        slope_scale: 2.5,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };
        beside.both(shadow, point_shadow)
    }

    fn tile_clear(device: &wgpu::Device) -> wgpu::RenderPipeline {
        let clear_module = shader(device, "tile clear", "tile_clear");
        let clear_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tile clear"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("tile clear"),
            layout: Some(&clear_pl),
            vertex: wgpu::VertexState {
                module: &clear_module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        })
    }
}

/// The module whose root is the shader file `name`, its imports put in.
pub(crate) fn shader(device: &wgpu::Device, label: &str, name: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(crate::wgsl::source(name).into()),
    })
}

/// As `shader`, with the material extension put in (ADR 0066): pbr, clear, skin_pbr.
pub(crate) fn shader_with(
    device: &wgpu::Device,
    label: &str,
    name: &str,
    extension: &str,
) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(crate::wgsl::source_with(name, extension).into()),
    })
}

pub(crate) fn uniform_entry(binding: u32, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) fn storage_entry(binding: u32, vis: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: vis,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) fn texture_entry(
    binding: u32,
    dim: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn depth_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn sampler_entry(
    binding: u32,
    ty: wgpu::SamplerBindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(ty),
        count: None,
    }
}

pub(crate) fn fullscreen_pipeline(
    device: &wgpu::Device,
    label: &str,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    fs: &str,
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_full_uv"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// In turn on DX12 when wgpu holds the one DXC compiler, which takes a thread at a time (ADR 0093).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Beside(pub bool);

impl Beside {
    pub fn of(ctx: &crate::GpuContext) -> Beside {
        let asked = std::env::var("SHOAL_COMPILE_BESIDE").ok();
        Beside(Self::chosen(
            ctx.adapter.get_info().backend,
            crate::shaders_kept::in_use(),
            asked.as_deref(),
        ))
    }

    fn chosen(backend: wgpu::Backend, a_compiler_a_call: bool, asked: Option<&str>) -> bool {
        match asked.map(str::trim) {
            Some("1") => true,
            Some("0") => false,
            _ => a_compiler_a_call || backend != wgpu::Backend::Dx12,
        }
    }

    /// The first on a thread of its own while the caller makes the second; its panic is carried.
    pub fn both<A: Send, B>(self, a: impl FnOnce() -> A + Send, b: impl FnOnce() -> B) -> (A, B) {
        if !self.0 {
            return (a(), b());
        }
        std::thread::scope(|s| {
            let a = s.spawn(a);
            let b = b();
            let a = a
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            (a, b)
        })
    }

    /// A making begun on a thread of its own, or made here and now.
    pub fn aside<T: Send + 'static>(
        self,
        name: &str,
        make: impl FnOnce() -> T + Send + 'static,
    ) -> Aside<T> {
        if !self.0 {
            return Aside::Made(make());
        }
        let thread = std::thread::Builder::new().name(name.to_string());
        Aside::Making(thread.spawn(make).expect("a thread to make it on"))
    }
}

/// A making begun aside (`Beside::aside`), taken when the caller comes to need it.
pub(crate) enum Aside<T> {
    Made(T),
    Making(std::thread::JoinHandle<T>),
}

impl<T> Aside<T> {
    /// Waited for if not yet made; a panic making it is carried to the caller.
    pub fn take(self) -> T {
        match self {
            Aside::Made(made) => made,
            Aside::Making(making) => {
                let made = making.join();
                made.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_makings_come_back_the_same_side_by_side_and_in_turn() {
        for beside in [Beside(true), Beside(false)] {
            let borrowed = [1, 2, 3];
            let (sum, most) =
                beside.both(|| borrowed.iter().sum::<i32>(), || borrowed.iter().max());
            assert_eq!((sum, most), (6, Some(&3)), "{beside:?}");
            let aside = beside.aside("test", || (1..=10).sum::<u32>());
            assert_eq!(aside.take(), 55, "{beside:?}");
        }
    }

    /// Side by side, the two are on two threads; in turn, both on the caller's.
    #[test]
    fn side_by_side_is_on_another_thread_and_in_turn_is_not() {
        let here = std::thread::current().id();
        let id = || std::thread::current().id();
        let (a, b) = Beside(true).both(id, id);
        assert!(a != here && b == here);
        let (a, b) = Beside(false).both(id, id);
        assert!(a == here && b == here);
        assert!(matches!(Beside(false).aside("test", id), Aside::Made(at) if at == here));
        assert!(Beside(true).aside("test", id).take() != here);
    }

    #[test]
    fn a_panic_beside_or_aside_is_the_callers() {
        let both = std::panic::catch_unwind(|| Beside(true).both(|| panic!("beside"), || 1));
        assert!(both.is_err());
        let aside =
            std::panic::catch_unwind(|| Beside(true).aside("test", || panic!("aside")).take());
        assert!(aside.is_err());
    }

    /// DX12's compiler is not called by two threads unless each has its own, or it is asked.
    #[test]
    fn side_by_side_by_the_backend_and_its_compilers_unless_asked() {
        use wgpu::Backend::{Dx12, Metal, Vulkan};
        let one = |backend, asked| Beside::chosen(backend, false, asked);
        assert!(!one(Dx12, None));
        assert!(one(Vulkan, None) && one(Metal, None));
        assert!(one(Dx12, Some("1")) && !one(Vulkan, Some("0")));
        assert!(!one(Dx12, Some("yes")) && one(Vulkan, Some("")));
        assert!(Beside::chosen(Dx12, true, None) && !Beside::chosen(Dx12, true, Some("0")));
    }
}
