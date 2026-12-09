//! A frame's batching (ADR 0018, 0040, 0044, 0047, 0051): the items culled in batch order,
//! gathered into each pass's batches at the levels the pass chooses, and their instances and
//! draw arguments written straight into the queue's staging memory.

use glam::Vec4;

use crate::batch::{
    add_to_batches, back_to_front, instance_normal, list_hash, list_keys, order_into, Gather,
    InstanceU, Instances, Scratch, Seen, SkinBatch, CASTS, DRAW_ARGS_SIZE,
    INSTANCES_PER_UPLOAD_JOB, INSTANCE_SIZE, MODEL_SIZE, SEEN_CLEAR, SEEN_PER_JOB, WATER,
};
use crate::{
    cull, lights, lod, motion, skinned, Batch, DrawItem, Flow, FrameStats, MeshSlot, PassGeometry,
    Prepared, Renderer, SkinnedItem, Surface, Water, CASCADES, SHADOW_SIZE,
};

/// What batching looks up by handle, refilled each frame.
#[derive(Default)]
pub(crate) struct Lookups {
    /// Each material slot's generation and (casts a shadow, is seen through, is water).
    looks: Vec<crate::batch::Look>,
    /// Each material's whether it lies over other water (froth, ADR 0055): drawn after it.
    overs: Vec<bool>,
    /// Each mesh slot's generation and bounding sphere; none for a removed or empty mesh.
    bounds: Vec<(u32, Option<Vec4>)>,
    /// Each mesh's page of the pool (ADR 0047), past them all when it has buffers of its own:
    /// a depth-only pass's batches are sorted by it first, so a page's draws follow one
    /// another and are one multi-draw.
    pages: Vec<u32>,
    /// Each mesh's index count, first index and base vertex, for its draws' arguments, and
    /// where its levels' are in `levels` (ADR 0051: the camera's chain, then the depth chain;
    /// u32::MAX for a mesh whose every level is its LOD0). Empty without multi-draws.
    ranges: Vec<[u32; 4]>,
    levels: Vec<[[u32; 2]; 2 * lod::MAX_LEVELS]>,
}

/// A pass's places in the batch order and its batches.
type PassList = (Vec<u32>, Vec<Batch>);

impl Renderer {
    /// Sort the items into batches and fill the instance buffer; with `motion` (a frame's, not
    /// a probe face's), last frame's models beside the instances the depth prepass draws.
    pub(crate) fn prepare_instances(
        &mut self,
        items: &[DrawItem],
        faces: &[lights::FaceJob],
        stats: &mut FrameStats,
        motion: bool,
    ) -> Prepared {
        let clock = std::time::Instant::now();
        let mut marks = std::mem::take(&mut self.timings.prepare_marks);
        marks.clear();
        let mut mark = |name: &'static str| marks.push((name, clock.elapsed().as_secs_f64() * 1e3));
        let cam_f = cull::Frustum::new(&self.view.view_proj, true);
        let cascade_f: Vec<cull::Frustum> = if self.view.sun_casts {
            self.view
                .cascade_mats
                .iter()
                .map(|m| cull::Frustum::new(m, false))
                .collect()
        } else {
            Vec::new()
        };
        // A stale handle is drawn nowhere and counted (and panics in a debug build: ADR 0016,
        // 0063); a mesh with nothing in it is drawn nowhere either.
        debug_assert!(
            items.iter().all(|it| self.tables.meshes.live(it.mesh.key())
                && self.tables.materials.live(it.material.key())),
            "a draw item of a removed mesh or material"
        );
        let mut lookups = std::mem::take(&mut self.scratch.lookups);
        self.fill_lookups(&mut lookups);
        // How levels are chosen this frame (ADR 0051): the eye, and each cascade's texel.
        let choosing = lod::Choosing {
            settings: self.lod,
            eye: self.view.lod_eye.0,
            pixels_per_metre: self.view.lod_eye.1,
            texels: self
                .view
                .cascade_mats
                .map(|m| lod::cascade_texel(&m, SHADOW_SIZE)),
        };
        let hash = self.sort_items(items);
        let order = std::mem::take(&mut self.order_cache.1);
        mark("sorted");
        // The lists below are kept from frame to frame: a frame like the last allocates none
        // of them again (ADR 0040).
        let mut scratch = std::mem::take(&mut self.scratch);
        let n = order.len();
        cull_items(
            &self.jobs,
            items,
            &order,
            &lookups,
            (&cam_f, &cascade_f),
            &mut scratch,
        );
        mark("seen");
        let seen = &scratch.seen;
        let (mut culled, mut stale) = (0, 0);
        for v in seen {
            stale += u32::from(v.stale);
            culled += u32::from(v.mask & (1 | SEEN_CLEAR) == 0);
        }
        stats.culled = culled;
        stats.stale += stale;
        let refracts = see_through_batches(self.view.eye, seen, &lookups.overs, &mut scratch.clear);
        let left_out = pass_batches(
            &self.jobs,
            &mut scratch,
            &self.tables.meshes,
            &choosing,
            &lookups.pages,
        );
        mark("passes");
        face_batches(&self.jobs, faces, &mut scratch, &lookups.pages);
        mark("faces culled");
        // The instance buffer: the camera's pass, each cascade's, the see-through items', each
        // face's, then the skinned. A batch's start, counted from its pass's first instance, is
        // moved to where that pass begins.
        let mut lists = std::mem::take(&mut scratch.lists);
        lists.clear();
        let mut placed = 0u32;
        let mut lay = |count: usize, mut batches: Vec<Batch>| {
            for b in &mut batches {
                b.start += placed;
            }
            placed += count as u32;
            lists.push(batches);
        };
        for (slots, batches) in scratch.passes.iter_mut() {
            lay(slots.len(), std::mem::take(batches));
        }
        lay(scratch.clear.0.len(), std::mem::take(&mut scratch.clear.1));
        for (slots, batches) in &mut scratch.faces[..faces.len()] {
            lay(slots.len(), std::mem::take(batches));
        }
        let placed = placed as usize;
        stats.shadow_instances += scratch.passes[1..]
            .iter()
            .map(|(slots, _)| slots.len() as u32)
            .sum::<u32>();
        self.count_geometry(stats, &lists, &left_out);
        // Each batch's draw arguments, the lists one after another (ADR 0047): a stretch of a
        // pass's batches is a stretch of them, one multi-draw.
        let mut draw = 0u32;
        for b in lists.iter_mut().flatten() {
            b.draw = draw;
            draw += 1;
        }
        if self.multi_draw {
            self.write_draw_args(&lists, draw as u64, &lookups.ranges, &lookups.levels);
        }
        mark("args");
        let mut shadow = std::mem::take(&mut scratch.shadow_lists);
        let mut face_batches = std::mem::take(&mut scratch.face_lists);
        let (main, clear) = {
            let mut lists = lists.drain(..);
            let main = lists.next().unwrap_or_default();
            shadow.clear();
            shadow.extend(lists.by_ref().take(CASCADES));
            let clear = lists.next().unwrap_or_default();
            face_batches.clear();
            face_batches.extend(lists);
            (main, clear)
        };
        scratch.lists = lists;
        mark("faces");
        let (skin_batches, skin_prev) =
            self.skinned_instances(placed, motion, &mut stats.stale, &mut scratch);
        let total = placed + scratch.skin_instances.len();
        self.grow_instances(total);
        // Each pass's places in the buffer's order, and whether the camera draws them (with
        // the normal matrix) or a shadow pass (the model alone).
        let passes = scratch.passes.iter().enumerate();
        let segments = (passes.map(|(p, (slots, _))| (&slots[..], p == 0)))
            .chain(std::iter::once((&scratch.clear.0[..], true)))
            .chain(
                scratch.faces[..faces.len()]
                    .iter()
                    .map(|(s, _)| (&s[..], false)),
            );
        self.upload_instances(
            items,
            &order,
            &scratch.models,
            segments,
            &scratch.skin_instances,
            &mut mark,
        );
        mark("uploaded");
        if motion {
            self.write_motion(hash, items.len(), n, &mut scratch, placed, &skin_prev);
        }
        self.scratch = scratch;
        self.order_cache.1 = order;
        mark("written");
        if self.profile.encode && self.frame.is_multiple_of(60) {
            eprintln!("shoal prepare: {marks:?}, {total} instances");
        }
        self.timings.prepare_marks = marks;
        self.scratch.lookups = lookups;
        Prepared {
            main,
            shadow,
            faces: face_batches,
            skin: skin_batches,
            clear,
            refracts,
        }
    }

    /// Gives a frame's batch lists back, to be filled again next frame.
    pub(crate) fn recycle(&mut self, prep: Prepared) {
        let s = &mut self.scratch;
        let Prepared {
            main,
            mut shadow,
            mut faces,
            mut skin,
            mut clear,
            ..
        } = prep;
        let lists = std::iter::once(main).chain(shadow.drain(..));
        for ((_, batches), mut list) in s.passes.iter_mut().zip(lists) {
            list.clear();
            *batches = list;
        }
        for ((_, batches), mut list) in s.faces.iter_mut().zip(faces.drain(..)) {
            list.clear();
            *batches = list;
        }
        (s.shadow_lists, s.face_lists) = (shadow, faces);
        clear.clear();
        s.clear.1 = clear;
        skin.clear();
        s.skin_batches = skin;
    }

    /// What batching looks up by handle this frame, into `l`'s lists.
    fn fill_lookups(&self, l: &mut Lookups) {
        let materials = &self.tables.materials;
        l.looks.clear();
        l.looks.extend(materials.each().map(|(generation, m)| {
            let look = m.map(|m| {
                let s = m.desc.surface;
                (
                    m.casts_shadow && !s.see_through(),
                    s.see_through(),
                    matches!(s, Surface::Water(_)),
                )
            });
            (generation, look)
        }));
        l.overs.clear();
        l.overs.extend(materials.each().map(|(_, m)| {
            m.is_some_and(|m| {
                matches!(
                    m.desc.surface,
                    Surface::Water(Water {
                        flow: Flow::Froth { .. },
                        ..
                    })
                )
            })
        }));
        let meshes = &self.tables.meshes;
        l.bounds.clear();
        l.bounds.extend(meshes.each().map(|(generation, m)| {
            (
                generation,
                m.filter(|m| m.gpu.index_count > 0).map(|m| m.bounds),
            )
        }));
        l.pages.clear();
        l.pages.extend(
            meshes
                .each()
                .map(|(_, m)| m.and_then(|m| m.pooled).map_or(u32::MAX, |(_, page)| page)),
        );
        l.levels.clear();
        l.ranges.clear();
        if !self.multi_draw {
            return;
        }
        let levels = &mut l.levels;
        l.ranges.extend(meshes.each().map(|(_, m)| {
            m.map_or([0; 4], |m| {
                let at = if m.chain.count > 1 || m.depth != m.chain {
                    let mut r = [[0; 2]; 2 * lod::MAX_LEVELS];
                    let both = m.chain.levels.iter().chain(&m.depth.levels);
                    for (r, l) in r.iter_mut().zip(both) {
                        *r = [l.index_count, l.first_index];
                    }
                    levels.push(r);
                    levels.len() as u32 - 1
                } else {
                    u32::MAX
                };
                [
                    m.gpu.index_count,
                    m.gpu.first_index,
                    m.gpu.base_vertex as u32,
                    at,
                ]
            })
        }));
    }

    /// Batch order: by material then mesh, the item index breaking ties, into the order cache.
    /// The same items as last frame (her body and fittings, drawn every frame) keep last
    /// frame's order. Returns the list's hash.
    fn sort_items(&mut self, items: &[DrawItem]) -> u64 {
        let hash = list_hash(items);
        if self.order_cache.0 != hash || self.order_cache.1.len() != items.len() {
            // A new list: its keys read and radix-sorted (ADR 0044).
            let s = &mut self.scratch;
            let keys = list_keys(items, &mut s.pairs);
            order_into(items, &keys, &s.pairs, &mut s.sort, &mut self.order_cache.1);
            self.order_cache.0 = hash;
        }
        hash
    }

    /// What each pass draws of the items (ADR 0051): the camera's, each cascade's, the faces'.
    fn count_geometry(
        &self,
        stats: &mut FrameStats,
        lists: &[Vec<Batch>],
        left_out: &[u32; 1 + CASCADES],
    ) {
        let geometry = |batches: &[Batch]| {
            let mut g = PassGeometry::default();
            for b in batches {
                let Some(m) = self.tables.meshes.get(b.mesh.key()) else {
                    continue;
                };
                let l = m.chain_of(b.lod).level(b.lod);
                g.instances += b.count;
                g.batches += 1;
                g.triangles += u64::from(l.index_count / 3) * u64::from(b.count);
                g.vertices += u64::from(l.vertices) * u64::from(b.count);
                if b.lod & !lod::DEPTH != 0 {
                    g.coarser += b.count;
                }
            }
            g
        };
        stats.camera = PassGeometry {
            left_out: left_out[0],
            ..geometry(&lists[0])
        };
        for c in 0..CASCADES {
            stats.cascades[c] = PassGeometry {
                left_out: left_out[1 + c],
                ..geometry(&lists[1 + c])
            };
        }
        for face in &lists[2 + CASCADES..] {
            let g = geometry(face);
            let f = &mut stats.faces;
            f.instances += g.instances;
            f.batches += g.batches;
            f.triangles += g.triangles;
            f.vertices += g.vertices;
        }
    }

    /// The skinned items batched after the `placed` instances of the items; the palette offset
    /// rides in the normal matrix's unused fourth column. Returns their batches, instances and
    /// last frame's models; those of a stale material are counted in `stale_items`. Their
    /// instances are left in `scratch.skin_instances`.
    fn skinned_instances(
        &mut self,
        placed: usize,
        motion: bool,
        stale_items: &mut u32,
        scratch: &mut Scratch,
    ) -> (Vec<SkinBatch>, Vec<[[f32; 4]; 4]>) {
        let mut sk: Vec<SkinnedItem> = std::mem::take(&mut self.skin.pending);
        sk.sort_by_key(|it| (it.material, it.mesh));
        let mut skin_batches = std::mem::take(&mut scratch.skin_batches);
        skin_batches.clear();
        let skin_instances = &mut scratch.skin_instances;
        skin_instances.clear();
        let materials = &self.tables.materials;
        let stale = sk
            .iter()
            .filter(|it| !materials.live(it.material.key()))
            .count();
        debug_assert!(stale == 0, "a skinned item of a removed material");
        *stale_items += stale as u32;
        for it in sk.iter().filter(|it| materials.live(it.material.key())) {
            let mut normal = [[0.0f32; 4]; 4];
            normal[3][0] = it.palette_offset as f32;
            normal[3][1] = it.layers as f32;
            skin_instances.push(InstanceU {
                model: it.transform.to_cols_array_2d(),
                normal,
            });
            let n = (placed + skin_instances.len()) as u32 - 1;
            match skin_batches.last_mut() {
                Some(b) if b.mesh == it.mesh && b.material == it.material => b.count += 1,
                _ => skin_batches.push(SkinBatch {
                    mesh: it.mesh,
                    material: it.material,
                    start: n,
                    count: 1,
                }),
            }
        }
        let skin_models = &mut scratch.skin_models;
        skin_models.clear();
        skin_models.extend(skin_instances.iter().map(|i| i.model));
        let skin_hash = skinned::skin_hash(
            sk.iter().filter(|it| materials.live(it.material.key())),
            self.skin.pending_palette.len(),
        );
        self.skin.pending = sk;
        let skin_prev = self.skin.upload_palette(
            &self.ctx.device,
            &self.ctx.queue,
            skin_hash,
            skin_models,
            motion,
        );
        (skin_batches, skin_prev)
    }

    /// The instance buffer grown to hold `total` instances, and every group that binds it made
    /// again over the new one.
    fn grow_instances(&mut self, total: usize) {
        let needed = total.max(1) as u64;
        if needed <= self.instances.capacity {
            return;
        }
        self.instances.capacity = needed.next_power_of_two();
        let device = &self.ctx.device;
        self.instances.buffer = Instances::instance_buffer(device, self.instances.capacity);
        self.motion.grow(device, self.instances.capacity);
        self.remake_frame_bind_group();
        let device = &self.ctx.device;
        self.lights_gpu.face_group = lights::LightsGpu::make_face_group(
            device,
            &self.lights_gpu.face_layout,
            &self.lights_gpu.face_uniforms,
            &self.instances.buffer,
        );
        self.shadow
            .remake_groups(device, &self.layouts.shadow, &self.instances.buffer);
    }

    /// Every pass's instances written where the queue stages them, in slices side by side, then
    /// the skinned. A shadow pass reads an instance's model alone (`shaders/shadow.wgsl`), so
    /// the normal matrix is worked out only for what the camera draws (ADR 0040).
    fn upload_instances<'a>(
        &mut self,
        items: &[DrawItem],
        order: &[u32],
        models: &[[[f32; 4]; 4]],
        segments: impl Iterator<Item = (&'a [u32], bool)> + Clone,
        skin_instances: &[InstanceU],
        mark: &mut impl FnMut(&'static str),
    ) {
        let placed: usize = segments.clone().map(|(slots, _)| slots.len()).sum();
        let total = placed + skin_instances.len();
        let Some(size) = wgpu::BufferSize::new((total * INSTANCE_SIZE) as u64) else {
            return;
        };
        let staging = std::time::Instant::now();
        let mut view = self
            .ctx
            .queue
            .write_buffer_with(&self.instances.buffer, 0, size)
            .expect("the instance buffer holds this frame's instances");
        self.timings.staged_in = staging.elapsed();
        mark("staged");
        let (mut rest, skinned) = view.slice(..).split_at(placed * INSTANCE_SIZE);
        let mut pieces = Vec::new();
        for (slots, camera) in segments {
            for piece in slots.chunks(INSTANCES_PER_UPLOAD_JOB) {
                let (head, tail) = rest.split_at(piece.len() * INSTANCE_SIZE);
                pieces.push((piece, camera, head));
                rest = tail;
            }
        }
        self.jobs.scope(|s| {
            for (piece, camera, slice) in pieces {
                s.spawn(move |_| {
                    if camera {
                        let (whole, _) = slice.into_chunks::<INSTANCE_SIZE>();
                        for (out, &k) in whole.into_iter().zip(piece) {
                            let it = &items[order[k as usize] as usize];
                            let inst = InstanceU {
                                model: models[k as usize],
                                normal: instance_normal(&it.transform, it.layers, it.wet, it.wire),
                            };
                            out.write(bytemuck::cast(inst));
                        }
                    } else {
                        let (halves, _) = slice.into_chunks::<MODEL_SIZE>();
                        for (out, &k) in halves.into_iter().step_by(2).zip(piece) {
                            out.write(bytemuck::cast(models[k as usize]));
                        }
                    }
                });
            }
        });
        let mut skinned = skinned;
        skinned.copy_from_slice(bytemuck::cast_slice(skin_instances));
    }

    /// Last frame's model of each instance the prepass draws: the model of the item at the
    /// same place in last frame's batch order, when the list is last frame's (ADR 0037): the
    /// same list sorts to the same order. `n` is the batch order's length.
    fn write_motion(
        &mut self,
        hash: u64,
        items: usize,
        n: usize,
        scratch: &mut Scratch,
        placed: usize,
        skin_prev: &[[[f32; 4]; 4]],
    ) {
        let same =
            !self.reset && self.motion.same_items(hash, items) && scratch.last_models.len() == n;
        let (main_slots, models, last) =
            (&scratch.passes[0].0, &scratch.models, &scratch.last_models);
        scratch.prev.clear();
        scratch.prev.extend(
            main_slots
                .iter()
                .map(|&k| motion::prev_model(same, last, models[k as usize], k as usize)),
        );
        self.motion.write_models(&self.ctx.queue, 0, &scratch.prev);
        self.motion.write_models(&self.ctx.queue, placed, skin_prev);
        self.motion.keep_items(hash, items);
        std::mem::swap(&mut scratch.models, &mut scratch.last_models);
    }

    /// Each of the `count` batches' draw arguments into `draw_args` at its `draw`, from each
    /// mesh's `ranges` and, at a coarser level, its `levels` (ADR 0051).
    fn write_draw_args(
        &mut self,
        lists: &[Vec<Batch>],
        count: u64,
        ranges: &[[u32; 4]],
        levels: &[[[u32; 2]; 2 * lod::MAX_LEVELS]],
    ) {
        if count > self.instances.draw_args_capacity {
            self.instances.draw_args_capacity = count.next_power_of_two();
            self.instances.draw_args =
                Instances::draw_args_buffer(&self.ctx.device, self.instances.draw_args_capacity);
        }
        let Some(size) = wgpu::BufferSize::new(count * DRAW_ARGS_SIZE) else {
            return;
        };
        let Some(mut view) = self
            .ctx
            .queue
            .write_buffer_with(&self.instances.draw_args, 0, size)
        else {
            return;
        };
        let (args, _) = view.slice(..).into_chunks::<{ DRAW_ARGS_SIZE as usize }>();
        for (out, b) in args.into_iter().zip(lists.iter().flatten()) {
            // A batch's mesh is held (culling draws nothing of a removed one).
            let [mut index_count, mut first_index, base_vertex, at] = ranges
                .get(b.mesh.index() as usize)
                .copied()
                .unwrap_or([0; 4]);
            if b.lod != 0 && at != u32::MAX {
                let depth = if b.lod & lod::DEPTH != 0 {
                    lod::MAX_LEVELS
                } else {
                    0
                };
                [index_count, first_index] =
                    levels[at as usize][depth + (b.lod & !lod::DEPTH) as usize];
            }
            let a = [index_count, b.count, first_index, base_vertex, b.start];
            out.write(bytemuck::cast(a));
        }
    }
}

/// Sorts a depth-only pass's batches by page, then mesh, then level: each batch's page is
/// looked up once and kept in its `draw` (numbered only once the lists are laid).
fn by_buffers(pages: &[u32], batches: &mut [Batch]) {
    for b in batches.iter_mut() {
        b.draw = pages
            .get(b.mesh.index() as usize)
            .copied()
            .unwrap_or(u32::MAX);
    }
    batches.sort_unstable_by_key(|b| (b.draw, b.mesh.index(), b.lod));
}

/// One parallel pass over the items in batch order: each one's model, bounding sphere and
/// which passes see it, into `scratch`. What follows reads them by place in the order, front
/// to back.
fn cull_items(
    jobs: &shoal_jobs::JobPool,
    items: &[DrawItem],
    order: &[u32],
    lookups: &Lookups,
    (cam_f, cascade_f): (&cull::Frustum, &[cull::Frustum]),
    scratch: &mut Scratch,
) {
    let n = order.len();
    scratch.seen.resize(n, Seen::NONE);
    scratch.models.resize(n, [[0.0; 4]; 4]);
    let (bounds, looks) = (&lookups.bounds, &lookups.looks);
    let seen = scratch.seen.chunks_mut(SEEN_PER_JOB);
    let models = scratch.models.chunks_mut(SEEN_PER_JOB);
    jobs.scope(|s| {
        for (c, (seen, models)) in seen.zip(models).enumerate() {
            s.spawn(move |_| {
                let from = c * SEEN_PER_JOB;
                let places = seen.iter_mut().zip(models.iter_mut());
                for ((out, model), &i) in places.zip(&order[from..]) {
                    let it = &items[i as usize];
                    *model = it.transform.to_cols_array_2d();
                    *out = Seen::of(it, bounds, looks, cam_f, cascade_f);
                }
            });
        }
    });
}

/// The see-through items the eye sees, back to front (ADR 0028), as one pass's places and
/// batches; and whether any of them is water.
fn see_through_batches(
    eye: glam::Vec3,
    seen: &[Seen],
    overs: &[bool],
    clear_pass: &mut PassList,
) -> bool {
    let far_first = back_to_front(
        eye,
        seen.iter()
            .enumerate()
            .filter(|(_, v)| v.mask & SEEN_CLEAR != 0)
            .map(|(k, v)| {
                let over = overs.get(v.material.index() as usize).copied();
                let over = over.unwrap_or(false);
                (v.sphere, k as u32, over)
            }),
    );
    let refracts = far_first
        .iter()
        .any(|&k| seen[k as usize].mask & WATER != 0);
    clear_pass.0.clear();
    clear_pass.1.clear();
    for &k in &far_first {
        let s = &seen[k as usize];
        add_to_batches(
            &mut clear_pass.0,
            &mut clear_pass.1,
            s.mesh,
            s.material,
            0,
            k,
        );
    }
    refracts
}

/// The camera's (bit 0 of an item's mask) and each cascade's (bit 1 + c) batches, each pass a
/// scan of its own side by side, into `scratch.passes` as places and batches. Returns how many
/// items each pass left out for being too small (ADR 0051).
fn pass_batches(
    jobs: &shoal_jobs::JobPool,
    scratch: &mut Scratch,
    meshes: &crate::slots::Slots<MeshSlot>,
    choosing: &lod::Choosing,
    pages: &[u32],
) -> [u32; 1 + CASCADES] {
    scratch.masks.clear();
    scratch.masks.extend(scratch.seen.iter().map(|v| v.mask));
    scratch.passes.resize_with(1 + CASCADES, Default::default);
    let mut left_out = [0u32; 1 + CASCADES];
    let (masks, seen) = (&scratch.masks, &scratch.seen);
    let passes = scratch.passes.iter_mut().zip(left_out.iter_mut());
    let mut passes: Vec<_> = passes.collect();
    jobs.par_chunks_mut(&mut passes, 1, |p, pass| {
        let ((slots, batches), out) = &mut pass[0];
        slots.clear();
        batches.clear();
        let bit = 1u8 << p;
        // The camera's chain, or the depth-only passes' (ADR 0051).
        let mut gather = Gather::new(if p == 0 { 0 } else { lod::DEPTH });
        for (k, &mask) in masks.iter().enumerate() {
            if mask & bit == 0 {
                continue;
            }
            let s = &seen[k];
            let lod = match meshes.get(s.mesh.key()) {
                Some(m) => {
                    let chain = if p == 0 { &m.chain } else { &m.depth };
                    choosing.choose(p, s.sphere, m.bounds.w, chain, s.fixed)
                }
                None => lod::Choice::Level(0),
            };
            match lod {
                lod::Choice::Level(l) => gather.add(slots, batches, s, l, k as u32),
                lod::Choice::Out => **out += 1,
            }
        }
        gather.flush(slots, batches);
        // A shadow pass draws depth only, so its draws may go in any order: by the pool's
        // page, then by mesh, the parts of one `add_mesh_parts` (sharing buffers) follow one
        // another and are bound once (ADR 0018, 0047).
        if p > 0 {
            by_buffers(pages, batches);
        }
    });
    left_out
}

/// Cube faces being redrawn this frame: what casts within the light's reach (found once for
/// the six faces of a light) and in the face's frustum, over the casters only. Each face's
/// places and batches, into `scratch.faces`.
fn face_batches(
    jobs: &shoal_jobs::JobPool,
    faces: &[lights::FaceJob],
    scratch: &mut Scratch,
    pages: &[u32],
) {
    let Scratch {
        seen,
        masks,
        casters,
        near,
        lights_of,
        light_of_face,
        faces: lists,
        ..
    } = scratch;
    casters.clear();
    casters.extend((0..masks.len() as u32).filter(|&k| masks[k as usize] & CASTS != 0));
    lights_of.clear();
    light_of_face.clear();
    for (k, f) in faces.iter().enumerate() {
        match lights_of.last_mut() {
            Some(r)
                if faces[r.start].light_pos == f.light_pos && faces[r.start].range == f.range =>
            {
                r.end = k + 1
            }
            _ => lights_of.push(k..k + 1),
        }
        light_of_face.push(lights_of.len() as u32 - 1);
    }
    if near.len() < lights_of.len() {
        near.resize_with(lights_of.len(), Vec::new);
    }
    if lists.len() < faces.len() {
        lists.resize_with(faces.len(), Default::default);
    }
    let (seen, casters, lights_of, light_of_face) =
        (&*seen, &*casters, &*lights_of, &*light_of_face);
    jobs.par_chunks_mut(&mut near[..lights_of.len()], 1, |l, near| {
        let light = &faces[lights_of[l].start];
        near[0].clear();
        near[0].extend(casters.iter().copied().filter(|&k| {
            let s = seen[k as usize].sphere;
            (s.truncate() - light.light_pos).length() <= light.range + s.w
        }));
    });
    let near = &*near;
    jobs.par_chunks_mut(&mut lists[..faces.len()], 1, |k, list| {
        let (slots, batches) = &mut list[0];
        slots.clear();
        batches.clear();
        let f = cull::Frustum::new(&faces[k].view_proj, true);
        for &i in &near[light_of_face[k] as usize] {
            let s = &seen[i as usize];
            if f.sees(s.sphere) {
                // The depth chain's LOD0: the same depth, from welded corners.
                let (mesh, material, lod) = (s.mesh, s.material, lod::DEPTH);
                add_to_batches(slots, batches, mesh, material, lod, i);
            }
        }
        by_buffers(pages, batches);
    });
}
