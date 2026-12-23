//! Ripples: the waves and foam of water in rooms, stepped on the GPU a deck at a time (ADR 0312).

use std::sync::{Mutex, MutexGuard};

use bytemuck::{Pod, Zeroable};
use glam::{IVec2, Mat4, Vec2, Vec3};

use crate::wakes::turn;

/// Texels a side, and metres a texel: each deck's window reaches 10 m from the eye.
pub(crate) const SIZE: i32 = 512;
pub(crate) const TEXEL: f32 = 0.04;
const MIPS: u32 = 5;
/// Columns a side of what a deck is given by, and `u32`s each.
pub const RIPPLE_COLUMNS: usize = 96;
pub const RIPPLE_WORDS: usize = 3;
/// m/s and metres a column's flow and depth are packed over.
const FLOW_MOST: f32 = 8.0;
const DEPTH_MOST: f32 = 8.0;
/// Decks stepped at once.
pub const RIPPLE_DECKS: usize = 3;
pub const RIPPLE_STIRS: usize = 24;
const STEP: f32 = 1.0 / 60.0;
const STEPS_MOST: usize = 3;
/// Seconds for waves to gather in a window that began at rest.
const GATHERS: f32 = 0.8;
/// Seconds foam's picture is carried before it begins again: further, it shears to smears.
const DRIFTS: f32 = 1.2;
const UNIFORM_STRIDE: u64 = 1024;
const COLUMNS_SIZE: u64 = (RIPPLE_COLUMNS * RIPPLE_COLUMNS * RIPPLE_WORDS * 4) as u64;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// A deck's water by column, `RIPPLE_COLUMNS` a side, x first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RippleDeck {
    /// The same deck keeps its waves from one frame to the next.
    pub key: u64,
    /// x and z of its first column's corner, its floor and its top, in the map's own space.
    pub low: Vec2,
    pub floor: f32,
    pub top: f32,
    /// `ripple_column` each.
    pub columns: Vec<[u32; RIPPLE_WORDS]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RippleMap {
    /// The world to the map's space: y up, its floors flat.
    pub to_local: Mat4,
    /// Metres a column.
    pub column: f32,
    /// The nearest first: past `RIPPLE_DECKS` none is stepped.
    pub decks: Vec<RippleDeck>,
}

/// What stirs the water: world space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RippleStir {
    pub at: Vec3,
    pub radius: f32,
    /// m/s over the water.
    pub going: Vec3,
    /// m/s it drives the face down; under 0, up.
    pub plunge: f32,
    /// Foam made a second, 1 white at once.
    pub foam: f32,
}

/// `insets`: the share of the column walled off on its low x, high x, low z and high z sides.
pub fn ripple_column(
    flow: [f32; 2],
    depth: f32,
    stir: f32,
    foam: f32,
    insets: [f32; 4],
) -> [u32; RIPPLE_WORDS] {
    let way =
        |v: f32| u32::from(((v / FLOW_MOST).clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16);
    let deep = ((depth / DEPTH_MOST).clamp(0.0, 1.0) * 65535.0).round() as u32;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    [
        way(flow[0]) | way(flow[1]) << 16,
        deep | byte(stir) << 16 | byte(foam) << 24,
        insets
            .iter()
            .rev()
            .fold(0, |word, inset| word << 8 | byte(*inset)),
    ]
}

/// A column no water stands in.
pub const RIPPLE_WALL: [u32; RIPPLE_WORDS] = [0, 0, u32::MAX];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct StirU {
    at: [f32; 4],
    going: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RipplesU {
    window: [i32; 4],
    step: [f32; 4],
    bed: [f32; 4],
    drifts: [f32; 4],
    stirs: [StirU; RIPPLE_STIRS],
}

/// The decks' windows as `clear.wgsl` reads them.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct SeenU {
    to_local: [[f32; 4]; 4],
    /// Each window's low corner (x, z), its floor and its top.
    decks: [[f32; 4]; RIPPLE_DECKS],
    /// x how far its waves have gathered, 0 none held; y the share of its foam's first drift.
    gathered: [[f32; 4]; RIPPLE_DECKS],
}

#[derive(Clone, Copy, Debug)]
struct Held {
    key: u64,
    corner: IVec2,
    began: f32,
    /// The clock of its last step.
    stepped: f32,
}

/// How far each of foam's two drifts has run at a clock, 0 to 1: one is whole as the other ends.
fn drifted(clock: f32) -> [f32; 2] {
    [0.0, 0.5].map(|late| (clock / DRIFTS + late).fract())
}

fn first_drifts_share(clock: f32) -> f32 {
    1.0 - (2.0 * drifted(clock)[0] - 1.0).abs()
}

#[derive(Default)]
struct Kept {
    last: Option<f32>,
    owed: f32,
    decks: [Option<Held>; RIPPLE_DECKS],
}

struct DeckGpu {
    /// The state read and its next written, then the other way.
    groups: [wgpu::BindGroup; 2],
    mips: Vec<wgpu::BindGroup>,
}

pub(crate) struct Ripples {
    uniform: wgpu::Buffer,
    seen: wgpu::Buffer,
    columns: wgpu::Buffer,
    decks: Vec<DeckGpu>,
    carry: wgpu::ComputePipeline,
    advance: wgpu::ComputePipeline,
    resolve: wgpu::ComputePipeline,
    from_finest: wgpu::ComputePipeline,
    downsample: wgpu::ComputePipeline,
    face: wgpu::TextureView,
    kept: Mutex<Kept>,
    map: Option<RippleMap>,
    pub stirs: Vec<RippleStir>,
}

/// Which slot each deck is stepped in: the one that holds it, or one no other deck given holds.
fn slots(held: [Option<u64>; RIPPLE_DECKS], keys: &[u64]) -> Vec<usize> {
    let keys = &keys[..keys.len().min(RIPPLE_DECKS)];
    let mut taken = [false; RIPPLE_DECKS];
    let kept: Vec<Option<usize>> = keys
        .iter()
        .map(|key| {
            let slot = held.iter().position(|held| *held == Some(*key))?;
            taken[slot] = true;
            Some(slot)
        })
        .collect();
    kept.into_iter()
        .map(|slot| {
            slot.unwrap_or_else(|| {
                let free = taken.iter().position(|taken| !taken).unwrap_or(0);
                taken[free] = true;
                free
            })
        })
        .collect()
}

impl Ripples {
    pub fn new(device: &wgpu::Device) -> Self {
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let given = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
        let stepped = (RIPPLE_DECKS * STEPS_MOST) as u64;
        let uniform = buffer("ripples", UNIFORM_STRIDE * stepped, given);
        let seen = buffer(
            "ripples seen",
            std::mem::size_of::<SeenU>() as u64,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );
        let columns = buffer(
            "ripples columns",
            COLUMNS_SIZE * RIPPLE_DECKS as u64,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ripples"),
            size: wgpu::Extent3d {
                width: SIZE as u32,
                height: SIZE as u32,
                // Each deck's face, then each one's foam's drifts.
                depth_or_array_layers: 2 * RIPPLE_DECKS as u32,
            },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        let cs = wgpu::ShaderStages::COMPUTE;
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
        let uniform_size = std::mem::size_of::<RipplesU>() as u64;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ripples"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(uniform_size),
                    },
                    ..crate::uniform_entry(0, cs)
                },
                storing(1, true),
                storing(2, false),
                storing(3, true),
                drawn(4),
                storing(5, true),
                storing(6, false),
                drawn(7),
            ],
        });
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ripples mips"),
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
        let part = |buffer, offset, size| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset,
                size: wgpu::BufferSize::new(size),
            })
        };
        let decks = (0..RIPPLE_DECKS)
            .map(|deck| {
                let layer = |layer: usize, mip: u32| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_mip_level: mip,
                        mip_level_count: Some(1),
                        base_array_layer: layer as u32,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                };
                let level = |mip: u32| layer(deck, mip);
                let cells = (SIZE * SIZE) as u64;
                let pair =
                    |label| [0, 1].map(|_| buffer(label, cells * 16, wgpu::BufferUsages::STORAGE));
                let (states, drifts) = (pair("ripples state"), pair("ripples drifts"));
                let (finest, drawn_drifts) = (level(0), layer(RIPPLE_DECKS + deck, 0));
                let groups = [0, 1].map(|read| {
                    let entries = [
                        part(&uniform, 0, uniform_size),
                        states[read].as_entire_binding(),
                        states[1 - read].as_entire_binding(),
                        part(&columns, deck as u64 * COLUMNS_SIZE, COLUMNS_SIZE),
                        wgpu::BindingResource::TextureView(&finest),
                        drifts[read].as_entire_binding(),
                        drifts[1 - read].as_entire_binding(),
                        wgpu::BindingResource::TextureView(&drawn_drifts),
                    ];
                    group(device, "ripples", &layout, entries)
                });
                let mips = (1..MIPS)
                    .map(|mip| {
                        let (finer, coarser) = (level(mip - 1), level(mip));
                        let entries = [&finer, &coarser].map(wgpu::BindingResource::TextureView);
                        group(device, "ripples mip", &mip_layout, entries)
                    })
                    .collect();
                DeckGpu { groups, mips }
            })
            .collect();
        let pipeline = |module: &wgpu::ShaderModule, entry: &str, layout| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let stepper = crate::shader(device, "ripples", "ripples");
        let halver = crate::shader(device, "ripples mips", "ripples_mips");
        Self {
            carry: pipeline(&stepper, "carry", &layout),
            advance: pipeline(&stepper, "advance", &layout),
            resolve: pipeline(&stepper, "resolve", &layout),
            from_finest: pipeline(&halver, "from_finest", &mip_layout),
            downsample: pipeline(&halver, "downsample", &mip_layout),
            uniform,
            seen,
            columns,
            decks,
            face: texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            kept: Mutex::new(Kept::default()),
            map: None,
            stirs: Vec::new(),
        }
    }

    pub fn face(&self) -> &wgpu::TextureView {
        &self.face
    }

    pub fn seen(&self) -> &wgpu::Buffer {
        &self.seen
    }

    /// `fresh`: its columns are not last frame's.
    pub fn set(&mut self, map: Option<&RippleMap>, fresh: bool) {
        match (map, &mut self.map) {
            (Some(map), Some(kept)) if !fresh => kept.to_local = map.to_local,
            (map, kept) => *kept = map.cloned(),
        }
    }

    pub fn forget(&self) {
        self.kept().last = None;
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn uniform_of(&self, map: &RippleMap, deck: &RippleDeck, walked: Walked) -> RipplesU {
        let mut stirs = [StirU::zeroed(); RIPPLE_STIRS];
        let low = walked.corner.as_vec2() * TEXEL;
        let high = low + Vec2::splat(SIZE as f32 * TEXEL);
        let near = self.stirs.iter().filter_map(|stir| {
            let at = map.to_local.transform_point3(stir.at);
            let over = Vec2::new(at.x, at.z);
            let on = (deck.floor - 0.3..deck.top).contains(&at.y)
                && over.cmpge(low).all()
                && over.cmple(high).all();
            on.then(|| (at, map.to_local.transform_vector3(stir.going), stir))
        });
        let mut count = 0;
        for (slot, (at, going, stir)) in stirs.iter_mut().zip(near) {
            slot.at = [at.x, at.z, stir.radius.max(1.5 * TEXEL), stir.plunge];
            slot.going = [going.x, going.z, stir.foam.max(0.0), 0.0];
            count += 1;
        }
        let Walked { corner, shift, .. } = walked;
        let (before, now) = (drifted(walked.before), drifted(walked.clock));
        let on = |k: usize| f32::from(now[k] >= before[k]);
        RipplesU {
            window: [corner.x, corner.y, shift.x, shift.y],
            step: [STEP, walked.shown, count as f32, f32::from(walked.held)],
            bed: [deck.low.x, deck.low.y, 1.0 / map.column, walked.clock],
            drifts: [on(0), on(1), first_drifts_share(walked.clock), 0.0],
            stirs,
        }
    }

    /// Once a frame; a clock that stands still steps nothing, and a sought one starts from rest.
    pub fn simulate(
        &self,
        queue: &wgpu::Queue,
        enc: &mut wgpu::CommandEncoder,
        time: f32,
        eye: Vec3,
        timer: &crate::timing::GpuTimer,
    ) {
        let mut kept = self.kept();
        let now = turn(kept.last, time, kept.owed);
        (kept.last, kept.owed) = (Some(time), now.owed);
        if now.fresh {
            kept.decks = Default::default();
        }
        let mut seen = SeenU::default();
        let given = self.map.as_ref().filter(|map| !map.decks.is_empty());
        let Some(map) = given else {
            kept.decks = Default::default();
            queue.write_buffer(&self.seen, 0, bytemuck::bytes_of(&seen));
            return;
        };
        seen.to_local = map.to_local.to_cols_array_2d();
        let steps = now.steps.min(STEPS_MOST);
        let shown = now.owed / STEP;
        let eye = map.to_local.transform_point3(eye);
        let middle = (Vec2::new(eye.x, eye.z) / TEXEL).floor().as_ivec2() - IVec2::splat(SIZE / 2);
        let keys: Vec<u64> = map.decks.iter().map(|deck| deck.key).collect();
        let slots = slots(kept.decks.map(|held| held.map(|held| held.key)), &keys);
        for slot in (0..RIPPLE_DECKS).filter(|slot| !slots.contains(slot)) {
            kept.decks[slot] = None;
        }

        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ripples"),
            timestamp_writes: timer.compute("ripples"),
        });
        for (deck, &slot) in map.decks.iter().zip(&slots) {
            let held = kept.decks[slot].filter(|held| held.key == deck.key);
            if steps > 0 {
                let words = bytemuck::cast_slice(&deck.columns);
                let most = words.len().min(COLUMNS_SIZE as usize);
                queue.write_buffer(&self.columns, slot as u64 * COLUMNS_SIZE, &words[..most]);
            }
            let mut corner = held.map(|held| held.corner);
            let mut stepped = held.map_or(time, |held| held.stepped);
            for step in 0..steps {
                let clock = time - (steps - 1 - step) as f32 * STEP;
                let walked = Walked {
                    corner: middle,
                    shift: corner.map_or(IVec2::ZERO, |was| middle - was),
                    shown,
                    held: corner.is_some(),
                    before: stepped,
                    clock,
                };
                stepped = clock;
                let u = self.uniform_of(map, deck, walked);
                let offset = ((slot * STEPS_MOST + step) as u64 * UNIFORM_STRIDE) as u32;
                queue.write_buffer(&self.uniform, u64::from(offset), bytemuck::bytes_of(&u));
                let gpu = &self.decks[slot];
                pass.set_pipeline(&self.carry);
                pass.set_bind_group(0, &gpu.groups[0], &[offset]);
                pass.dispatch_workgroups(SIZE as u32 / 8, SIZE as u32 / 8, 1);
                pass.set_pipeline(&self.advance);
                pass.set_bind_group(0, &gpu.groups[1], &[offset]);
                pass.dispatch_workgroups(SIZE as u32 / 16, SIZE as u32 / 16, 1);
                corner = Some(middle);
            }
            let Some(corner) = corner else { continue };
            if steps == 0 {
                // A frame between two steps still moves: the last one is shown further on.
                let walked = Walked {
                    corner,
                    shift: IVec2::ZERO,
                    shown,
                    held: true,
                    before: stepped,
                    clock: stepped,
                };
                let u = self.uniform_of(map, deck, walked);
                let offset = (slot * STEPS_MOST) as u64 * UNIFORM_STRIDE;
                queue.write_buffer(&self.uniform, offset, bytemuck::bytes_of(&u));
            }
            self.show(&mut pass, slot, steps.saturating_sub(1));
            let began = held.map_or(time, |held| held.began);
            kept.decks[slot] = Some(Held {
                key: deck.key,
                corner,
                began,
                stepped,
            });
            let low = corner.as_vec2() * TEXEL;
            let gathered = ((time - began) / GATHERS).clamp(0.0, 1.0);
            seen.decks[slot] = [low.x, low.y, deck.floor, deck.top];
            seen.gathered[slot] = [gathered, first_drifts_share(stepped), 0.0, 0.0];
        }
        drop(pass);
        queue.write_buffer(&self.seen, 0, bytemuck::bytes_of(&seen));
    }

    /// The newest state as the water is drawn from it, and its coarser levels.
    fn show(&self, pass: &mut wgpu::ComputePass<'_>, slot: usize, step: usize) {
        let gpu = &self.decks[slot];
        let offset = ((slot * STEPS_MOST + step) as u64 * UNIFORM_STRIDE) as u32;
        pass.set_pipeline(&self.resolve);
        pass.set_bind_group(0, &gpu.groups[0], &[offset]);
        pass.dispatch_workgroups(SIZE as u32 / 8, SIZE as u32 / 8, 1);
        for (mip, group) in gpu.mips.iter().enumerate() {
            pass.set_pipeline(if mip == 0 {
                &self.from_finest
            } else {
                &self.downsample
            });
            let side = (SIZE as u32 >> (mip + 1)).div_ceil(8);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(side, side, 1);
        }
    }
}

#[derive(Clone, Copy)]
struct Walked {
    corner: IVec2,
    shift: IVec2,
    shown: f32,
    held: bool,
    /// The last step's clock, and this one's.
    before: f32,
    clock: f32,
}

fn group<const N: usize>(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    entries: [wgpu::BindingResource<'_>; N],
) -> wgpu::BindGroup {
    let mut binding = 0;
    let entries = entries.map(|resource| {
        binding += 1;
        wgpu::BindGroupEntry {
            binding: binding - 1,
            resource,
        }
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constant(name: &str) -> f64 {
        let src = crate::wgsl::source("ripples");
        let from = src
            .split_once(&format!("const {name}: f32 = "))
            .expect(name)
            .1;
        from.split_once(';')
            .and_then(|(v, _)| v.parse().ok())
            .expect(name)
    }

    /// The waves' operator by the shader's own polynomial, from a Laplacian's eigenvalue.
    fn rises(of: f64) -> f64 {
        ((constant("WAVES_3") * of + constant("WAVES_2")) * of + constant("WAVES_1")) * of
    }

    #[test]
    fn waves_run_slower_the_shorter_and_near_deep_waters_speed() {
        let speed = |length: f64| {
            let k = std::f64::consts::TAU / length;
            let of = 4.0 * (k * f64::from(TEXEL) * 0.5).sin().powi(2);
            let omega = (9.81 / f64::from(TEXEL) * rises(of)).sqrt();
            (omega / k, (9.81 / k).sqrt())
        };
        for length in [1.0, 0.6, 0.4, 0.25, 0.16, 0.12] {
            let (got, deep) = speed(length);
            assert!(
                (got / deep - 1.0).abs() < 0.3,
                "{length} m: {got} of {deep}"
            );
        }
        assert!(
            speed(0.6).0 > 1.4 * speed(0.16).0,
            "a ring spreads to a train"
        );
    }

    #[test]
    fn a_step_is_stable_whatever_stands_in_the_water() {
        // A Laplacian's eigenvalues lie in 0 to 8 by any walls, and what is made of it keeps them.
        for n in 0..=800 {
            let got = rises(f64::from(n) * 0.01);
            let gain = 9.81 / f64::from(TEXEL) * f64::from(STEP * STEP) * got;
            assert!((0.0..2.0).contains(&gain), "{n}: {gain}");
        }
    }

    #[test]
    fn a_drift_begins_again_only_where_none_of_it_is_seen() {
        for n in 1..2000 {
            let (before, now) = (drifted((n - 1) as f32 * STEP), drifted(n as f32 * STEP));
            let first = first_drifts_share(n as f32 * STEP);
            for (k, share) in [first, 1.0 - first].into_iter().enumerate() {
                if now[k] < before[k] {
                    assert!(share < 2.5 * STEP / DRIFTS, "{n}: {share}");
                }
            }
        }
    }

    #[test]
    fn a_deck_keeps_its_slot_as_others_come_and_go() {
        assert_eq!(slots([None; 3], &[7, 9]), [0, 1]);
        assert_eq!(slots([Some(7), Some(9), None], &[9, 4]), [1, 0]);
        assert_eq!(slots([Some(7), Some(9), None], &[4, 9, 7]), [2, 1, 0]);
        assert_eq!(slots([None; 3], &[1, 2, 3, 4]).len(), RIPPLE_DECKS);
    }

    #[test]
    fn a_column_is_packed_as_the_shader_takes_it_apart() {
        let [flow, water, insets] = ripple_column([1.5, -2.0], 0.5, 1.0, 0.0, [1.0, 0.0, 0.0, 0.2]);
        let way = |bits: u32| f32::from(bits as u16 as i16) / 32767.0 * FLOW_MOST;
        assert!((way(flow) - 1.5).abs() < 1e-3 && (way(flow >> 16) + 2.0).abs() < 1e-3);
        assert!(((water & 0xffff) as f32 / 65535.0 * DEPTH_MOST - 0.5).abs() < 1e-3);
        assert_eq!([(water >> 16) & 0xff, water >> 24], [255, 0]);
        assert_eq!(insets.to_le_bytes(), [255, 0, 0, 51]);
    }

    #[test]
    fn the_uniforms_are_as_the_shaders_read_them() {
        let held = |file: &str, name: &str, size: usize| {
            let src = crate::wgsl::source(file);
            let module = naga::front::wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{file}: {}", e.emit_to_string(&src)));
            let mut types = module.types.iter();
            let (_, ty) = types
                .find(|(_, t)| t.name.as_deref() == Some(name))
                .expect(name);
            assert_eq!(ty.inner.size(module.to_ctx()) as usize, size, "{name}");
        };
        held("ripples", "Ripples", std::mem::size_of::<RipplesU>());
        held("clear", "RipplesSeen", std::mem::size_of::<SeenU>());
        assert!(std::mem::size_of::<RipplesU>() as u64 <= UNIFORM_STRIDE);
        assert!(COLUMNS_SIZE.is_multiple_of(256));
        let (stepper, clear) = (crate::wgsl::source("ripples"), crate::wgsl::source("clear"));
        for line in [
            format!("const RIPPLE_SIZE: i32 = {SIZE};"),
            format!("const RIPPLE_TEXEL: f32 = {TEXEL};"),
        ] {
            assert!(stepper.contains(&line) && clear.contains(&line), "{line}");
        }
        assert!(stepper.contains(&format!("const RIPPLE_STIRS: u32 = {RIPPLE_STIRS}u;")));
        assert!(stepper.contains(&format!("const COLUMNS: i32 = {RIPPLE_COLUMNS};")));
        assert!(stepper.contains(&format!("const FLOW_MOST: f32 = {FLOW_MOST:?};")));
        assert!(stepper.contains(&format!("const DEPTH_MOST: f32 = {DEPTH_MOST:?};")));
        assert!(clear.contains(&format!("const RIPPLE_DECKS: u32 = {RIPPLE_DECKS}u;")));
    }
}
