//! Batching's parts (ADR 0040, 0044, 0051).

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

use crate::{cull, lod, DrawItem, MaterialHandle, MeshHandle, SkinnedMeshHandle, Wet};

/// The draw arguments' buffer is ADR 0047's.
pub(crate) struct Instances {
    pub buffer: wgpu::Buffer,
    pub capacity: u64,
    /// Indexed by `Batch::draw`.
    pub draw_args: wgpu::Buffer,
    pub draw_args_capacity: u64,
}

impl Instances {
    pub fn new(device: &wgpu::Device) -> Instances {
        Instances {
            buffer: Self::instance_buffer(device, 1024),
            capacity: 1024,
            draw_args: Self::draw_args_buffer(device, 1024),
            draw_args_capacity: 1024,
        }
    }

    pub fn draw_args_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("draw arguments"),
            size: capacity * DRAW_ARGS_SIZE,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub fn instance_buffer(device: &wgpu::Device, capacity: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: capacity * std::mem::size_of::<InstanceU>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
}

pub(crate) struct Prepared {
    pub(crate) main: Vec<Batch>,
    pub(crate) shadow: Vec<Vec<Batch>>,
    pub(crate) faces: Vec<Vec<Batch>>,
    pub(crate) skin: Vec<SkinBatch>,
    /// Whom each of the faces sees, where a lamp holds people; no lists at all where none does.
    pub(crate) people: Vec<Vec<Stood>>,
    /// Back to front (ADR 0028).
    pub(crate) clear: Vec<Batch>,
    /// Some of them is water, which reads the scene behind it (the colour copy).
    pub(crate) refracts: bool,
    /// Someone's hair has edges to blend (`Shading::fringed`).
    pub(crate) fringed: bool,
    /// `main` is drawn by `Occlusion`'s lists.
    pub(crate) culls: bool,
}

pub(crate) struct SkinBatch {
    pub(crate) mesh: SkinnedMeshHandle,
    pub(crate) material: MaterialHandle,
    pub(crate) start: u32,
    pub(crate) count: u32,
    /// The passes that see any of them, as `Seen::mask`'s.
    pub(crate) seen: u8,
    /// Every `LAYER_*` bit they have.
    pub(crate) layers: u32,
}

impl SkinBatch {
    /// `pass` 0 is the camera's, 1 + c cascade c's.
    pub(crate) fn is_seen(&self, pass: usize) -> bool {
        self.seen & (1 << pass) != 0
    }
}

/// A skinned mesh that casts, its instance and the ball that holds it, in the world.
#[derive(Clone, Copy)]
pub(crate) struct Stood {
    pub(crate) mesh: SkinnedMeshHandle,
    pub(crate) instance: u32,
    pub(crate) ball: Vec4,
}

pub(crate) struct Batch {
    pub(crate) mesh: MeshHandle,
    pub(crate) material: MaterialHandle,
    pub(crate) start: u32,
    pub(crate) count: u32,
    /// In `Renderer::draw_args`, a pass's batches in a row: one multi-draw (ADR 0047).
    pub(crate) draw: u32,
    /// ADR 0051: 0 the mesh as added.
    pub(crate) lod: u8,
    /// Every `LAYER_*` bit its instances have, told of the camera's alone.
    pub(crate) layers: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct InstanceU {
    pub(crate) model: [[f32; 4]; 4],
    pub(crate) normal: [[f32; 4]; 4],
}

pub(crate) const INSTANCE_SIZE: usize = std::mem::size_of::<InstanceU>();
/// `wgpu::util::DrawIndexedIndirectArgs`.
pub(crate) const DRAW_ARGS_SIZE: u64 = 20;
pub(crate) const INSTANCES_PER_UPLOAD_JOB: usize = 4096;
/// The first half of an instance, all a shadow pass reads of it.
pub(crate) const MODEL_SIZE: usize = std::mem::size_of::<[[f32; 4]; 4]>();
pub(crate) const SEEN_PER_JOB: usize = 1024;

/// Mask bits beside the passes' (bit 0 the camera, bit 1 + c cascade c).
pub(crate) const CASTS: u8 = 0x80;
pub(crate) const SEEN_CLEAR: u8 = 0x20;
pub(crate) const WATER: u8 = 0x40;

/// A material slot's generation and, while it holds one, (casts, seen through, water).
pub(crate) type Look = (u32, Option<(bool, bool, bool)>);

/// An item after culling, by its place in the batch order.
#[derive(Clone, Copy)]
pub(crate) struct Seen {
    pub(crate) sphere: Vec4,
    pub(crate) mesh: MeshHandle,
    pub(crate) material: MaterialHandle,
    pub(crate) mask: u8,
    /// Drawn at LOD0 by every pass (a wire, ADR 0025: its corners are its axis's offsets).
    pub(crate) fixed: bool,
    /// ADR 0063: seen by no pass, and counted.
    pub(crate) stale: bool,
    pub(crate) layers: u32,
}

impl Seen {
    pub(crate) const NONE: Seen = Seen {
        sphere: Vec4::ZERO,
        mesh: MeshHandle::placeholder(0),
        material: MaterialHandle::placeholder(0),
        mask: 0,
        fixed: false,
        stale: false,
        layers: 0,
    };

    /// Of a layer not drawn from this eye.
    pub(crate) fn hidden(it: &DrawItem) -> Seen {
        Seen {
            mesh: it.mesh,
            material: it.material,
            ..Seen::NONE
        }
    }

    /// `bounds` holds each mesh slot's generation and sphere (none for a removed or empty mesh).
    pub(crate) fn of(
        it: &DrawItem,
        bounds: &[(u32, Option<Vec4>)],
        looks: &[Look],
        cam_f: &cull::Frustum,
        cascade_f: &[cull::Frustum],
    ) -> Seen {
        let (mesh, material) = (it.mesh.key(), it.material.key());
        let drawn = bounds.get(mesh.index as usize);
        let look = looks.get(material.index as usize);
        let held = (
            drawn.filter(|(g, _)| *g == mesh.generation),
            look.filter(|(g, _)| *g == material.generation),
        );
        let unseen = |stale| Seen {
            mesh: it.mesh,
            material: it.material,
            stale,
            ..Seen::NONE
        };
        let (Some(&(_, drawn)), Some(&(_, look))) = held else {
            return unseen(true);
        };
        let (Some(bound), Some((casts, clear, water))) = (drawn, look) else {
            return unseen(false);
        };
        let sphere = cull::world_sphere(bound, &it.transform);
        let mut mask = match (cam_f.sees(sphere), clear) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) if water => SEEN_CLEAR | WATER,
            (true, true) => SEEN_CLEAR,
        };
        if casts {
            mask |= CASTS;
            for (c, f) in cascade_f.iter().enumerate() {
                if f.sees(sphere) {
                    mask |= 2 << c;
                }
            }
        }
        Seen {
            sphere,
            mesh: it.mesh,
            material: it.material,
            mask,
            fixed: it.wire,
            stale: false,
            layers: it.layers,
        }
    }
}

/// Kept from frame to frame for their memory (ADR 0040).
#[derive(Default)]
pub(crate) struct Scratch {
    pub(crate) seen: Vec<Seen>,
    pub(crate) masks: Vec<u8>,
    /// By place in the batch order; last frame's are the motion's.
    pub(crate) models: Vec<[[f32; 4]; 4]>,
    pub(crate) last_models: Vec<[[f32; 4]; 4]>,
    /// By place too, each one's pair, and where it was in last frame's order (`motion`).
    pub(crate) names: Vec<u32>,
    pub(crate) last_names: Vec<u32>,
    pub(crate) before: Vec<u32>,
    /// The camera's pass and each cascade's: their places and batches.
    pub(crate) passes: Vec<(Vec<u32>, Vec<Batch>)>,
    /// `cut_batches`' last list, for its memory.
    pub(crate) cut: Vec<Batch>,
    pub(crate) casters: Vec<u32>,
    /// Each item's (material << 16 | mesh), in the list's order (ADR 0044), and whether it is whole.
    pub(crate) pairs: Vec<u32>,
    pub(crate) narrow: bool,
    pub(crate) sort: SortScratch,
    pub(crate) lookups: Lookups,
    /// As `Profile::encode` prints them.
    pub(crate) encode_marks: Vec<(&'static str, f64)>,
    pub(crate) clear: (Vec<u32>, Vec<Batch>),
    pub(crate) faces: Vec<(Vec<u32>, Vec<Batch>)>,
    /// Each light's casters within its reach.
    pub(crate) near: Vec<Vec<u32>>,
    pub(crate) lights_of: Vec<std::ops::Range<usize>>,
    pub(crate) light_of_face: Vec<u32>,
    /// Every pass's batches in the buffer's order; `Prepared`'s lists come back by `recycle`.
    pub(crate) lists: Vec<Vec<Batch>>,
    pub(crate) shadow_lists: Vec<Vec<Batch>>,
    pub(crate) face_lists: Vec<Vec<Batch>>,
    pub(crate) skin_batches: Vec<SkinBatch>,
    pub(crate) skin_instances: Vec<InstanceU>,
    pub(crate) skin_models: Vec<[[f32; 4]; 4]>,
}

/// The pass's last batch grows when it draws the same mesh, material and level.
pub(crate) fn add_to_batches(
    slots: &mut Vec<u32>,
    batches: &mut Vec<Batch>,
    mesh: MeshHandle,
    material: MaterialHandle,
    lod: u8,
    k: u32,
) {
    slots.push(k);
    let n = slots.len() as u32 - 1;
    match batches.last_mut() {
        Some(b) if b.mesh == mesh && b.material == material && b.lod == lod => b.count += 1,
        _ => batches.push(Batch {
            mesh,
            material,
            start: n,
            count: 1,
            draw: 0,
            lod,
            layers: 0,
        }),
    }
}

pub(crate) fn tell_layers(batches: &mut [Batch], slots: &[u32], seen: &[Seen]) {
    for b in batches {
        let mine = &slots[b.start as usize..(b.start + b.count) as usize];
        b.layers = (mine.iter()).fold(0, |all, &k| all | seen[k as usize].layers);
    }
}

/// LOD0 batched as it comes, coarser levels held till the mesh or material changes (ADR 0051).
pub(crate) struct Gather {
    held: [Vec<u32>; lod::MAX_LEVELS],
    run: Option<(MeshHandle, MaterialHandle)>,
    /// `lod::DEPTH` for a depth-only pass (its levels the depth chain's), else 0.
    chain: u8,
}

impl Gather {
    pub(crate) fn new(chain: u8) -> Gather {
        Gather {
            held: Default::default(),
            run: None,
            chain,
        }
    }

    pub(crate) fn add(
        &mut self,
        slots: &mut Vec<u32>,
        batches: &mut Vec<Batch>,
        s: &Seen,
        level: u8,
        k: u32,
    ) {
        if self.run != Some((s.mesh, s.material)) {
            self.flush(slots, batches);
            self.run = Some((s.mesh, s.material));
        }
        if level == 0 {
            add_to_batches(slots, batches, s.mesh, s.material, self.chain, k);
        } else {
            self.held[level as usize].push(k);
        }
    }

    pub(crate) fn flush(&mut self, slots: &mut Vec<u32>, batches: &mut Vec<Batch>) {
        let Some((mesh, material)) = self.run.take() else {
            return;
        };
        for (level, held) in self.held.iter_mut().enumerate().skip(1) {
            for &k in held.iter() {
                let lod = level as u8 | self.chain;
                add_to_batches(slots, batches, mesh, material, lod, k);
            }
            held.clear();
        }
    }
}

/// ADR 0044.
#[derive(Clone, Copy, Default)]
pub(crate) struct ListKeys {
    /// What tells this list from another.
    pub(crate) hash: u64,
    /// Every handle is under 2^16.
    pub(crate) narrow: bool,
    /// One more than the highest mesh handle.
    pub(crate) meshes: u32,
}

const READ_PER_JOB: usize = 4096;
const HASH_FROM: u64 = 0xcbf2_9ce4_8422_2325;
const HASH_BY: u64 = 0x0000_0100_0000_01b3;

/// Each item's (material << 16 | mesh) into `pairs`, cut to 16 bits each when not narrow.
pub(crate) fn read_list(
    jobs: &shoal_jobs::JobPool,
    items: &[DrawItem],
    pairs: &mut Vec<u32>,
) -> ListKeys {
    pairs.resize(items.len(), 0);
    let mut parts = vec![ListKeys::default(); items.len().div_ceil(READ_PER_JOB)];
    jobs.scope(|s| {
        let stretches = items
            .chunks(READ_PER_JOB)
            .zip(pairs.chunks_mut(READ_PER_JOB));
        for ((items, pairs), part) in stretches.zip(&mut parts) {
            s.spawn(move |_| *part = read_stretch(items, pairs));
        }
    });
    let whole = ListKeys {
        hash: HASH_FROM ^ items.len() as u64,
        narrow: true,
        meshes: 0,
    };
    parts.iter().fold(whole, |all, part| ListKeys {
        hash: (all.hash ^ part.hash).wrapping_mul(HASH_BY),
        narrow: all.narrow && part.narrow,
        meshes: all.meshes.max(part.meshes),
    })
}

/// Generations are hashed too: the motion takes no mesh for one removed from its slot (ADR 0037).
fn read_stretch(items: &[DrawItem], pairs: &mut [u32]) -> ListKeys {
    let (mut hash, mut wide, mut meshes) = (HASH_FROM, 0u32, 0u32);
    for (it, pair) in items.iter().zip(pairs) {
        let (mesh, material) = (it.mesh.key(), it.material.key());
        let slots = (u64::from(material.index) << 32) | u64::from(mesh.index);
        let generations = u64::from(mesh.generation ^ material.generation.rotate_left(16)) << 16;
        hash = (hash ^ slots ^ generations).wrapping_mul(HASH_BY);
        wide |= (mesh.index | material.index) >> 16;
        meshes = meshes.max(mesh.index + 1);
        *pair = (material.index << 16) | (mesh.index & 0xffff);
    }
    ListKeys {
        hash,
        narrow: wide == 0,
        meshes,
    }
}

#[cfg(test)]
pub(crate) fn batch_order(items: &[DrawItem]) -> Vec<u32> {
    let mut pairs = Vec::new();
    let keys = read_list(&shoal_jobs::JobPool::new(1), items, &mut pairs);
    let mut order = Vec::new();
    order_into(items, &keys, &pairs, &mut Default::default(), &mut order);
    order
}

/// Kept: on Windows a fresh crowd-sized list's page faults cost as much as the sort.
#[derive(Default)]
pub(crate) struct SortScratch {
    pub(crate) keys: Vec<u64>,
    pub(crate) spare: Vec<u64>,
    /// This frame's pairs until they are known to be new, and an order being mended.
    pub(crate) read: Vec<u32>,
    pub(crate) mended: Vec<u32>,
}

/// Of a list, the most that may differ from the last and its order be mended, not sorted.
const MENDED: usize = 4;

/// The order of narrow `pairs` from that of `last`: false if they differ in too long a stretch.
pub(crate) fn mend_order(
    (last, order): (&[u32], &[u32]),
    pairs: &[u32],
    mended: &mut Vec<u32>,
) -> bool {
    let same = |(a, b): &(&u32, &u32)| a == b;
    let head = last.iter().zip(pairs).take_while(same).count();
    let backward = last[head..].iter().rev().zip(pairs[head..].iter().rev());
    let tail = backward.take_while(same).count();
    let (gone, new) = (head..last.len() - tail, head..pairs.len() - tail);
    if new.len().max(gone.len()) * MENDED > pairs.len() {
        return false;
    }
    let mut new: Vec<u64> = new
        .map(|i| (u64::from(pairs[i]) << 32) | i as u64)
        .collect();
    new.sort_unstable();
    let mut new = new.into_iter().peekable();
    mended.clear();
    mended.reserve(pairs.len());
    for &i in order {
        let was = i as usize;
        if gone.contains(&was) {
            continue;
        }
        let is = if was < head {
            was
        } else {
            was + pairs.len() - last.len()
        };
        let key = (u64::from(pairs[is]) << 32) | is as u64;
        while let Some(before) = new.next_if(|new| *new < key) {
            mended.push(before as u32);
        }
        mended.push(is as u32);
    }
    mended.extend(new.map(|key| key as u32));
    true
}

/// Radix-sorted 64-bit keys while narrow (ADR 0044), else 128-bit ones compared: the same order.
pub(crate) fn order_into(
    items: &[DrawItem],
    keys: &ListKeys,
    pairs: &[u32],
    sort: &mut SortScratch,
    order: &mut Vec<u32>,
) {
    order.clear();
    if keys.narrow {
        // material * meshes + mesh orders as (material, mesh) does, and is under 2^32.
        let meshes = keys.meshes;
        sort.keys.clear();
        sort.keys.extend(pairs.iter().enumerate().map(|(i, &p)| {
            let high = (p >> 16) * meshes + (p & 0xffff);
            (u64::from(high) << 32) | i as u64
        }));
        radix_sort_high(&mut sort.keys, &mut sort.spare);
        order.extend(sort.keys.iter().map(|k| *k as u32));
    } else {
        let mut keys: Vec<u128> = items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let (material, mesh) = (it.material.index(), it.mesh.index());
                (u128::from(material) << 64) | (u128::from(mesh) << 32) | i as u128
            })
            .collect();
        keys.sort_unstable();
        order.extend(keys.iter().map(|k| *k as u32));
    }
}

/// At most, a pass: its 4,096 counts stay in the cache beside a crowd's 64,000 keys.
pub(crate) const RADIX_BITS: u32 = 12;

/// Stable LSD on the high word; the low words must already rise, so it ends as `sort_unstable`.
pub(crate) fn radix_sort_high(keys: &mut Vec<u64>, spare: &mut Vec<u64>) {
    debug_assert!(keys.windows(2).all(|w| (w[0] as u32) < (w[1] as u32)));
    let n = keys.len();
    let highest = keys.iter().map(|k| k >> 32).max().unwrap_or(0);
    let bits = 64 - highest.leading_zeros();
    if bits == 0 {
        return;
    }
    let passes = bits.div_ceil(RADIX_BITS);
    let width = bits.div_ceil(passes);
    let buckets = 1usize << width;
    let mask = buckets as u64 - 1;
    let mut counts = vec![0u32; buckets * passes as usize];
    for &k in keys.iter() {
        let high = k >> 32;
        for (d, c) in counts.chunks_exact_mut(buckets).enumerate() {
            c[((high >> (width * d as u32)) & mask) as usize] += 1;
        }
    }
    spare.resize(n, 0);
    let mut at = vec![0u32; buckets];
    for (d, c) in counts.chunks_exact(buckets).enumerate() {
        if c.iter().any(|&m| m as usize == n) {
            continue;
        }
        let mut sum = 0;
        for (a, &m) in at.iter_mut().zip(c) {
            *a = sum;
            sum += m;
        }
        let shift = 32 + width * d as u32;
        for &k in keys.iter() {
            let b = ((k >> shift) & mask) as usize;
            spare[at[b] as usize] = k;
            at[b] += 1;
        }
        std::mem::swap(keys, spare);
    }
}

/// By `Flow::over` first (ADR 0055, 0322); ties to the batch order, so every run draws them alike.
pub(crate) fn back_to_front(eye: Vec3, items: impl Iterator<Item = (Vec4, u32, u8)>) -> Vec<u32> {
    let mut far: Vec<(u8, f32, u32)> = items
        .map(|(sphere, k, over)| (over, sphere.truncate().distance_squared(eye), k))
        .collect();
    far.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    far.into_iter().map(|(_, _, k)| k).collect()
}

/// Free column 3: wet amount, layers, wet height, wire; column 0's w: wet against the sea.
pub(crate) fn instance_normal(
    transform: &Mat4,
    layers: u32,
    wet: Wet,
    wire: bool,
) -> [[f32; 4]; 4] {
    let mut normal = transform.inverse().transpose().to_cols_array_2d();
    normal[0][3] = if wet.sea { 1.0 } else { 0.0 };
    normal[3][0] = wet.amount.clamp(0.0, 1.0);
    normal[3][1] = layers as f32;
    normal[3][2] = wet.below.min(1e30);
    normal[3][3] = if wire { 1.0 } else { 0.0 };
    normal
}

/// Refilled each frame.
#[derive(Default)]
pub(crate) struct Lookups {
    /// Generation and (casts a shadow, is seen through, is water).
    pub(crate) looks: Vec<crate::batch::Look>,
    /// `Flow::over`: the higher drawn after the lower.
    pub(crate) overs: Vec<u8>,
    /// None for a removed or empty mesh.
    pub(crate) bounds: Vec<(u32, Option<Vec4>)>,
    /// Pool page (ADR 0047), u32::MAX for own buffers: a page's depth draws are one multi-draw.
    pub(crate) pages: Vec<u32>,
    /// Index count, first index, base vertex, index into `levels` (u32::MAX: LOD0 only; ADR 0051).
    pub(crate) ranges: Vec<[u32; 4]>,
    pub(crate) levels: Vec<[[u32; 2]; 2 * lod::MAX_LEVELS]>,
}

impl Lookups {
    /// Index count, first index and base vertex; nothing of a removed mesh, which culling leaves out.
    pub(crate) fn range_of(&self, b: &Batch) -> [u32; 3] {
        let mesh = self.ranges.get(b.mesh.index() as usize).copied();
        let [mut index_count, mut first_index, base_vertex, at] = mesh.unwrap_or([0; 4]);
        if b.lod != 0 && at != u32::MAX {
            let depth = if b.lod & lod::DEPTH != 0 {
                lod::MAX_LEVELS
            } else {
                0
            };
            [index_count, first_index] =
                self.levels[at as usize][depth + (b.lod & !lod::DEPTH) as usize];
        }
        [index_count, first_index, base_vertex]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_batch_order_is_the_same_narrow_or_wide() {
        let item = |mesh: u32, material: u32| {
            let (mesh, material) = (MeshHandle::placeholder(mesh), material);
            DrawItem::new(mesh, MaterialHandle::placeholder(material), Mat4::IDENTITY)
        };
        let narrow = vec![item(3, 1), item(2, 1), item(9, 0), item(2, 1), item(0, 2)];
        assert_eq!(batch_order(&narrow), vec![2, 1, 3, 0, 4]);
        let mut wide = narrow;
        wide.push(item(1 << 20, 0));
        assert_eq!(batch_order(&wide), vec![2, 5, 1, 3, 0, 4]);
    }

    fn drawn(names: &[(u32, u32)]) -> Vec<DrawItem> {
        let item = |&(mesh, material): &(u32, u32)| {
            let (mesh, material) = (
                MeshHandle::placeholder(mesh),
                MaterialHandle::placeholder(material),
            );
            DrawItem::new(mesh, material, Mat4::IDENTITY)
        };
        names.iter().map(item).collect()
    }

    #[test]
    fn a_mended_order_is_the_sorted_one() {
        let mut seed = 21u64;
        let mut rnd = move |under: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % under as u64) as usize
        };
        let jobs = shoal_jobs::JobPool::new(2);
        let (mut mended_ones, mut sorted_ones) = (0, 0);
        for round in 0..300 {
            let mut named = |count: usize| -> Vec<(u32, u32)> {
                (0..count)
                    .map(|_| (rnd(40) as u32, rnd(12) as u32))
                    .collect()
            };
            let was = named(1 + round * 3);
            let new = named(round % 9);
            let mut is = was.clone();
            let from = rnd(was.len() + 1);
            let gone = rnd(12).min(was.len() - from);
            is.splice(from..from + gone, new);
            let (was, is) = (drawn(&was), drawn(&is));
            let (mut last, mut pairs) = (Vec::new(), Vec::new());
            read_list(&jobs, &was, &mut last);
            read_list(&jobs, &is, &mut pairs);
            let mut mended = Vec::new();
            if mend_order((&last, &batch_order(&was)), &pairs, &mut mended) {
                assert_eq!(mended, batch_order(&is), "round {round}");
                mended_ones += 1;
            } else {
                sorted_ones += 1;
            }
        }
        assert!(
            mended_ones > 250 && sorted_ones > 0,
            "{mended_ones}, {sorted_ones}"
        );
        let mut none = Vec::new();
        assert!(!mend_order((&[], &[]), &[3, 1], &mut none), "a first list");
    }

    #[test]
    fn a_list_is_read_alike_on_any_pool() {
        let names: Vec<(u32, u32)> = (0..9000).map(|k| (k * 7 % 501, k * 3 % 89)).collect();
        let items = drawn(&names);
        let read = |threads| {
            let mut pairs = Vec::new();
            let keys = read_list(&shoal_jobs::JobPool::new(threads), &items, &mut pairs);
            (keys.hash, keys.narrow, keys.meshes, pairs)
        };
        let alone = read(1);
        assert_eq!(alone, read(7));
        assert!(alone.1 && alone.2 == 501);
        let mut other = names;
        other.swap(4095, 4096);
        let hash = read_list(
            &shoal_jobs::JobPool::new(3),
            &drawn(&other),
            &mut Vec::new(),
        )
        .hash;
        assert_ne!(hash, alone.0, "the order is hashed, across stretches too");
    }

    #[test]
    fn the_radix_sort_is_a_comparison_sorts_order() {
        let mut seed = 99u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for (n, high_mask) in [
            (0, 0xffff_ffff),
            (1, 0xffff_ffff),
            (7, 0),
            (5000, 0xffff_ffff),
            (5000, 0x00ff_00ff),
            (5000, 0x0003_0fff),
            (65_000, 0x00ff_ffff),
        ] {
            let keys: Vec<u64> = (0..n as u64)
                .map(|i| ((rnd() & high_mask) << 32) | i)
                .collect();
            let mut sorted = keys.clone();
            sorted.sort_unstable();
            let mut keys = keys;
            radix_sort_high(&mut keys, &mut Vec::new());
            assert_eq!(keys, sorted, "{n} keys under {high_mask:#x}");
        }
    }

    /// `cargo test --release -p shoal_render --lib -- --ignored batch_order_is_timed --nocapture`
    #[test]
    #[ignore = "a benchmark"]
    fn the_batch_order_is_timed() {
        let mut seed = 7u64;
        let mut rnd = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        // In runs of a mesh and paint (a fitting placed again and again) as a ship lists them.
        for longest in [8, 1] {
            let mut items = Vec::new();
            while items.len() < 64_000 {
                let (mesh, material) = ((rnd() % 20_000) as u32, (rnd() % 300) as u32);
                for _ in 0..1 + rnd() % longest {
                    items.push(DrawItem::new(
                        MeshHandle::placeholder(mesh),
                        MaterialHandle::placeholder(material),
                        Mat4::IDENTITY,
                    ));
                }
            }
            let time = |f: &dyn Fn()| {
                let mut ms: Vec<f64> = (0..50)
                    .map(|_| {
                        let t = std::time::Instant::now();
                        f();
                        t.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();
                ms.sort_by(f64::total_cmp);
                ms[25]
            };
            let before = time(&|| {
                std::hint::black_box(before_order(&items));
            });
            let jobs = crate::pool_per_core();
            let kept = std::cell::RefCell::new(Vec::new());
            let read = time(&|| {
                std::hint::black_box(read_list(&jobs, &items, &mut kept.borrow_mut()).meshes);
            });
            let mut pairs = Vec::new();
            let keys = read_list(&jobs, &items, &mut pairs);
            let sort = std::cell::RefCell::new((SortScratch::default(), Vec::new()));
            let sorted = time(&|| {
                let (scratch, order) = &mut *sort.borrow_mut();
                order_into(&items, &keys, &pairs, scratch, order);
            });
            assert_eq!(batch_order(&items), before_order(&items));
            let mut fewer = pairs.clone();
            fewer.drain(50_000..50_006);
            let (_, order) = &mut *sort.borrow_mut();
            let mended = std::cell::RefCell::new(Vec::new());
            let mend = time(&|| {
                assert!(mend_order(
                    (&pairs, order),
                    &fewer,
                    &mut mended.borrow_mut()
                ));
            });
            println!(
                "{} items in runs of 1 to {longest}, median of 50: compared {before:.3} ms; read {read:.3} ms, radix-sorted {sorted:.3} ms, mended {mend:.3} ms",
                items.len()
            );
        }
    }

    /// As it was sorted before ADR 0044.
    fn before_order(items: &[DrawItem]) -> Vec<u32> {
        let mut keys: Vec<u64> = items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                let (material, mesh) = (it.material.index(), it.mesh.index());
                (u64::from(material) << 48) | (u64::from(mesh) << 32) | i as u64
            })
            .collect();
        keys.sort_unstable();
        keys.iter().map(|k| *k as u32).collect()
    }

    /// ADR 0040: a shadow pass's instances are written their model alone.
    #[test]
    fn the_shadow_passes_read_an_instances_model_alone() {
        let src = include_str!("shaders/shadow.wgsl");
        let reads: Vec<&str> = src
            .match_indices("instances[")
            .map(|(at, _)| &src[at..])
            .collect();
        assert!(!reads.is_empty());
        for read in reads {
            assert!(read.starts_with("instances[ii].model "), "{}", &read[..40]);
        }
        assert_eq!(INSTANCE_SIZE, 2 * MODEL_SIZE);
    }

    /// By their spheres' middles; a tie keeps the batch order.
    #[test]
    fn see_through_items_are_drawn_back_to_front() {
        let eye = Vec3::new(0.0, 1.0, 0.0);
        let at = |x: f32, r: f32| Vec4::new(x, 1.0, 0.0, r);
        let items = [
            (at(2.0, 9.0), 0, 0),
            (at(-8.0, 0.1), 1, 0),
            (at(5.0, 1.0), 2, 0),
            (at(-2.0, 0.5), 3, 0),
        ];
        assert_eq!(back_to_front(eye, items.into_iter()), vec![1, 2, 0, 3]);
        assert!(back_to_front(eye, std::iter::empty()).is_empty());
        // However far, a fall after all the water it lands in, and froth after both.
        let frothed = [
            (at(0.5, 1.0), 0, 0),
            (at(9.0, 0.5), 1, 2),
            (at(-4.0, 9.0), 2, 0),
            (at(1.0, 0.5), 3, 2),
            (at(-9.5, 0.5), 4, 1),
        ];
        let drawn = back_to_front(eye, frothed.into_iter());
        assert_eq!(drawn, vec![2, 0, 4, 1, 3]);
    }

    #[test]
    fn an_instance_carries_its_layers_wetness_and_wire_beside_its_normal_matrix() {
        let model = Mat4::from_scale_rotation_translation(
            Vec3::new(1.0, 2.0, 0.5),
            glam::Quat::from_rotation_y(0.7),
            Vec3::new(3.0, -1.0, 4.0),
        );
        let wet = Wet {
            amount: 0.8,
            below: 0.6,
            sea: false,
        };
        let normal = Mat4::from_cols_array_2d(&instance_normal(&model, 6, wet, true));
        let n = Vec3::new(0.3, 0.9, -0.2).normalize();
        let want = model.inverse().transpose().transform_vector3(n);
        assert!(normal.transform_vector3(n).abs_diff_eq(want, 1e-5));
        assert_eq!(normal.w_axis, Vec4::new(0.8, 6.0, 0.6, 1.0));
        assert_eq!(normal.x_axis.w, 0.0, "not wet against the sea");
        // Wet against the sea: flagged in column 0's w, the normals turned as before.
        let sea = instance_normal(&model, 1, Wet::sea(1.0, 0.6), false);
        assert_eq!(sea[0][3], 1.0);
        assert_eq!((sea[3][0], sea[3][2]), (1.0, 0.6));
        let normal = Mat4::from_cols_array_2d(&sea);
        assert!(normal.transform_vector3(n).abs_diff_eq(want, 1e-5));
        let all = instance_normal(&model, 1, Wet::all(2.0), false);
        assert_eq!(all[3][3], 0.0, "no wire");
        assert_eq!(all[3][0], 1.0);
        assert!(all[3][2].is_finite() && all[3][2] > 1e29);
        assert_eq!(instance_normal(&model, 1, Wet::DRY, false)[3][0], 0.0);
    }
}
