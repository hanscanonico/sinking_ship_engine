use std::sync::{Arc, Mutex};

/// A lit fragment binds 23, the transparent pass 28, over wgpu's default 16 (D3D12 takes 64+).
const SAMPLED_TEXTURES_PER_STAGE: u32 = 32;

/// The frame's group alone gives the vertex stage six, over which a pass adds its own.
const STORAGE_BUFFERS_PER_STAGE: u32 = 12;

/// Pixels: over wgpu's default 8192, a window across three 4K screens ended the game.
const WIDEST_WINDOW: u32 = 16384;

/// Fewer textures when offered fewer: the device opens, and a pipeline over them says so.
pub fn required_limits(offered: &wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits {
        max_storage_buffer_binding_size: 256 << 20,
        max_sampled_textures_per_shader_stage: SAMPLED_TEXTURES_PER_STAGE
            .min(offered.max_sampled_textures_per_shader_stage),
        max_storage_buffers_per_shader_stage: STORAGE_BUFFERS_PER_STAGE
            .min(offered.max_storage_buffers_per_shader_stage),
        max_texture_dimension_2d: WIDEST_WINDOW.min(offered.max_texture_dimension_2d),
        ..wgpu::Limits::default()
    }
}

/// Without a first instance in indirect draws (ADR 0047) batches are drawn one by one.
pub fn wanted_features(offered: wgpu::Features) -> wgpu::Features {
    offered & (wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::INDIRECT_FIRST_INSTANCE)
}

#[derive(Debug, Clone)]
pub struct GpuInfo {
    pub name: String,
    pub backend: String,
}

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

/// The caller's choice, as Shoal reads no environment (ADR 0063); wgpu's `WGPU_*` still apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuOptions {
    /// WARP on DX12: the renderer on the CPU alone while another process holds the GPU.
    pub fallback_adapter: bool,
    /// The integrated GPU of a machine with two, to see the game on a weak one (ADR 0560).
    pub low_power: bool,
    /// ADR 0050.
    pub timestamps: bool,
}

pub struct GpuContext {
    pub instance: wgpu::Instance,
    /// With wgpu's variables applied: whether wgpu checks indirect draws (ADR 0047).
    pub flags: wgpu::InstanceFlags,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: Option<wgpu::Surface<'static>>,
    pub info: GpuInfo,
}

/// DXC if found (ADR 0053: FXC takes 40 s over the PBR pipeline, DXC 1 to 2).
fn dx12_compiler() -> wgpu::Dx12Compiler {
    let dll = shoal_paths::find(
        "dxcompiler.dll",
        shoal_paths::checkout!("/../../vendor/dxc/dxcompiler.dll"),
    );
    if shoal_os::is_file(&dll) {
        #[cfg(windows)]
        let dll = crate::shaders_kept::stand_in(&dll).unwrap_or(dll);
        wgpu::Dx12Compiler::DynamicDxc {
            dxc_path: dll.to_string_lossy().into_owned(),
        }
    } else {
        wgpu::Dx12Compiler::Auto
    }
}

impl GpuContext {
    pub fn new(target: Option<wgpu::SurfaceTarget<'static>>) -> Result<Self, GpuError> {
        Self::with_options(target, GpuOptions::default())
    }

    pub fn with_options(
        target: Option<wgpu::SurfaceTarget<'static>>,
        options: GpuOptions,
    ) -> Result<Self, GpuError> {
        pollster::block_on(Self::open(target, options))
    }

    /// Awaited in a browser, which answers only a worker that is let go.
    pub async fn open(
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
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                // Optimus laptops: the discrete GPU unless the integrated one is asked for.
                power_preference: if options.low_power {
                    wgpu::PowerPreference::LowPower
                } else {
                    wgpu::PowerPreference::HighPerformance
                },
                compatible_surface: surface.as_ref(),
                force_fallback_adapter: options.fallback_adapter,
                ..Default::default()
            })
            .await
            .map_err(GpuError::Adapter)?;
        let ai = adapter.get_info();
        let info = GpuInfo {
            name: ai.name.clone(),
            backend: match ai.backend {
                wgpu::Backend::Dx12 => format!("Dx12, {compiler}"),
                other => format!("{other:?}"),
            },
        };
        let mut features = wanted_features(adapter.features());
        if options.timestamps {
            features |= crate::timing::timing_features(adapter.features());
        }
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("shoal"),
                required_features: features,
                required_limits: required_limits(&adapter.limits()),
                // Blocks of 4 to 64 MB: those of 128 and 256 kept 0.6 GB unused, and drew no faster.
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            })
            .await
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

    /// sRGB: the tonemapper writes linear values.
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

/// A device's loss or its own error (out of memory, internal), shared with its callbacks.
pub(crate) type Failure = Arc<Mutex<Option<String>>>;

/// A validation error panics (a renderer bug) unless the device has already failed.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_over_three_screens_is_drawn_where_the_gpu_can() {
        let offered = |widest| wgpu::Limits {
            max_texture_dimension_2d: widest,
            ..wgpu::Limits::default()
        };
        for (widest, asked) in [(16384, 16384), (32768, 16384), (8192, 8192)] {
            let asks = required_limits(&offered(widest));
            assert_eq!(asks.max_texture_dimension_2d, asked);
        }
    }
}
