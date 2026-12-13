//! The room probe's irradiance as nine SH, each a vec4 (ADR 0036, ADR 0004).

const SIZE: u64 = 9 * 16;

pub(crate) struct ProbeSh {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    /// Zeros before a capture.
    pub buffer: wgpu::Buffer,
}

impl ProbeSh {
    /// `raw` is the capture's cube with its box-filtered mips.
    pub fn new(device: &wgpu::Device, raw: &wgpu::TextureView, sampler: &wgpu::Sampler) -> ProbeSh {
        let compute = wgpu::ShaderStages::COMPUTE;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("probe sh"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: compute,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::Cube,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: compute,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("probe sh"),
            size: SIZE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("probe sh"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(raw),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: buffer.as_entire_binding(),
                },
            ],
        });
        let module = crate::shader(device, "probe sh", "probe_sh");
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("probe sh"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("probe sh"),
            layout: Some(&pl),
            module: &module,
            entry_point: Some("cs_sh"),
            compilation_options: Default::default(),
            cache: None,
        });
        ProbeSh {
            pipeline,
            group,
            buffer,
        }
    }

    pub fn encode(&self, enc: &mut wgpu::CommandEncoder, timer: &crate::timing::GpuTimer) {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("probe sh"),
            timestamp_writes: timer.compute("probe sh"),
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
}

#[cfg(test)]
mod tests {
    use crate::probe::PROBE_SIZE;

    /// The mip matches probe_sh.wgsl's, and the texels' solid angles cover the sphere.
    #[test]
    fn the_projection_reads_a_sixteenth_mip_and_covers_the_sphere() {
        let wgsl = include_str!("shaders/probe_sh.wgsl");
        assert!(wgsl.contains("const SH_MIP: f32 = 3.0;"));
        assert!(wgsl.contains("const SH_SIZE: u32 = 16u;"));
        assert_eq!(PROBE_SIZE >> 3, 16);
        const { assert!(crate::PROBE_MIPS > 3) };
        let n = 16u32;
        let mut total = 0.0f64;
        for y in 0..n {
            for x in 0..n {
                let a = |i: u32| (i as f64 + 0.5) / n as f64 * 2.0 - 1.0;
                let (u, v) = (a(x), a(y));
                total += 4.0 / (n * n) as f64 / (1.0 + u * u + v * v).powf(1.5);
            }
        }
        let sphere = 6.0 * total;
        assert!(
            (sphere - 4.0 * std::f64::consts::PI).abs() < 0.002 * 4.0 * std::f64::consts::PI,
            "{sphere}"
        );
    }
}
