//! The GPU connection: instance, adapter, device and (when windowed) the surface.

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

impl GpuContext {
    /// Open the discrete GPU. With a `target`, also make a surface on it.
    pub fn new(target: Option<wgpu::SurfaceTarget<'static>>) -> Self {
        // DX12 on Windows (ADR 0001); WGPU_BACKEND=vulkan and the like override it.
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        if cfg!(windows) {
            desc.backends = wgpu::Backends::DX12;
        }
        let instance = wgpu::Instance::new(desc.with_env());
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
            backend: format!("{:?}", ai.backend),
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("shoal"),
            // Baked textures are BC7/BC5 when the GPU takes them (every desktop GPU does).
            required_features: adapter.features() & wgpu::Features::TEXTURE_COMPRESSION_BC,
            required_limits: wgpu::Limits {
                max_storage_buffer_binding_size: 256 << 20,
                ..wgpu::Limits::default()
            },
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
