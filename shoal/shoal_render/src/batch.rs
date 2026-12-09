//! Batching's parts (ADR 0040, 0044): an item as the passes see it after culling, the batch
//! order (a radix sort over each item's material and mesh), a pass's batches gathered at their
//! levels of detail, see-through items back to front, and an instance as the GPU reads it.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

use crate::{cull, lod, DrawItem, MaterialHandle, MeshHandle, SkinnedMeshHandle, Wet};

/// The instance buffer and the draw arguments' buffer (ADR 0047), and how many each holds.
pub(crate) struct Instances {
    pub buffer: wgpu::Buffer,
    pub capacity: u64,
    /// Each batch's draw arguments this frame, by `Batch::draw`.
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
    /// The see-through items the eye sees, back to front (ADR 0028).
    pub(crate) clear: Vec<Batch>,
    /// Whether any of them is water, which reads the scene behind it (the colour copy).
    pub(crate) refracts: bool,
}

pub(crate) struct SkinBatch {
    pub(crate) mesh: SkinnedMeshHandle,
    pub(crate) material: MaterialHandle,
    pub(crate) start: u32,
    pub(crate) count: u32,
}

pub(crate) struct Batch {
    pub(crate) mesh: MeshHandle,
    pub(crate) material: MaterialHandle,
    pub(crate) start: u32,
    pub(crate) count: u32,
    /// Its draw's arguments' place in the frame's (`Renderer::draw_args`): a pass's batches
    /// follow one another there, so a stretch of them is one multi-draw (ADR 0047).
    pub(crate) draw: u32,
    /// The level of detail its mesh is drawn at (ADR 0051): 0 the mesh as added.
    pub(crate) lod: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct InstanceU {
    pub(crate) model: [[f32; 4]; 4],
    pub(crate) normal: [[f32; 4]; 4],
}

/// An instance's bytes in the instance buffer.
pub(crate) const INSTANCE_SIZE: usize = std::mem::size_of::<InstanceU>();
/// A draw's arguments in `Renderer::draw_args` (`wgpu::util::DrawIndexedIndirectArgs`).
pub(crate) const DRAW_ARGS_SIZE: u64 = 20;
/// Instances one job of the upload copies.
pub(crate) const INSTANCES_PER_UPLOAD_JOB: usize = 4096;
/// A model matrix's bytes: the first half of an instance, all a shadow pass reads of it.
pub(crate) const MODEL_SIZE: usize = std::mem::size_of::<[[f32; 4]; 4]>();
/// Items one job of the culling works through.
pub(crate) const SEEN_PER_JOB: usize = 1024;

/// Bits of an item's mask beside its passes (bit 0 the camera, bit 1 + c shadow cascade c):
/// whether it casts at all, whether the camera sees it as a see-through item (which no other
/// pass draws), and whether that is water.
pub(crate) const CASTS: u8 = 0x80;
pub(crate) const SEEN_CLEAR: u8 = 0x20;
pub(crate) const WATER: u8 = 0x40;

/// A material slot's generation and, while it holds one, whether that material casts a shadow,
/// is seen through and is water.
pub(crate) type Look = (u32, Option<(bool, bool, bool)>);

/// An item as the passes read it after culling, by its place in the batch order: its bounding
/// sphere in the world, its mesh and material, and which passes see it.
#[derive(Clone, Copy)]
pub(crate) struct Seen {
    pub(crate) sphere: Vec4,
    pub(crate) mesh: MeshHandle,
    pub(crate) material: MaterialHandle,
    pub(crate) mask: u8,
    /// Drawn at LOD0 by every pass (a wire, ADR 0025: its corners are its axis's offsets).
    pub(crate) fixed: bool,
    /// Its mesh or material handle is stale (ADR 0063): seen by no pass, and counted.
    pub(crate) stale: bool,
}

impl Seen {
    /// Seen by no pass.
    pub(crate) const NONE: Seen = Seen {
        sphere: Vec4::ZERO,
        mesh: MeshHandle::placeholder(0),
        material: MaterialHandle::placeholder(0),
        mask: 0,
        fixed: false,
        stale: false,
    };

    /// Item `it` culled: `bounds` holds each mesh slot's generation and sphere (none for a
    /// removed or empty mesh), `looks` each material slot's generation and look (casts a
    /// shadow, is seen through, is water).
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
        }
    }
}

/// The lists `prepare_instances` fills every frame, kept for their memory (ADR 0040).
#[derive(Default)]
pub(crate) struct Scratch {
    /// Each item by its place in the batch order.
    pub(crate) seen: Vec<Seen>,
    pub(crate) masks: Vec<u8>,
    /// Each item's model by its place in the batch order, and last frame's (a frame's, not a
    /// probe face's): the motion's last models when the list is the same.
    pub(crate) models: Vec<[[f32; 4]; 4]>,
    pub(crate) last_models: Vec<[[f32; 4]; 4]>,
    /// The camera's pass and each cascade's: their places and batches.
    pub(crate) passes: Vec<(Vec<u32>, Vec<Batch>)>,
    pub(crate) casters: Vec<u32>,
    /// Last frame's models of the prepass's instances.
    pub(crate) prev: Vec<[[f32; 4]; 4]>,
    /// Each item's (material << 16 | mesh), in the list's order, and the keys the batch
    /// order is sorted on (ADR 0044).
    pub(crate) pairs: Vec<u32>,
    pub(crate) sort: SortScratch,
    /// What batching looks up by handle, refilled each frame.
    pub(crate) lookups: crate::prepare::Lookups,
    /// The phases of a frame's recording, as `Profile::encode` prints them.
    pub(crate) encode_marks: Vec<(&'static str, f64)>,
    /// The see-through pass's places and batches, and each cube face's; each light's casters
    /// within its reach, the faces each light has, and the light of each face.
    pub(crate) clear: (Vec<u32>, Vec<Batch>),
    pub(crate) faces: Vec<(Vec<u32>, Vec<Batch>)>,
    pub(crate) near: Vec<Vec<u32>>,
    pub(crate) lights_of: Vec<std::ops::Range<usize>>,
    pub(crate) light_of_face: Vec<u32>,
    /// Every pass's batches in the buffer's order; the lists of `Prepared`, given back by
    /// `Renderer::recycle`; the skinned items' instances and models.
    pub(crate) lists: Vec<Vec<Batch>>,
    pub(crate) shadow_lists: Vec<Vec<Batch>>,
    pub(crate) face_lists: Vec<Vec<Batch>>,
    pub(crate) skin_batches: Vec<SkinBatch>,
    pub(crate) skin_instances: Vec<InstanceU>,
    pub(crate) skin_models: Vec<[[f32; 4]; 4]>,
}

/// The item at place `k` of the batch order appended to a pass, drawn at level `lod`: `k` kept
/// in `slots` for its instance, and the pass's last batch grown when it draws the same mesh,
/// material and level, else a new one begun.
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
        }),
    }
}

/// A pass's items gathered into batches at the levels the pass chose (ADR 0051): LOD0 batched as
/// it comes, coarser levels held until the mesh or material changes, then batched level by
/// level. A pass all at LOD0 has the batches it had without levels, in the same order.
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

    /// Item `k` drawn at level `level` of the pass's chain.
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

    /// The run's coarser levels batched, each after the last.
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

/// A list's meshes and materials in order, hashed: the same list hashes the same, and keeps
/// last frame's batch order. Their generations are mixed in, so a mesh put in a removed one's
/// slot is not taken for it by the motion (ADR 0037).
pub(crate) fn list_hash(items: &[DrawItem]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325 ^ items.len() as u64;
    for it in items {
        let (mesh, material) = (it.mesh.key(), it.material.key());
        let slots = (u64::from(material.index) << 32) | u64::from(mesh.index);
        let generations = u64::from(mesh.generation ^ material.generation.rotate_left(16)) << 16;
        hash = (hash ^ slots ^ generations).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// What the batch order needs of a new list (ADR 0044), in one pass over its items.
pub(crate) struct ListKeys {
    /// Whether every handle is under 2^16.
    pub(crate) narrow: bool,
    /// One more than the highest mesh handle.
    pub(crate) meshes: u32,
}

/// The list's keys, and each item's (material << 16 | mesh) into `pairs` (its low 16 bits of
/// each while the handles are not narrow).
pub(crate) fn list_keys(items: &[DrawItem], pairs: &mut Vec<u32>) -> ListKeys {
    pairs.clear();
    let (mut wide, mut meshes) = (0u32, 0u32);
    pairs.extend(items.iter().map(|it| {
        let (mesh, material) = (it.mesh.index(), it.material.index());
        wide |= (mesh | material) >> 16;
        meshes = meshes.max(mesh + 1);
        (material << 16) | (mesh & 0xffff)
    }));
    ListKeys {
        narrow: wide == 0,
        meshes,
    }
}

/// The items' batch order: by material then mesh, the item index breaking ties.
#[cfg(test)]
pub(crate) fn batch_order(items: &[DrawItem]) -> Vec<u32> {
    let mut pairs = Vec::new();
    let keys = list_keys(items, &mut pairs);
    let mut order = Vec::new();
    order_into(items, &keys, &pairs, &mut Default::default(), &mut order);
    order
}

/// The keys a radix sort moves between, kept from frame to frame: a fresh list of a crowd's
/// size is mapped and its pages faulted in anew on Windows, which costs as much as the sort.
#[derive(Default)]
pub(crate) struct SortScratch {
    pub(crate) keys: Vec<u64>,
    pub(crate) spare: Vec<u64>,
}

/// The batch order (material, mesh, then index) into `order`: radix-sorted 64-bit keys while
/// every handle is under 2^16 (ADR 0044), else 128-bit keys compared; the same order either
/// way.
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

/// Bits a pass of [`radix_sort_high`] sorts on, at most: its counts (4,096 of them) stay in
/// the cache beside a crowd's 64,000 keys.
pub(crate) const RADIX_BITS: u32 = 12;

/// `keys`, whose low words already rise along the list, sorted by a stable LSD radix sort on
/// the high word in passes of at most [`RADIX_BITS`] (one where all share a digit skipped): the
/// result is `sort_unstable`'s.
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

/// See-through items (sphere, place `k` in the batch order, whether over other water: froth,
/// ADR 0055) in drawing order: froth after the rest, each furthest from `eye` first, a tie to
/// the first in the batch order, so every run draws them alike.
pub(crate) fn back_to_front(eye: Vec3, items: impl Iterator<Item = (Vec4, u32, bool)>) -> Vec<u32> {
    let mut far: Vec<(bool, f32, u32)> = items
        .map(|(sphere, k, over)| (over, sphere.truncate().distance_squared(eye), k))
        .collect();
    far.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    far.into_iter().map(|(_, _, k)| k).collect()
}

/// An item's normal matrix as its instance carries it: its free column 3 holds the wetness's
/// amount, the layers, the wetness's height and whether it is a wire; column 0's w (row 3 is
/// never read) whether it is wet against the sea.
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The batch order is by material, then mesh, then the item's index, whether its keys are
    /// sorted narrow or wide.
    #[test]
    fn the_batch_order_is_the_same_narrow_or_wide() {
        let item = |mesh: u32, material: u32| {
            let (mesh, material) = (MeshHandle::placeholder(mesh), material);
            DrawItem::new(mesh, MaterialHandle::placeholder(material), Mat4::IDENTITY)
        };
        let narrow = vec![item(3, 1), item(2, 1), item(9, 0), item(2, 1), item(0, 2)];
        assert_eq!(batch_order(&narrow), vec![2, 1, 3, 0, 4]);
        let mut wide = narrow.clone();
        wide.push(item(1 << 20, 0));
        assert_eq!(batch_order(&wide), vec![2, 5, 1, 3, 0, 4]);
    }

    /// The radix sort orders a list as a comparison sort does, whatever bytes its high words
    /// share (ADR 0044).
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

    /// A crowd's batch order timed, compared and radix-sorted: run with `cargo test --release
    /// -p shoal_render --lib -- --ignored the_batch_order_is_timed --nocapture`.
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
        // 64,000 items over 300 paints and 20,000 meshes: in runs of a mesh and paint (a
        // fitting placed again and again) as a ship lists them, then each item its own.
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
            // As it was: the list hashed, then read again for its keys, compared.
            let before = time(&|| {
                std::hint::black_box(list_hash(&items));
                std::hint::black_box(before_order(&items));
            });
            let kept = std::cell::RefCell::new(Vec::new());
            let read = time(&|| {
                std::hint::black_box(list_hash(&items));
                std::hint::black_box(list_keys(&items, &mut kept.borrow_mut()).meshes);
            });
            let mut pairs = Vec::new();
            let keys = list_keys(&items, &mut pairs);
            let sort = std::cell::RefCell::new((SortScratch::default(), Vec::new()));
            let sorted = time(&|| {
                let (scratch, order) = &mut *sort.borrow_mut();
                order_into(&items, &keys, &pairs, scratch, order);
            });
            assert_eq!(batch_order(&items), before_order(&items));
            println!(
                "{} items in runs of 1 to {longest}, median of 50: before (hashed, keyed, compared) {before:.3} ms; now hashed and keyed {read:.3} ms + radix-sorted {sorted:.3} ms",
                items.len()
            );
        }
    }

    /// The batch order as it was sorted before ADR 0044.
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

    /// A shadow pass's instances are written their model alone (ADR 0040): the shader the sun's
    /// cascades and the lamps' cube faces draw with reads nothing else of an instance.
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

    /// See-through items are drawn furthest first, by their spheres' middles; a tie keeps the
    /// batch order.
    #[test]
    fn see_through_items_are_drawn_back_to_front() {
        let eye = Vec3::new(0.0, 1.0, 0.0);
        let at = |x: f32, r: f32| Vec4::new(x, 1.0, 0.0, r);
        let items = [
            (at(2.0, 9.0), 0, false),
            (at(-8.0, 0.1), 1, false),
            (at(5.0, 1.0), 2, false),
            (at(-2.0, 0.5), 3, false),
        ];
        assert_eq!(back_to_front(eye, items.into_iter()), vec![1, 2, 0, 3]);
        assert!(back_to_front(eye, std::iter::empty()).is_empty());
        // Froth over the water, however far, after all of it.
        let frothed = [
            (at(0.5, 1.0), 0, false),
            (at(9.0, 0.5), 1, true),
            (at(-4.0, 9.0), 2, false),
            (at(1.0, 0.5), 3, true),
        ];
        assert_eq!(back_to_front(eye, frothed.into_iter()), vec![2, 0, 1, 3]);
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
