//! The passes' shaders and pipelines, and the bind group layouts they share.

use wgpu::WasmNotSend;

use crate::made::{self, Made};
use crate::raster::{self, Raster};
use crate::{
    bind, frame_group, targets, Vertex, VertexLayout, DEPTH_FORMAT, HDR_FORMAT, SEA_MASK_FORMAT,
    SHADOW_FORMAT,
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
        let frame_layout = frame_group::layout(device);
        let material_layout = bind::layout(
            device,
            "material",
            &[
                bind::BOTH.uniform(0),
                bind::FRAGMENT.texture(1, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.texture(2, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.texture(3, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.sampler(4),
                // Its block for the material extension (ADR 0066), or the renderer's zeros.
                bind::FRAGMENT.uniform(5),
                // Its wear's picture (`Wear::map`), or one texel of none, and its sampler.
                bind::FRAGMENT.texture(6, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.sampler(7),
            ],
        );
        let shadow_layout = bind::layout(
            device,
            "shadow",
            &[bind::VERTEX.uniform(0), bind::VERTEX.storage(1)],
        );
        // The transparent pass's (ADR 0028): the scene's colour and depth, the foam's picture.
        let clear_layout = bind::layout(
            device,
            "clear",
            &[
                bind::FRAGMENT.texture(0, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.depth(1, wgpu::TextureViewDimension::D2),
                bind::FRAGMENT.sampler(2),
                bind::FRAGMENT.texture(3, wgpu::TextureViewDimension::D2),
                // The ripples (ADR 0312): her water's corners stand by them, its pixels lean.
                bind::BOTH.texture(4, wgpu::TextureViewDimension::D2Array),
                bind::BOTH.storage(5),
                bind::FRAGMENT.texture(6, wgpu::TextureViewDimension::D2),
            ],
        );
        Layouts {
            frame: frame_layout,
            material: material_layout,
            shadow: shadow_layout,
            clear: clear_layout,
        }
    }
}

pub(crate) struct Pipelines {
    pub pbr: Made,
    pub pbr_depth: Made,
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
    ) -> (Made, Made) {
        let (frame_layout, material_layout) = (&layouts.frame, &layouts.material);
        let module = shader_with(device, "pbr", "pbr", extension);
        let layout = bind::pipeline_layout(device, "pbr", &[frame_layout, material_layout]);
        let (pbr_module, pbr_layout) = (module.clone(), layout.clone());
        let pbr = move |device: &wgpu::Device, constants: &[(&str, f64)]| {
            Raster {
                label: "pbr",
                layout: Some(&pbr_layout),
                module: &pbr_module,
                vertex: "vs",
                corners: &[Some(Vertex::LAYOUT)],
                cull: Some(wgpu::Face::Back),
                depth: Some(raster::depth(
                    DEPTH_FORMAT,
                    false,
                    wgpu::CompareFunction::GreaterEqual,
                )),
                fragment: Some(("fs", &[Some(HDR_FORMAT.into())])),
            }
            .made_with(device, constants)
        };
        let pbr_depth = move |device: &wgpu::Device, constants: &[(&str, f64)]| {
            Raster {
                label: "pbr depth",
                layout: Some(&layout),
                module: &module,
                vertex: "vs",
                corners: &[Some(Vertex::LAYOUT)],
                cull: Some(wgpu::Face::Back),
                depth: Some(raster::depth(
                    DEPTH_FORMAT,
                    true,
                    wgpu::CompareFunction::Greater,
                )),
                fragment: Some((
                    "fs_depth",
                    &[
                        Some(SEA_MASK_FORMAT.into()),
                        Some(targets::NORMAL_FORMAT.into()),
                        Some(targets::VELOCITY_FORMAT.into()),
                    ],
                )),
            }
            .made_with(device, constants)
        };
        beside.both(|| Made::new(device, pbr), || Made::new(device, pbr_depth))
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
        let clear_pl = bind::pipeline_layout(
            device,
            "clear",
            &[frame_layout, material_layout, clear_layout],
        );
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
            (targets::REACTIVE_FORMAT, premultiplied),
            (targets::VELOCITY_FORMAT, wgpu::BlendState::ALPHA_BLENDING),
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
            Raster {
                label,
                layout: Some(&clear_pl),
                module: &clear_module,
                vertex,
                corners: &[Some(Vertex::LAYOUT)],
                cull: cull_mode,
                depth: Some(raster::depth(
                    DEPTH_FORMAT,
                    depth_alone,
                    wgpu::CompareFunction::GreaterEqual,
                )),
                fragment: Some((fragment, &targets)),
            }
            .made(device)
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
        let sky_pl = bind::pipeline_layout(device, "sky", &[frame_layout]);
        Raster {
            label: "sky",
            layout: Some(&sky_pl),
            module: &sky_module,
            vertex: "vs",
            corners: &[],
            cull: None,
            depth: Some(raster::depth(
                DEPTH_FORMAT,
                false,
                wgpu::CompareFunction::GreaterEqual,
            )),
            fragment: Some(("fs", &[Some(HDR_FORMAT.into())])),
        }
        .made(device)
    }

    /// The sun's shadows and the lamps' (cube faces): one module.
    fn shadows(
        device: &wgpu::Device,
        layouts: &Layouts,
        beside: Beside,
    ) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
        let shadow_layout = &layouts.shadow;
        let shadow_module = shader(device, "shadow", "shadow");
        let shadow_pl = bind::pipeline_layout(device, "shadow", &[shadow_layout]);
        let shadow = || {
            Raster {
                label: "shadow",
                layout: Some(&shadow_pl),
                module: &shadow_module,
                vertex: "vs",
                corners: &[Some(Vertex::LAYOUT)],
                // Thin geometry (decks, plates) must shadow from both sides.
                cull: None,
                depth: Some(wgpu::DepthStencilState {
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: SUN_CASTER_MOST,
                    },
                    ..raster::depth(SHADOW_FORMAT, true, wgpu::CompareFunction::LessEqual)
                }),
                fragment: None,
            }
            .made(device)
        };

        // Cube faces of local lights, drawn into tiles of the atlas.
        let face_layout_tmp = bind::layout(
            device,
            "point shadow face",
            &[bind::VERTEX.stepped(0, 64), bind::VERTEX.storage(1)],
        );
        let point_pl = bind::pipeline_layout(device, "point shadow", &[&face_layout_tmp]);
        let point_shadow = || {
            Raster {
                label: "point shadow",
                layout: Some(&point_pl),
                module: &shadow_module,
                vertex: "vs",
                corners: &[Some(Vertex::LAYOUT)],
                cull: None,
                depth: Some(raster::shadow_depth(4, 2.5)),
                fragment: None,
            }
            .made(device)
        };
        beside.both(shadow, point_shadow)
    }

    fn tile_clear(device: &wgpu::Device) -> wgpu::RenderPipeline {
        let clear_module = shader(device, "tile clear", "tile_clear");
        let clear_pl = bind::pipeline_layout(device, "tile clear", &[]);
        Raster {
            label: "tile clear",
            layout: Some(&clear_pl),
            module: &clear_module,
            vertex: "vs",
            corners: &[],
            cull: None,
            depth: Some(raster::depth(
                wgpu::TextureFormat::Depth32Float,
                true,
                wgpu::CompareFunction::Always,
            )),
            fragment: None,
        }
        .made(device)
    }
}

/// The module whose root is the shader file `name`, its imports put in.
pub(crate) fn shader(device: &wgpu::Device, label: &str, name: &str) -> wgpu::ShaderModule {
    module(device, label, crate::wgsl::source(name))
}

fn module(device: &wgpu::Device, label: &str, mut source: String) -> wgpu::ShaderModule {
    if cfg!(target_family = "wasm") {
        // A browser refuses a slope taken in a branch, which naga lets by: drawn as on a desktop.
        source.insert_str(0, "diagnostic(off, derivative_uniformity);\n");
    }
    let desc = wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    };
    // On Metal a counter kept in every loop is dear (ADR 0606).
    let checks = wgpu::ShaderRuntimeChecks {
        force_loop_bounding: !made::pays(device),
        ..wgpu::ShaderRuntimeChecks::checked()
    };
    // SAFETY: every loop in our shaders ends, by a count or a value stepped towards its end.
    unsafe { device.create_shader_module_trusted(desc, checks) }
}

/// As `shader`, with the material extension put in (ADR 0066): pbr, clear, skin_pbr.
pub(crate) fn shader_with(
    device: &wgpu::Device,
    label: &str,
    name: &str,
    extension: &str,
) -> wgpu::ShaderModule {
    module(device, label, crate::wgsl::source_with(name, extension))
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
    Raster {
        label,
        layout: Some(layout),
        module,
        vertex: "vs_full_uv",
        corners: &[],
        cull: None,
        depth: None,
        fragment: Some((
            fs,
            &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        )),
    }
    .made(device)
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
            _ if backend == wgpu::Backend::BrowserWebGpu => false,
            _ => a_compiler_a_call || backend != wgpu::Backend::Dx12,
        }
    }

    /// The first on a thread of its own while the caller makes the second; its panic is carried.
    pub fn both<A: WasmNotSend, B>(
        self,
        a: impl FnOnce() -> A + WasmNotSend,
        b: impl FnOnce() -> B,
    ) -> (A, B) {
        if !self.0 {
            return (a(), b());
        }
        #[cfg(target_family = "wasm")]
        unreachable!("a browser's GPU is one worker's");
        #[cfg(not(target_family = "wasm"))]
        shoal_os::thread::scope(|s| {
            let a = s.spawn(a);
            let b = b();
            let a = a
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            (a, b)
        })
    }

    /// A making begun on a thread of its own, or made here and now.
    #[cfg_attr(
        target_family = "wasm",
        expect(unused_variables, reason = "no thread to name")
    )]
    pub fn aside<T: WasmNotSend + 'static>(
        self,
        name: &str,
        make: impl FnOnce() -> T + WasmNotSend + 'static,
    ) -> Aside<T> {
        if !self.0 {
            return Aside::Made(make());
        }
        #[cfg(target_family = "wasm")]
        unreachable!("a browser's GPU is one worker's");
        #[cfg(not(target_family = "wasm"))]
        {
            let thread = shoal_os::thread::Builder::new().name(name.to_string());
            Aside::Making(thread.spawn(make).expect("a thread to make it on"))
        }
    }
}

/// A making begun aside (`Beside::aside`), taken when the caller comes to need it.
pub(crate) enum Aside<T> {
    Made(T),
    #[cfg_attr(
        target_family = "wasm",
        expect(dead_code, reason = "a page makes none aside")
    )]
    Making(shoal_os::thread::JoinHandle<T>),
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
