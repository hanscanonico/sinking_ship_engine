//! The sea disturbed near the eye: a window of waves and foam stepped on the GPU (ADR 0167).

use std::sync::{Mutex, MutexGuard};

use bytemuck::{Pod, Zeroable};
use glam::{IVec2, Vec2, Vec3};

/// Texels a side, and metres a texel: the window reaches 32 m from the eye.
pub(crate) const SIZE: i32 = 640;
pub(crate) const TEXEL: f32 = 0.1;
const GROUP: u32 = 16;
const MIPS: u32 = 5;
pub const MAX_STIRS: usize = 48;
/// Seconds a step; a frame takes at most `STEPS_MOST` and lets the rest go.
const STEP: f32 = 1.0 / 60.0;
const STEPS_MOST: usize = 4;
/// Seconds between two frames past which the window starts from rest.
const GAP: f32 = 1.0;
/// Metres over the sea past which nothing on it this small is seen.
const SEEN_FROM: f32 = 60.0;
/// Seconds for her foam to gather in a window that began at rest.
const GATHERS: f32 = 4.0;
/// Seconds after the last stir that the window is still stepped.
const SETTLES: f32 = 25.0;
/// `foam_at`'s drift in `ocean.wgsl`, m/s down the wind.
const DRIFT: f32 = 0.4;
const UNIFORM_STRIDE: u64 = 1792;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// By the larger and the smaller offset (texels): |k| fitted over the whole grid's spectrum.
const KERNEL: [f32; 28] = [
    0.749260, 0.162354, -0.039904, -0.108054, -0.077530, -0.006988, 0.007178, 0.010078, 0.004546,
    -0.003568, -0.005108, -0.005327, -0.004409, -0.002050, -0.001017, 0.000543, 0.000092,
    -0.000393, -0.000515, -0.000469, 0.000206, -0.004134, -0.003822, -0.003054, -0.002836,
    -0.002972, -0.002627, -0.006247,
];

/// Something moving in the sea's face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaStir {
    /// World x and z.
    pub at: Vec2,
    pub radius: f32,
    /// m/s over the sea.
    pub going: Vec2,
    /// m/s it drives the face down; under 0, up.
    pub plunge: f32,
    /// Foam made a second, 1 white at once.
    pub foam: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StirU {
    at: [f32; 4],
    going: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WakesU {
    window: [i32; 4],
    step: [f32; 4],
    drift: [f32; 4],
    stirs: [StirU; MAX_STIRS],
    kernel: [[f32; 4]; 7],
}

/// The window as the sea's shader reads it.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct ViewU {
    /// Its low corner (x, z), 1 / its side (m), and 0 none to 1 its foam gathered.
    at: [f32; 4],
}

#[derive(Default)]
struct Kept {
    last: Option<f32>,
    owed: f32,
    corner: IVec2,
    /// Which of the two states is the newest.
    newest: usize,
    /// The state holds something.
    held: bool,
    /// The clock at the last stir, and when the window was last at rest.
    stirred: f32,
    began: f32,
}

/// What a frame does to the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turn {
    pub steps: usize,
    pub fresh: bool,
    pub owed: f32,
}

/// `last` the clock at the frame before; the window starts from rest after a seek.
pub(crate) fn turn(last: Option<f32>, now: f32, owed: f32) -> Turn {
    let gone = last.map(|last| now - last);
    match gone {
        Some(gone) if (0.0..=GAP).contains(&gone) => {
            let owed = owed + gone;
            let steps = ((owed / STEP) as usize).min(STEPS_MOST);
            Turn {
                steps,
                fresh: false,
                owed: (owed - steps as f32 * STEP).min(STEP),
            }
        }
        _ => Turn {
            steps: 0,
            fresh: true,
            owed: 0.0,
        },
    }
}

fn whole(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

pub(crate) struct Wakes {
    uniform: wgpu::Buffer,
    view_uniform: wgpu::Buffer,
    /// Each reading one state and writing the other.
    groups: [wgpu::BindGroup; 2],
    mips: Vec<wgpu::BindGroup>,
    advance: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    downsample: wgpu::ComputePipeline,
    /// Height, its slopes and foam, every mip.
    face: wgpu::TextureView,
    kept: Mutex<Kept>,
    pub stirs: Vec<SeaStir>,
    pub eye: Vec3,
    pub wind: Vec2,
    pub level: f32,
    /// `OceanSettings::gone` and `going`: the window keeps to the water, not to the world.
    pub gone: Vec2,
    pub going: Vec2,
    pub hull: bool,
}

/// What the solver reads of the sea: `sea_contact.wgsl`'s bindings 34 to 36.
pub(crate) struct SeaRead<'a> {
    pub contact: &'a wgpu::Buffer,
    pub cascades: &'a wgpu::TextureView,
    pub sampler: &'a wgpu::Sampler,
}

impl Wakes {
    pub fn new(device: &wgpu::Device, sea: &SeaRead) -> Self {
        let cells = (SIZE * SIZE) as u64;
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let uniform_use = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let uniform = buffer("wakes", UNIFORM_STRIDE * STEPS_MOST as u64, uniform_use);
        let view_uniform = buffer("wakes window", 16, uniform_use);
        let storage = wgpu::BufferUsages::STORAGE;
        let states = [0, 1].map(|_| buffer("wakes state", cells * 16, storage));
        let foams = [0, 1].map(|_| buffer("wakes foam", cells * 4, storage));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("wakes"),
            size: wgpu::Extent3d {
                width: SIZE as u32,
                height: SIZE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let level = |m: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: m,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };

        let cs = wgpu::ShaderStages::COMPUTE;
        let seen = |entry: wgpu::BindGroupLayoutEntry| wgpu::BindGroupLayoutEntry {
            visibility: cs,
            ..entry
        };
        let storing = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let drawn = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        };
        let stepped = wgpu::BindGroupLayoutEntry {
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<WakesU>() as u64),
            },
            ..crate::uniform_entry(0, cs)
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wakes"),
            entries: &[
                stepped,
                storing(1, true),
                storing(2, false),
                storing(3, true),
                storing(4, false),
                drawn(5),
                crate::uniform_entry(34, cs),
                seen(crate::texture_entry(
                    35,
                    wgpu::TextureViewDimension::D2Array,
                )),
                seen(crate::sampler_entry(
                    36,
                    wgpu::SamplerBindingType::Filtering,
                )),
            ],
        });
        let finest = level(0);
        let groups = [0, 1].map(|read| {
            let write = 1 - read;
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("wakes"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &uniform,
                            offset: 0,
                            size: wgpu::BufferSize::new(std::mem::size_of::<WakesU>() as u64),
                        }),
                    },
                    whole(1, &states[read]),
                    whole(2, &states[write]),
                    whole(3, &foams[read]),
                    whole(4, &foams[write]),
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&finest),
                    },
                    whole(34, sea.contact),
                    wgpu::BindGroupEntry {
                        binding: 35,
                        resource: wgpu::BindingResource::TextureView(sea.cascades),
                    },
                    wgpu::BindGroupEntry {
                        binding: 36,
                        resource: wgpu::BindingResource::Sampler(sea.sampler),
                    },
                ],
            })
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("wakes mips"),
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
                drawn(1),
            ],
        });
        let mips = (1..MIPS)
            .map(|m| {
                let (finer, coarser) = (level(m - 1), level(m));
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("wakes mip"),
                    layout: &mip_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&finer),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&coarser),
                        },
                    ],
                })
            })
            .collect();
        let pipeline = |name: &str, entry: &str, layout: &wgpu::BindGroupLayout| {
            let module = crate::shader(device, name, name);
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(name),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            advance: pipeline("wakes", "advance", &layout),
            resolve: pipeline("wakes", "resolve", &layout),
            downsample: pipeline("wakes_mips", "downsample", &mip_layout),
            uniform,
            view_uniform,
            groups,
            mips,
            face: texture.create_view(&Default::default()),
            kept: Mutex::new(Kept::default()),
            stirs: Vec::new(),
            eye: Vec3::ZERO,
            wind: Vec2::X,
            level: 0.0,
            gone: Vec2::ZERO,
            going: Vec2::ZERO,
            hull: false,
        }
    }

    pub fn face(&self) -> &wgpu::TextureView {
        &self.face
    }

    pub fn window(&self) -> &wgpu::Buffer {
        &self.view_uniform
    }

    pub fn forget(&self) {
        self.kept().last = None;
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn uniform_of(&self, corner: IVec2, shift: IVec2, shown: f32, held: bool) -> WakesU {
        let mut stirs = [StirU::zeroed(); MAX_STIRS];
        let middle = Vec2::new(self.eye.x, self.eye.z);
        let reach = SIZE as f32 * TEXEL * 0.5 + 2.0;
        let mut count = 0;
        let near = |s: &&SeaStir| (s.at - middle).abs().max_element() < reach;
        for (slot, s) in stirs.iter_mut().zip(self.stirs.iter().filter(near)) {
            let (at, going) = (s.at - self.gone, s.going - self.going);
            slot.at = [at.x, at.y, s.radius.max(0.1), s.plunge];
            slot.going = [going.x, going.y, s.foam.max(0.0), 0.0];
            count += 1;
        }
        let mut kernel = [[0.0; 4]; 7];
        for (k, v) in KERNEL.iter().enumerate() {
            kernel[k / 4][k % 4] = *v;
        }
        let drift = self.wind.normalize_or(Vec2::X) * DRIFT;
        WakesU {
            window: [corner.x, corner.y, shift.x, shift.y],
            step: [STEP, shown, count as f32, f32::from(held)],
            drift: [drift.x, drift.y, 0.0, 0.0],
            stirs,
            kernel,
        }
    }

    /// Once a frame, after the sea's cascades are summed; a clock that stands still steps nothing.
    pub fn simulate(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        time: f32,
        timer: &crate::timing::GpuTimer,
    ) {
        let mut kept = self.kept();
        let turn = turn(kept.last, time, kept.owed);
        kept.last = Some(time);
        kept.owed = turn.owed;
        if turn.fresh {
            kept.held = false;
            kept.stirred = f32::NEG_INFINITY;
        }
        if self.hull || !self.stirs.is_empty() {
            kept.stirred = time;
        }
        let idle = time - kept.stirred > SETTLES || self.eye.y - self.level > SEEN_FROM;
        if idle {
            kept.held = false;
        }
        let steps = if idle { 0 } else { turn.steps };
        if !kept.held {
            kept.began = time;
        }
        if steps == 0 && !kept.held {
            queue.write_buffer(&self.view_uniform, 0, bytemuck::bytes_of(&ViewU::default()));
            return;
        }

        let shown = turn.owed / STEP;
        let texels = (Vec2::new(self.eye.x, self.eye.z) - self.gone) / TEXEL;
        let corner = if steps > 0 {
            texels.floor().as_ivec2() - IVec2::splat(SIZE / 2)
        } else {
            kept.corner
        };
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("wakes"),
            timestamp_writes: timer.compute("wakes"),
        });
        let groups = (SIZE as u32).div_ceil(GROUP);
        pass.set_pipeline(&self.advance);
        for k in 0..steps.max(1) {
            let shift = if k == 0 && steps > 0 {
                corner - kept.corner
            } else {
                IVec2::ZERO
            };
            let u = self.uniform_of(corner, shift, shown, kept.held);
            let offset = k as u64 * UNIFORM_STRIDE;
            queue.write_buffer(&self.uniform, offset, bytemuck::bytes_of(&u));
            if steps == 0 {
                break;
            }
            pass.set_bind_group(0, &self.groups[kept.newest], &[offset as u32]);
            pass.dispatch_workgroups(groups, groups, 1);
            kept.newest = 1 - kept.newest;
            kept.corner = corner;
            kept.held = true;
        }
        let last = steps.saturating_sub(1) as u64 * UNIFORM_STRIDE;
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, &self.groups[kept.newest], &[last as u32]);
        pass.dispatch_workgroups(SIZE as u32 / 8, SIZE as u32 / 8, 1);
        pass.set_pipeline(&self.downsample);
        for (m, group) in self.mips.iter().enumerate() {
            let side = (SIZE as u32 >> (m + 1)).div_ceil(8);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(side, side, 1);
        }
        drop(pass);
        // Over 0 from its first step: the shader reads no window at 0.
        let known = ((time - kept.began) / GATHERS).clamp(1e-3, 1.0);
        let low = kept.corner.as_vec2() * TEXEL;
        let view = ViewU {
            at: [low.x, low.y, 1.0 / (SIZE as f32 * TEXEL), known],
        };
        queue.write_buffer(&self.view_uniform, 0, bytemuck::bytes_of(&view));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REACH: i32 = 6;

    fn kernel(x: i32, y: i32) -> f32 {
        let (a, b) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
        KERNEL[(a * (a + 1) / 2 + b) as usize]
    }

    fn over(sum: impl Fn(i32, i32) -> f32) -> f32 {
        (-REACH..=REACH)
            .flat_map(|y| (-REACH..=REACH).map(move |x| (x, y)))
            .map(|(x, y)| sum(x, y))
            .sum()
    }

    #[test]
    fn a_flat_sea_is_left_flat() {
        assert!(over(kernel).abs() < 1e-3, "{}", over(kernel));
    }

    #[test]
    fn waves_run_as_deep_water_has_them() {
        for length in [1.9f32, 1.2, 0.8, 0.5] {
            let k = std::f32::consts::TAU / length * TEXEL;
            let along = over(|x, y| kernel(x, y) * (k * x as f32).cos());
            let skew = over(|x, y| {
                kernel(x, y) * (k * std::f32::consts::FRAC_1_SQRT_2 * (x + y) as f32).cos()
            });
            for got in [along, skew] {
                assert!((got / k - 1.0).abs() < 0.3, "{length} m: {} of k", got / k);
            }
        }
    }

    #[test]
    fn a_step_is_stable_at_every_length() {
        let at = |n: i32| std::f32::consts::PI * n as f32 / 40.0;
        for (kx, ky) in (0..=40).flat_map(|n| (0..=n).map(move |m| (at(n), at(m)))) {
            let got = over(|x, y| kernel(x, y) * (kx * x as f32 + ky * y as f32).cos());
            let gain = 9.81 / TEXEL * STEP * STEP * got;
            assert!((-1e-5..2.0).contains(&gain), "{kx} {ky}: {gain}");
        }
    }

    #[test]
    fn the_clock_alone_steps_it() {
        let rest = turn(None, 5.0, 0.0);
        assert!(rest.fresh && rest.steps == 0, "the first frame");
        assert_eq!(turn(Some(5.0), 5.0, 0.0).steps, 0, "a shot drawn again");
        assert_eq!(turn(Some(5.0), 5.0 + 2.1 * STEP, 0.0).steps, 2);
        assert!(turn(Some(5.0), 4.0, 0.0).fresh, "sought back");
        assert!(turn(Some(5.0), 9.0, 0.0).fresh, "sought on");
        let late = turn(Some(5.0), 5.5, 0.0);
        assert_eq!(late.steps, STEPS_MOST);
        assert!(late.owed <= STEP, "the rest let go");
    }

    #[test]
    fn the_uniform_is_as_the_shader_reads_it() {
        let src = crate::wgsl::source("wakes");
        let module = naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("wakes: {}", e.emit_to_string(&src)));
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Wakes"))
            .expect("struct Wakes");
        let size = std::mem::size_of::<WakesU>();
        assert_eq!(ty.inner.size(module.to_ctx()) as usize, size);
        assert!(size as u64 <= UNIFORM_STRIDE && UNIFORM_STRIDE.is_multiple_of(256));
        assert!(src.contains(&format!("const WAKE_SIZE: i32 = {SIZE};")));
        assert!(src.contains(&format!("const WAKE_TEXEL: f32 = {TEXEL};")));
        assert!(src.contains(&format!("const WAKE_STIRS: u32 = {MAX_STIRS}u;")));
    }
}
