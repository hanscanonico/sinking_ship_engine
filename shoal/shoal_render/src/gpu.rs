//! The GPU connection: instance, adapter, device and (when windowed) the surface.

use std::sync::{Arc, Mutex};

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

/// Why the GPU could not be opened.
#[derive(Debug)]
pub enum GpuError {
    Surface(wgpu::CreateSurfaceError),
    Adapter(wgpu::RequestAdapterError),
    Device(wgpu::RequestDeviceError),
}

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuError::Surface(e) => write!(f, "no surface could be made on the window: {e}"),
            GpuError::Adapter(e) => write!(f, "no GPU adapter could draw to it: {e}"),
            GpuError::Device(e) => write!(f, "the GPU's device could not be opened: {e}"),
        }
    }
}

impl std::error::Error for GpuError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            GpuError::Surface(e) => Some(e),
            GpuError::Adapter(e) => Some(e),
            GpuError::Device(e) => Some(e),
        }
    }
}

/// How the GPU is opened (ADR 0063): its caller's choice, as Shoal reads no environment of its
/// own (wgpu's `WGPU_*` variables still apply).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuOptions {
    /// The software adapter (WARP on DX12): the renderer on the CPU alone while another process
    /// holds the GPU.
    pub fallback_adapter: bool,
    /// Timestamp queries asked of the device when offered, so its passes can be timed (ADR 0050,
    /// [`RendererConfig::profile`](crate::RendererConfig::profile)'s `gpu`).
    pub timestamps: bool,
}

pub struct GpuContext {
    pub instance: wgpu::Instance,
    /// The instance's flags as made, wgpu's variables applied: whether wgpu checks indirect
    /// draws (ADR 0047).
    pub flags: wgpu::InstanceFlags,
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
    pub fn new(target: Option<wgpu::SurfaceTarget<'static>>) -> Result<Self, GpuError> {
        Self::with_options(target, GpuOptions::default())
    }

    /// [`GpuContext::new`], opened as `options` ask.
    pub fn with_options(
        target: Option<wgpu::SurfaceTarget<'static>>,
        options: GpuOptions,
    ) -> Result<Self, GpuError> {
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
        let flags = desc.flags;
        let instance = wgpu::Instance::new(desc);
        let surface = target
            .map(|t| instance.create_surface(t))
            .transpose()
            .map_err(GpuError::Surface)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            // Optimus laptops: ask for the discrete GPU, never the integrated one.
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface.as_ref(),
            force_fallback_adapter: options.fallback_adapter,
            ..Default::default()
        }))
        .map_err(GpuError::Adapter)?;
        let ai = adapter.get_info();
        let info = GpuInfo {
            name: ai.name.clone(),
            backend: match ai.backend {
                wgpu::Backend::Dx12 => format!("Dx12, {compiler}"),
                other => format!("{other:?}"),
            },
        };
        // Timestamp queries only when asked (ADR 0050).
        let mut features = wanted_features(adapter.features());
        if options.timestamps {
            features |= crate::timing::timing_features(adapter.features());
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("shoal"),
            required_features: features,
            required_limits: required_limits(&adapter.limits()),
            ..Default::default()
        }))
        .map_err(GpuError::Device)?;
        Ok(Self {
            instance,
            flags,
            adapter,
            device,
            queue,
            surface,
            info,
        })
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

/// What has gone wrong with a device for good, once it has: its loss, or an error of the GPU's
/// own (out of memory, internal). Shared with the device's callbacks.
pub(crate) type Failure = Arc<Mutex<Option<String>>>;

/// Watches `device`: its loss and its uncaptured errors are logged, and the first that leaves it
/// unusable is kept in the returned failure. A validation error is a bug in the renderer and
/// panics, as wgpu's own handler does, unless the device has already failed (then it follows).
pub(crate) fn watch(device: &wgpu::Device) -> Failure {
    let failure: Failure = Arc::default();
    let lost = Arc::clone(&failure);
    device.set_device_lost_callback(move |reason, message| {
        let why = format!("the GPU's device was lost ({reason:?}): {message}");
        if reason == wgpu::DeviceLostReason::Destroyed {
            log::info!("{why}");
        } else {
            log::error!("{why}");
        }
        fail(&lost, why);
    });
    let errors = Arc::clone(&failure);
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        let failed = errors.lock().unwrap_or_else(|p| p.into_inner()).is_some();
        if matches!(error, wgpu::Error::Validation { .. }) && !failed {
            log::error!("wgpu validation error: {error}");
            panic!("wgpu error: {error}");
        }
        log::error!("GPU error: {error}");
        fail(&errors, format!("the GPU failed: {error}"));
    }));
    failure
}

/// Keeps the first failure.
fn fail(failure: &Failure, why: String) {
    failure
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get_or_insert(why);
}
