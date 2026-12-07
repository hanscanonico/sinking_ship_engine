//! The sea's waves summed on the GPU each frame (ADR 0033): the spectrum made on the CPU
//! (`ocean_spectrum`) uploaded once, then per frame turned on to the sea's clock, summed by an
//! inverse FFT along rows and columns (`ocean_sim.wgsl`), laid into two texture arrays (a layer
//! a cascade) and their mips (`ocean_mips.wgsl`), which the sea's shader samples.

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};

use crate::ocean_spectrum::{self as spec, Spectrum, CASCADES, PATCHES, SIZE};

/// Mip levels of the cascades' textures: 256 texels a side down to 1.
pub(crate) const MIPS: u32 = 9;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SimU {
    a: [f32; 4],
    b: [f32; 4],
    patches: [f32; 4],
}

/// How the frame's sum is made, besides its spectrum: the choppiness, and when the surface
/// foams and how long its foam lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Strengths {
    pub choppiness: f32,
    /// The surface foams where its Jacobian falls under this…
    pub foam_below: f32,
    /// …and is whole this much under it.
    pub foam_width: f32,
    /// Seconds for foam left behind to fade to a third.
    pub foam_fade: f32,
}

/// What is kept between frames on the CPU: the spectrum uploaded, how the next sum is made, and
/// the sea's time of the last one.
#[derive(Default)]
struct Kept {
    spectrum: Option<Arc<Spectrum>>,
    strengths: Option<Strengths>,
    last: Option<f32>,
}

pub(crate) struct OceanSim {
    uniform: wgpu::Buffer,
    spectrum: wgpu::Buffer,
    turns: wgpu::Buffer,
    group: wgpu::BindGroup,
    mips: Vec<wgpu::BindGroup>,
    spectrum_at: wgpu::ComputePipeline,
    fft_rows: wgpu::ComputePipeline,
    fft_cols: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    downsample: wgpu::ComputePipeline,
    /// Displacement (x, height, z) and foam (w), every mip, a layer a cascade.
    pub disp_view: wgpu::TextureView,
    /// Slopes of the height (x, z) and stretch of the sideways shift (∂Dx/∂x, ∂Dz/∂z).
    pub deriv_view: wgpu::TextureView,
    kept: Mutex<Kept>,
}

/// How much of the foam left behind stays after `dt` seconds of the sea's clock: all of it
/// when the clock stands (a shot drawn again is the same), none when it went back or never ran.
pub(crate) fn foam_stays(dt: Option<f32>, fade: f32) -> f32 {
    match dt {
        Some(d) if d >= 0.0 => (-d / fade.max(1e-3)).exp(),
        _ => 0.0,
    }
}

impl OceanSim {
    pub fn new(device: &wgpu::Device) -> Self {
        let texels = (CASCADES * SIZE * SIZE) as u64;
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let uniform = buffer(
            "ocean sim",
            std::mem::size_of::<SimU>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let spectrum = buffer(
            "ocean spectrum",
            texels * 16,
            storage | wgpu::BufferUsages::COPY_DST,
        );
        let turns = buffer(
            "ocean turns",
            texels * 4,
            storage | wgpu::BufferUsages::COPY_DST,
        );
        let fft = buffer("ocean fft", texels * 32, storage);
        let foam = buffer("ocean foam", texels * 4, storage);
        let texture = |label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: SIZE as u32,
                    height: SIZE as u32,
                    depth_or_array_layers: CASCADES as u32,
                },
                mip_level_count: MIPS,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let disp = texture("ocean displacement");
        let deriv = texture("ocean derivatives");
        let level = |t: &wgpu::Texture, m: u32| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: m,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let whole = |t: &wgpu::Texture| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };

        let cs = wgpu::ShaderStages::COMPUTE;
        let buf = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let store = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2Array,
            },
            count: None,
        };
        let read = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            count: None,
        };
        let sim_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocean sim"),
            entries: &[
                crate::uniform_entry(0, cs),
                buf(1, true),
                buf(2, true),
                buf(3, false),
                buf(4, false),
                store(5),
                store(6),
            ],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocean mips"),
            entries: &[read(0), read(1), store(2), store(3)],
        });
        let (disp0, deriv0) = (level(&disp, 0), level(&deriv, 0));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocean sim"),
            layout: &sim_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: spectrum.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: turns.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: fft.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: foam.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&disp0),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&deriv0),
                },
            ],
        });
        let mips = (1..MIPS)
            .map(|m| {
                let views = [
                    level(&disp, m - 1),
                    level(&deriv, m - 1),
                    level(&disp, m),
                    level(&deriv, m),
                ];
                let entries: Vec<wgpu::BindGroupEntry> = views
                    .iter()
                    .enumerate()
                    .map(|(i, v)| wgpu::BindGroupEntry {
                        binding: i as u32,
                        resource: wgpu::BindingResource::TextureView(v),
                    })
                    .collect();
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ocean mip"),
                    layout: &mip_layout,
                    entries: &entries,
                })
            })
            .collect();

        let pipelines = |label: &str, source: &str, layout: &wgpu::BindGroupLayout| {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            move |entry: &str| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pl),
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            }
        };
        let sim = pipelines(
            "ocean sim",
            include_str!("shaders/ocean_sim.wgsl"),
            &sim_layout,
        );
        let mip = pipelines(
            "ocean mips",
            include_str!("shaders/ocean_mips.wgsl"),
            &mip_layout,
        );
        Self {
            uniform,
            spectrum,
            turns,
            group,
            mips,
            spectrum_at: sim("spectrum_at"),
            fft_rows: sim("fft_rows"),
            fft_cols: sim("fft_cols"),
            resolve: sim("resolve"),
            downsample: mip("downsample"),
            disp_view: whole(&disp),
            deriv_view: whole(&deriv),
            kept: Mutex::new(Kept::default()),
        }
    }

    /// Takes the sea to draw: its spectrum is uploaded when it is not the one already there.
    pub fn prepare(&self, queue: &wgpu::Queue, spectrum: Arc<Spectrum>, strengths: Strengths) {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.strengths = Some(strengths);
        if kept
            .spectrum
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, &spectrum))
        {
            return;
        }
        let mut pairs: Vec<[f32; 4]> = Vec::with_capacity(CASCADES * SIZE * SIZE);
        let mut turns: Vec<f32> = Vec::with_capacity(CASCADES * SIZE * SIZE);
        for c in &spectrum.cascades {
            for t in c.gpu_texels() {
                pairs.push([t[0], t[1], t[2], t[3]]);
                turns.push(t[4]);
            }
        }
        queue.write_buffer(&self.spectrum, 0, bytemuck::cast_slice(&pairs));
        queue.write_buffer(&self.turns, 0, bytemuck::cast_slice(&turns));
        kept.spectrum = Some(spectrum);
    }

    /// Records the sea's sum at `time` of its clock into `enc`, once a frame, before the sea
    /// is drawn. Nothing before the first `prepare`.
    pub fn simulate(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        time: f32,
        timer: &crate::timing::GpuTimer,
    ) {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = kept.strengths else {
            return;
        };
        let stays = foam_stays(kept.last.map(|l| time - l), s.foam_fade);
        kept.last = Some(time);
        drop(kept);
        let u = SimU {
            a: [spec::cycle_of(time), s.choppiness, stays, s.foam_below],
            b: [s.foam_width, 0.0, 0.0, 0.0],
            patches: [PATCHES[0], PATCHES[1], PATCHES[2], 0.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));

        let n = SIZE as u32;
        let layers = CASCADES as u32;
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ocean sim"),
            timestamp_writes: timer.compute("ocean sim"),
        });
        let mut laps = timer.laps(&mut pass);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_pipeline(&self.spectrum_at);
        pass.dispatch_workgroups(n / 16, n / 16, layers);
        laps.lap(&mut pass, "ocean sim: spectrum");
        pass.set_pipeline(&self.fft_rows);
        pass.dispatch_workgroups(n, layers, 1);
        pass.set_pipeline(&self.fft_cols);
        pass.dispatch_workgroups(n, layers, 1);
        laps.lap(&mut pass, "ocean sim: fft");
        pass.set_pipeline(&self.resolve);
        pass.dispatch_workgroups(n / 16, n / 16, layers);
        laps.lap(&mut pass, "ocean sim: resolve");
        pass.set_pipeline(&self.downsample);
        for (m, group) in self.mips.iter().enumerate() {
            let side = (n >> (m + 1)).max(1);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(side.div_ceil(8), side.div_ceil(8), layers);
        }
        laps.lap(&mut pass, "ocean sim: mips");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foam_left_behind_fades_with_the_clock_only() {
        assert_eq!(foam_stays(Some(0.0), 2.0), 1.0, "a shot drawn again");
        assert_eq!(foam_stays(None, 2.0), 0.0, "the first sum");
        assert_eq!(foam_stays(Some(-1.0), 2.0), 0.0, "the clock went back");
        let a = foam_stays(Some(1.0 / 60.0), 2.0);
        assert!(a < 1.0 && a > 0.99);
        assert!((foam_stays(Some(2.0), 2.0) - (-1.0f32).exp()).abs() < 1e-6);
    }

    #[test]
    fn the_uniform_is_as_the_shader_reads_it() {
        let src = include_str!("shaders/ocean_sim.wgsl");
        let module = naga::front::wgsl::parse_str(src)
            .unwrap_or_else(|e| panic!("ocean sim: {}", e.emit_to_string(src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Sim"))
            .expect("struct Sim");
        assert_eq!(
            ty.inner.size(module.to_ctx()) as usize,
            std::mem::size_of::<SimU>()
        );
        // The shader's size and the CPU's agree.
        assert!(src.contains(&format!("const SIZE: u32 = {}u;", SIZE)));
        assert!(src.contains(&format!(
            "const LOG_SIZE: u32 = {}u;",
            SIZE.trailing_zeros()
        )));
        assert_eq!(1 << (MIPS - 1), SIZE);
    }
}
