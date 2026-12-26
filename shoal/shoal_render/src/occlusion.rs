//! What stands behind what is drawn, left out of the camera's passes on the GPU (ADR 0559).

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};

use crate::batch::{Batch, DRAW_ARGS_SIZE};
use crate::timing::GpuTimer;

/// Instances to a batch at most: one thread of the GPU goes through each, in order.
pub(crate) const MOST_IN_BATCH: u32 = 16;
const LEVELS_MOST: usize = 16;
const BASE: u32 = 4;
/// Of `drawn`: each its own place, then those drawn first, after, in all.
const LISTS: u64 = 4;
/// Uniform offsets are aligned to this.
const LEVEL_STRIDE: u64 = 256;

/// Which of the camera's batches a pass draws; each has its own stretch of the arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum List {
    /// What last frame's depth would have shown.
    First,
    /// What else this frame's shows, once the first are drawn.
    After,
    All,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct CullU {
    view: [[f32; 4]; 4],
    was_view: [[f32; 4]; 4],
    lens: [f32; 4],
    was_lens: [f32; 4],
    size: [u32; 4],
    levels: [[u32; 4]; LEVELS_MOST],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BatchU {
    ball: [f32; 4],
    start: u32,
    count: u32,
    index_count: u32,
    first_index: u32,
    base_vertex: u32,
    spare: [u32; 3],
}

/// The eye the pyramid was drawn from: its view; its projection's scales, and its near plane.
type Eye = (Mat4, [f32; 3]);

pub(crate) struct Occlusion {
    uniform: wgpu::Buffer,
    /// Read by the camera's vertex stage: an instance's place by its index in a list.
    pub drawn: wgpu::Buffer,
    places: u64,
    batches: wgpu::Buffer,
    args: wgpu::Buffer,
    batches_held: u64,
    pyramid: wgpu::Buffer,
    levels: Vec<[u32; 4]>,
    size: (u32, u32),
    lists_layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::BindGroupLayout,
    lists_group: Option<wgpu::BindGroup>,
    depth_group: wgpu::BindGroup,
    level_offsets: wgpu::Buffer,
    first: wgpu::ComputePipeline,
    after: wgpu::ComputePipeline,
    base: wgpu::ComputePipeline,
    down: wgpu::ComputePipeline,
    /// Last frame's, while the pyramid holds it.
    last: Option<Eye>,
    count: u32,
}

/// Each level's place, width and height, down to a texel; a texel holds all under it.
fn levels_of((width, height): (u32, u32)) -> Vec<[u32; 4]> {
    let (mut w, mut h) = (width.div_ceil(BASE).max(1), height.div_ceil(BASE).max(1));
    let mut levels = vec![[0, w, h, 0]];
    while (w > 1 || h > 1) && levels.len() < LEVELS_MOST {
        let at = levels.last().map_or(0, |[at, w, h, _]| at + w * h);
        (w, h) = (w.div_ceil(2), h.div_ceil(2));
        levels.push([at, w, h, 0]);
    }
    levels
}

/// Those of over `MOST_IN_BATCH` cut into several, drawn one after the other as they were.
pub(crate) fn cut_batches(batches: &mut Vec<Batch>, cut: &mut Vec<Batch>) {
    if batches.iter().all(|b| b.count <= MOST_IN_BATCH) {
        return;
    }
    cut.clear();
    for b in batches.iter() {
        cut.extend((0..b.count).step_by(MOST_IN_BATCH as usize).map(|k| Batch {
            start: b.start + k,
            count: (b.count - k).min(MOST_IN_BATCH),
            ..*b
        }));
    }
    std::mem::swap(batches, cut);
}

impl Occlusion {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        depth: &wgpu::TextureView,
        size: (u32, u32),
        places: u64,
    ) -> Occlusion {
        let compute = wgpu::ShaderStages::COMPUTE;
        let written = |binding| wgpu::BindGroupLayoutEntry {
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            ..crate::storage_entry(binding, compute)
        };
        let lists_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("occlusion lists"),
            entries: &[
                crate::uniform_entry(0, compute),
                crate::storage_entry(1, compute),
                crate::storage_entry(2, compute),
                crate::storage_entry(3, compute),
                written(4),
                written(5),
                written(6),
            ],
        });
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("occlusion depth"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: compute,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    ..crate::uniform_entry(1, compute)
                },
            ],
        });
        let module = crate::shader(device, "occlusion", "occlusion");
        let made = |entry: &str, groups: &[Option<&wgpu::BindGroupLayout>]| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("occlusion"),
                bind_group_layouts: groups,
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let lists = [Some(&lists_layout)];
        let both = [Some(&lists_layout), Some(&depth_layout)];
        let level_offsets = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("occlusion levels"),
            size: LEVEL_STRIDE * LEVELS_MOST as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        for level in 0..LEVELS_MOST as u32 {
            let at = u64::from(level) * LEVEL_STRIDE;
            queue.write_buffer(&level_offsets, at, bytemuck::bytes_of(&[level, 0, 0, 0]));
        }
        let levels = levels_of(size);
        let batches_held = 1024;
        Occlusion {
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("occlusion"),
                size: size_of::<CullU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            drawn: Self::drawn_buffer(device, queue, places),
            places,
            batches: Self::batches_buffer(device, batches_held),
            args: Self::args_buffer(device, batches_held),
            batches_held,
            pyramid: Self::pyramid_buffer(device, &levels),
            levels,
            size,
            first: made("cs_first", &lists),
            after: made("cs_after", &lists),
            base: made("cs_base", &both),
            down: made("cs_down", &both),
            lists_group: None,
            depth_group: Self::depth_group(device, &depth_layout, depth, &level_offsets),
            lists_layout,
            depth_layout,
            level_offsets,
            last: None,
            count: 0,
        }
    }

    /// The first list is each instance's own place: what every pass but the frame's own draws by.
    fn drawn_buffer(device: &wgpu::Device, queue: &wgpu::Queue, places: u64) -> wgpu::Buffer {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("drawn places"),
            size: places * LISTS * 4,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let own: Vec<u32> = (0..places as u32).collect();
        queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&own));
        buffer
    }

    fn batches_buffer(device: &wgpu::Device, held: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("occlusion batches"),
            size: held * size_of::<BatchU>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn args_buffer(device: &wgpu::Device, held: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("occlusion draw arguments"),
            size: held * (LISTS - 1) * DRAW_ARGS_SIZE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
            mapped_at_creation: false,
        })
    }

    fn pyramid_buffer(device: &wgpu::Device, levels: &[[u32; 4]]) -> wgpu::Buffer {
        let texels = levels.last().map_or(1, |[at, w, h, _]| at + w * h);
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("furthest depths"),
            size: u64::from(texels) * 4,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        })
    }

    fn depth_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        depth: &wgpu::TextureView,
        levels: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("occlusion depth"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: levels,
                        offset: 0,
                        size: wgpu::BufferSize::new(16),
                    }),
                },
            ],
        })
    }

    pub fn resize(&mut self, device: &wgpu::Device, depth: &wgpu::TextureView, size: (u32, u32)) {
        self.levels = levels_of(size);
        self.size = size;
        self.pyramid = Self::pyramid_buffer(device, &self.levels);
        self.depth_group =
            Self::depth_group(device, &self.depth_layout, depth, &self.level_offsets);
        self.lists_group = None;
        self.last = None;
    }

    /// The instances' and their last models' buffers were made anew: the frame's group is, after.
    pub fn grow(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, places: u64) {
        self.places = places;
        self.drawn = Self::drawn_buffer(device, queue, places);
        self.lists_group = None;
    }

    /// `batches` as the camera draws them, each with its ball and its mesh's range of indices.
    pub fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (view, proj, near): (Mat4, Mat4, f32),
        (instances, prev_models): (&wgpu::Buffer, &wgpu::Buffer),
        batches: impl ExactSizeIterator<Item = (u32, u32, Vec4, [u32; 3])>,
    ) {
        let count = batches.len() as u64;
        if count > self.batches_held {
            self.batches_held = count.next_power_of_two();
            self.batches = Self::batches_buffer(device, self.batches_held);
            self.args = Self::args_buffer(device, self.batches_held);
            self.lists_group = None;
        }
        self.count = count as u32;
        let size = wgpu::BufferSize::new(count * size_of::<BatchU>() as u64);
        let staged = size.and_then(|size| queue.write_buffer_with(&self.batches, 0, size));
        if let Some(mut staged) = staged {
            let (rows, _) = staged.slice(..).into_chunks::<{ size_of::<BatchU>() }>();
            for (row, (start, count, ball, [index_count, first_index, base_vertex])) in
                rows.into_iter().zip(batches)
            {
                row.write(bytemuck::cast(BatchU {
                    ball: ball.into(),
                    start,
                    count,
                    index_count,
                    first_index,
                    base_vertex,
                    spare: [0; 3],
                }));
            }
        }
        let lens = [proj.x_axis.x, proj.y_axis.y, near];
        let (was_view, was) = self.last.unwrap_or((view, lens));
        let known = f32::from(self.last.is_some());
        let mut levels = [[0; 4]; LEVELS_MOST];
        levels[..self.levels.len()].copy_from_slice(&self.levels);
        let u = CullU {
            view: view.to_cols_array_2d(),
            was_view: was_view.to_cols_array_2d(),
            lens: [lens[0], lens[1], lens[2], 1.0],
            was_lens: [was[0], was[1], was[2], known],
            size: [self.size.0, self.size.1, self.count, self.places as u32],
            levels,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        self.last = Some((view, lens));
        if self.lists_group.is_none() {
            let buffers = [
                &self.uniform,
                instances,
                prev_models,
                &self.batches,
                &self.drawn,
                &self.args,
                &self.pyramid,
            ];
            let entries: Vec<wgpu::BindGroupEntry> = (0..)
                .zip(buffers)
                .map(|(binding, buffer)| wgpu::BindGroupEntry {
                    binding,
                    resource: buffer.as_entire_binding(),
                })
                .collect();
            self.lists_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("occlusion lists"),
                layout: &self.lists_layout,
                entries: &entries,
            }));
        }
    }

    /// The draw arguments, and where in them `list`'s first batch has its own.
    pub fn args(&self, list: List) -> (&wgpu::Buffer, u64) {
        (
            &self.args,
            list as u64 * u64::from(self.count) * DRAW_ARGS_SIZE,
        )
    }

    /// Before the prepass: what to draw first.
    pub fn guess(&self, enc: &mut wgpu::CommandEncoder, timer: &GpuTimer) {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("occlusion guess"),
            timestamp_writes: timer.compute("occlusion guess"),
        });
        pass.set_pipeline(&self.first);
        pass.set_bind_group(0, &self.lists_group, &[]);
        pass.dispatch_workgroups(self.count.div_ceil(64), 1, 1);
    }

    /// After the first are drawn: their depth's pyramid, and what else it does not hide.
    pub fn sift(&self, enc: &mut wgpu::CommandEncoder, timer: &GpuTimer) {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("occlusion sift"),
            timestamp_writes: timer.compute("occlusion sift"),
        });
        pass.set_bind_group(0, &self.lists_group, &[]);
        for (level, [_, w, h, _]) in self.levels.iter().enumerate() {
            pass.set_pipeline(if level == 0 { &self.base } else { &self.down });
            pass.set_bind_group(1, &self.depth_group, &[level as u32 * LEVEL_STRIDE as u32]);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        pass.set_pipeline(&self.after);
        pass.dispatch_workgroups(self.count.div_ceil(64), 1, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MaterialHandle, MeshHandle};

    #[test]
    fn each_level_of_the_pyramid_covers_the_one_under_it() {
        for size in [(1920, 1080), (1, 1), (1281, 719), (7, 4000), (3840, 2160)] {
            let levels = levels_of(size);
            assert!(levels[0][1] * BASE >= size.0 && levels[0][2] * BASE >= size.1);
            for pair in levels.windows(2) {
                let ([at, w, h, _], [next, half, low, _]) = (pair[0], pair[1]);
                assert_eq!(next, at + w * h, "one after the other");
                assert!(half * 2 >= w && low * 2 >= h, "{size:?}: a texel left out");
            }
            assert_eq!(levels.last().map(|l| (l[1], l[2])), Some((1, 1)));
        }
    }

    #[test]
    fn the_shader_has_the_same_numbers() {
        let src = include_str!("shaders/occlusion.wgsl");
        assert!(src.contains(&format!("const LEVELS_MOST: u32 = {LEVELS_MOST}u;")));
        assert!(src.contains(&format!("const BASE: u32 = {BASE}u;")));
        for (list, name) in [
            (List::First, "FIRST"),
            (List::After, "AFTER"),
            (List::All, "ALL"),
        ] {
            assert!(src.contains(&format!("const {name}: u32 = {}u;", list as u32 + 1)));
        }
    }

    #[test]
    fn long_batches_are_cut_in_their_order() {
        let batch = |start, count| Batch {
            mesh: MeshHandle::placeholder(start),
            material: MaterialHandle::placeholder(0),
            start,
            count,
            draw: 0,
            lod: 2,
        };
        let mut batches = vec![batch(0, 3), batch(3, 38), batch(41, 16)];
        cut_batches(&mut batches, &mut Vec::new());
        let cut: Vec<_> = batches
            .iter()
            .map(|b| (b.mesh.index(), b.start, b.count, b.lod))
            .collect();
        let want = [
            (0, 0, 3, 2),
            (3, 3, 16, 2),
            (3, 19, 16, 2),
            (3, 35, 6, 2),
            (41, 41, 16, 2),
        ];
        assert_eq!(cut, want);
    }

    /// `slopes` in the shader: the tangents to a ball from the eye hold every point of it.
    #[test]
    fn a_balls_slopes_hold_it() {
        let slopes = |off: f32, ahead: f32, r: f32| {
            let t = (off * off + ahead * ahead - r * r).max(0.0).sqrt();
            (
                (t * off - r * ahead) / (t * ahead + r * off),
                (t * off + r * ahead) / (t * ahead - r * off),
            )
        };
        for (off, ahead, r) in [(0.0, 5.0, 1.0), (-7.0, 2.0, 1.9), (30.0, 4.0, 3.5)] {
            let (least, most) = slopes(off, ahead, r);
            let around = (0..720).map(|k| (k as f32).to_radians() * 0.5);
            let seen = around.map(|a| (off + r * a.cos()) / (ahead + r * a.sin()));
            let (lo, hi) = seen.fold((f32::MAX, f32::MIN), |(l, h), s| (l.min(s), h.max(s)));
            assert!(least <= lo + 1e-3 && most >= hi - 1e-3);
            assert!(
                (least - lo).abs() < 0.02 * (hi - lo),
                "{least} {lo} {hi} {most}"
            );
        }
    }
}
