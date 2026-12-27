//! The room probe's irradiance as nine SH, each a vec4 (ADR 0036, ADR 0004).

use crate::bind;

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
        let layout = bind::layout(
            device,
            "probe sh",
            &[
                bind::COMPUTE.texture(0, wgpu::TextureViewDimension::Cube),
                bind::COMPUTE.sampler(1),
                bind::COMPUTE.written(2),
            ],
        );
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("probe sh"),
            size: SIZE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        let group = bind::group(
            device,
            "probe sh",
            &layout,
            &[
                bind::view(0, raw),
                bind::sampler(1, sampler),
                bind::whole(2, &buffer),
            ],
        );
        let module = crate::shader(device, "probe sh", "probe_sh");
        let pl = bind::pipeline_layout(device, "probe sh", &[&layout]);
        let pipeline =
            crate::pipelines::compute_pipeline(device, "probe sh", &pl, &module, "cs_sh");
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
