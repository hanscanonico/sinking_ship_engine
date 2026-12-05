//! Camera exposure: fixed EV100, or metered on the GPU each frame (ADR 0002).

use bytemuck::{Pod, Zeroable};

/// How the camera sets its exposure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Exposure {
    /// A fixed EV100 (sunny day ~15, overcast ~12, lit interior ~5-7).
    Fixed { ev100: f32 },
    /// Metered from the frame, kept within [min_ev, max_ev].
    Auto {
        min_ev: f32,
        max_ev: f32,
        /// In stops; positive brightens the image (lowers the EV100 aimed at).
        compensation: f32,
        /// Adaptation rates (1/s) towards a brighter scene and towards a darker one.
        speed_up: f32,
        speed_down: f32,
    },
}

impl Default for Exposure {
    fn default() -> Self {
        Exposure::Auto {
            min_ev: 2.0,
            max_ev: 16.0,
            // The meter puts the average at ~0.1 of white; a stop up reads as daylight
            // through AgX.
            compensation: 1.0,
            speed_up: 3.0,
            speed_down: 1.2,
        }
    }
}

/// The linear factor a fixed EV100 multiplies luminance by (Lagarde: 1 / (1.2 · 2^EV)).
pub fn ev100_to_exposure(ev100: f32) -> f32 {
    1.0 / (1.2 * 2f32.powf(ev100))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeterU {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
}

const MIN_LOG_LUM: f32 = -10.0;
const LOG_RANGE: f32 = 30.0;

pub(crate) struct ExposureGpu {
    /// [linear pre-exposure, EV100, -, -], read by every shader that writes HDR.
    pub state: wgpu::Buffer,
    hist: wgpu::Buffer,
    params: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    build: wgpu::ComputePipeline,
    average: wgpu::ComputePipeline,
    size: (u32, u32),
    /// Adapt at once on the next metered frame (first frame, captures, cuts).
    pub snap: bool,
}

impl ExposureGpu {
    pub fn new(device: &wgpu::Device, hdr: &wgpu::TextureView, w: u32, h: u32) -> Self {
        use wgpu::util::DeviceExt;
        let ev = 13.0f32;
        let state = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("exposure state"),
            contents: bytemuck::cast_slice(&[ev100_to_exposure(ev), ev, 0.0, 0.0]),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
        });
        let hist = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("exposure histogram"),
            contents: &[0u8; 256 * 4],
            usage: wgpu::BufferUsages::STORAGE,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("meter params"),
            size: std::mem::size_of::<MeterU>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cs = wgpu::ShaderStages::COMPUTE;
        let storage_rw = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("exposure"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: cs,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                storage_rw(1),
                storage_rw(2),
                crate::uniform_entry(3, cs),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("exposure"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/exposure.wgsl").into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("exposure"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let build = pipe("build");
        let average = pipe("average");
        let group = Self::group(device, &layout, hdr, &hist, &state, &params);
        Self {
            state,
            hist,
            params,
            layout,
            group,
            build,
            average,
            size: (w, h),
            snap: true,
        }
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        hdr: &wgpu::TextureView,
        hist: &wgpu::Buffer,
        state: &wgpu::Buffer,
        params: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exposure"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(hdr),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: hist.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }

    pub fn resize(&mut self, device: &wgpu::Device, hdr: &wgpu::TextureView, w: u32, h: u32) {
        self.group = Self::group(
            device,
            &self.layout,
            hdr,
            &self.hist,
            &self.state,
            &self.params,
        );
        self.size = (w, h);
    }

    /// Before the frame: a fixed exposure is written from the CPU.
    pub fn begin(&self, queue: &wgpu::Queue, e: &Exposure) {
        if let Exposure::Fixed { ev100 } = *e {
            queue.write_buffer(
                &self.state,
                0,
                bytemuck::cast_slice(&[ev100_to_exposure(ev100), ev100]),
            );
        }
    }

    /// After the HDR target is complete: meter it and adapt for the next frame.
    pub fn meter(
        &mut self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        e: &Exposure,
        dt: f32,
    ) {
        let Exposure::Auto {
            min_ev,
            max_ev,
            compensation,
            speed_up,
            speed_down,
        } = *e
        else {
            return;
        };
        let u = MeterU {
            a: [
                MIN_LOG_LUM,
                LOG_RANGE,
                dt,
                if self.snap { 1.0 } else { 0.0 },
            ],
            b: [min_ev, max_ev, compensation, speed_up],
            c: [speed_down, 0.4, 0.95, 0.0],
        };
        self.snap = false;
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&u));
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("exposure"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.build);
        let (w, h) = (self.size.0.div_ceil(2), self.size.1.div_ceil(2));
        pass.dispatch_workgroups(w.div_ceil(16), h.div_ceil(16), 1);
        pass.set_pipeline(&self.average);
        pass.dispatch_workgroups(1, 1, 1);
    }
}
