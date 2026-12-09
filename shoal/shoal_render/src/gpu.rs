//! The GPU connection: instance, adapter, device and (when windowed) the surface.

/// Sampled textures a shader stage may bind. A lit fragment's layout holds 16 (its material's,
/// the shadows, the probe, the screen's indirect light, ADR 0036, the air's tables and volumes,
/// ADR 0035, and the shadows' blue noise, ADR 0037), the transparent pass's 18 with the scene's
/// colour and depth, over wgpu's default of 16; every desktop GPU takes many more (D3D12 at least 64, Vulkan on NVIDIA
/// about a million).
pub const SAMPLED_TEXTURES_PER_STAGE: u32 = 32;

/// The limits the renderer asks of a device whose adapter offers `offered`: wgpu's defaults, a
/// larger storage binding, and SAMPLED_TEXTURES_PER_STAGE (or as many as it offers, when fewer:
/// the device opens, and a pipeline over them says so).
pub fn required_limits(offered: &wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits {
        max_storage_buffer_binding_size: 256 << 20,
        max_sampled_textures_per_shader_stage: SAMPLED_TEXTURES_PER_STAGE
            .min(offered.max_sampled_textures_per_shader_stage),
        ..wgpu::Limits::default()
    }
}

/// The optional features the renderer asks of a device whose adapter offers `offered`: BC
/// textures (baked textures are BC7/BC5 when the GPU takes them; every desktop GPU does), and a
/// first instance in indirect draws (the multi-draws of ADR 0047; without it they are drawn one
/// by one).
pub fn wanted_features(offered: wgpu::Features) -> wgpu::Features {
    offered & (wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::INDIRECT_FIRST_INSTANCE)
}

/// What was opened, for logs and benchmarks.
#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub backend: String,
}

pub struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: Option<wgpu::Surface<'static>>,
    pub info: GpuInfo,
}

/// The DX12 shader compiler (ADR 0053): DXC from `dxcompiler.dll`, beside the executable in a
/// shipped game or in the checkout's `vendor/dxc/`. FXC, wgpu's fallback, takes 40 s over the
/// PBR pipeline that DXC compiles in 1 to 2; this build (gnullvm) cannot link DXC statically.
/// Without the file, wgpu's own search: `dxcompiler.dll` on the DLL path, else FXC.
/// `WGPU_DX12_COMPILER=fxc` (or `dxc`) overrides it.
fn dx12_compiler() -> wgpu::Dx12Compiler {
    let dll = shoal_paths::find(
        "dxcompiler.dll",
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vendor/dxc/dxcompiler.dll"
        ),
    );
    if dll.is_file() {
        wgpu::Dx12Compiler::DynamicDxc {
            dxc_path: dll.to_string_lossy().into_owned(),
        }
    } else {
        wgpu::Dx12Compiler::Auto
    }
}

impl GpuContext {
    /// Open the discrete GPU. With a `target`, also make a surface on it.
    pub fn new(target: Option<wgpu::SurfaceTarget<'static>>) -> Self {
        // DX12 on Windows (ADR 0001); WGPU_BACKEND=vulkan and the like override it.
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        if cfg!(windows) {
            desc.backends = wgpu::Backends::DX12;
        }
        desc.backend_options.dx12.shader_compiler = dx12_compiler();
        let desc = desc.with_env();
        let compiler = match desc.backend_options.dx12.shader_compiler {
            wgpu::Dx12Compiler::Fxc => "FXC",
            wgpu::Dx12Compiler::Auto => "DXC if on PATH, else FXC",
            _ => "DXC",
        };
        let instance = wgpu::Instance::new(desc);
        let surface = target.map(|t| instance.create_surface(t).expect("surface"));
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            // Optimus laptops: ask for the discrete GPU, never the integrated one.
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface.as_ref(),
            // `SHOAL_FALLBACK_ADAPTER=1`: the software adapter (WARP on DX12), to run the
            // renderer on the CPU alone while another process holds the GPU.
            force_fallback_adapter:
                std::env::var_os("SHOAL_FALLBACK_ADAPTER").is_some_and(|v| v != "0"),
            ..Default::default()
        }))
        .expect("no GPU adapter");
        let ai = adapter.get_info();
        let info = GpuInfo {
            name: ai.name.clone(),
            backend: match ai.backend {
                wgpu::Backend::Dx12 => format!("Dx12, {compiler}"),
                other => format!("{other:?}"),
            },
        };
        // `SHOAL_PROFILE=gpu`: timestamp queries too (ADR 0050); not asked otherwise.
        let mut features = wanted_features(adapter.features());
        if crate::timing::wanted() {
            features |= crate::timing::timing_features(adapter.features());
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("shoal"),
            required_features: features,
            required_limits: required_limits(&adapter.limits()),
            ..Default::default()
        }))
        .expect("device");
        Self {
            instance,
            adapter,
            device,
            queue,
            surface,
            info,
        }
    }

    /// The surface's preferred sRGB format (the tonemapper writes linear values).
    pub fn surface_format(&self) -> Option<wgpu::TextureFormat> {
        let s = self.surface.as_ref()?;
        let caps = s.get_capabilities(&self.adapter);
        caps.formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() != *f)
            .or_else(|| caps.formats.first().copied())
    }
}
