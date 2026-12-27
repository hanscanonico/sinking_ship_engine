//! A frame's batching (ADR 0018, 0040, 0044, 0047, 0051), written straight into staging memory.

use glam::Vec4;

use crate::batch::{
    add_to_batches, back_to_front, instance_normal, mend_order, order_into, read_list, Gather,
    InstanceU, Instances, Scratch, Seen, SkinBatch, Stood, CASTS, DRAW_ARGS_SIZE,
    INSTANCES_PER_UPLOAD_JOB, INSTANCE_SIZE, MODEL_SIZE, SEEN_CLEAR, SEEN_PER_JOB, WATER,
};
use crate::{
    cull, lights, lod, motion, occlusion, skinned, Batch, DrawItem, FrameStats, MeshSlot,
    PassGeometry, Prepared, Renderer, SkinnedItem, Surface, CASCADES, SHADOW_SIZE,
};

/// Refilled each frame.
#[derive(Default)]
pub(crate) struct Lookups {
    /// Generation and (casts a shadow, is seen through, is water).
    looks: Vec<crate::batch::Look>,
    /// `Flow::over`: the higher drawn after the lower.
    overs: Vec<u8>,
    /// None for a removed or empty mesh.
    bounds: Vec<(u32, Option<Vec4>)>,
    /// Pool page (ADR 0047), u32::MAX for own buffers: a page's depth draws are one multi-draw.
    pages: Vec<u32>,
    /// Index count, first index, base vertex, index into `levels` (u32::MAX: LOD0 only; ADR 0051).
    ranges: Vec<[u32; 4]>,
    levels: Vec<[[u32; 2]; 2 * lod::MAX_LEVELS]>,
}

impl Lookups {
    /// Index count, first index and base vertex; nothing of a removed mesh, which culling leaves out.
    fn range_of(&self, b: &Batch) -> [u32; 3] {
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

/// A pass's places in the batch order and its batches.
type PassList = (Vec<u32>, Vec<Batch>);

impl Renderer {
    /// With `motion` (a frame's, not a probe face's), last frame's models for the prepass.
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
        let (cam_f, cascade_f) = self.frusta();
        // A stale handle is drawn nowhere and counted, and panics in debug (ADR 0016, 0063).
        debug_assert!(
            items.iter().all(|it| self.tables.meshes.live(it.mesh.key())
                && self.tables.materials.live(it.material.key())),
            "a draw item of a removed mesh or material"
        );
        let mut lookups = std::mem::take(&mut self.scratch.lookups);
        self.fill_lookups(&mut lookups);
        let choosing = self.choosing();
        let hash = self.sort_items(items);
        let order = std::mem::take(&mut self.order_cache.1);
        mark("sorted");
        // Kept from frame to frame: a frame like the last allocates none (ADR 0040).
        let mut scratch = std::mem::take(&mut self.scratch);
        cull_items(
            &self.jobs,
            items,
            &order,
            &lookups,
            (&cam_f, &cascade_f),
            (self.view.hidden, self.view.shadeless),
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
        // A frame alone, not a mirror's picture nor a probe's face: those have no depth to ask.
        let culls = motion && self.multi_draw && self.occludes;
        if culls {
            occlusion::cut_batches(&mut scratch.passes[0].1, &mut scratch.cut);
        }
        mark("passes");
        face_batches(&self.jobs, faces, &mut scratch, &lookups.pages);
        mark("faces culled");
        let (mut lists, placed) = in_one_buffer(&mut scratch, faces.len());
        stats.shadow_instances += scratch.passes[1..]
            .iter()
            .map(|(slots, _)| slots.len() as u32)
            .sum::<u32>();
        self.count_geometry(stats, &lists, &left_out);
        // A stretch of a pass's batches is a stretch of draw arguments, one multi-draw (ADR 0047).
        let mut draw = 0u32;
        for b in lists.iter_mut().flatten() {
            b.draw = draw;
            draw += 1;
        }
        if self.multi_draw {
            self.write_draw_args(&lists, draw as u64, &lookups);
        }
        mark("args");
        let parted = parted(&mut scratch, lists);
        mark("faces");
        let passes: Vec<&cull::Frustum> = std::iter::once(&cam_f).chain(&cascade_f).collect();
        let (skin_batches, skin_prev) =
            self.skinned_instances(placed, motion, &passes, &mut stats.stale, &mut scratch);
        let people = if faces.iter().any(|f| f.people) {
            people_before(faces, &self.stood(&skin_batches, placed))
        } else {
            Vec::new()
        };
        let total = placed + scratch.skin_instances.len();
        self.grow_instances(total);
        let culls = culls && !parted.main.is_empty();
        if culls {
            self.write_occlusion(&parted.main, &lookups);
        }
        // True for the camera's (with the normal matrix), false for shadow passes (model alone).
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
            let list = (hash, items.len());
            self.write_motion(list, &order, &mut scratch, placed, &skin_prev);
        }
        self.scratch = scratch;
        self.order_cache.1 = order;
        mark("written");
        if self.profile.encode && self.frame.is_multiple_of(60) {
            eprintln!("shoal prepare: {marks:?}, {total} instances");
        }
        self.timings.prepare_marks = marks;
        self.scratch.lookups = lookups;
        let fringed = (skin_batches.iter()).any(|b| b.is_seen(0) && self.fringes(b));
        Prepared {
            main: parted.main,
            shadow: parted.shadow,
            faces: parted.faces,
            skin: skin_batches,
            people,
            clear: parted.clear,
            refracts,
            fringed,
            culls,
        }
    }

    /// The camera's, then each cascade's the sun casts in.
    fn frusta(&mut self) -> (cull::Frustum, Vec<cull::Frustum>) {
        let cam_f = cull::Frustum::new(&self.view.view_proj, true)
            .cut(self.view.far)
            .through(std::mem::take(&mut self.view.windows));
        let cascade_f = if self.view.sun_casts {
            (self
                .view
                .cascade_mats
                .iter()
                .take(self.view.cascades)
                .enumerate())
            .map(|(c, m)| {
                let reach = self.view.reach.get(c).into_iter().flatten().copied();
                cull::Frustum::new(m, false).cut(reach)
            })
            .collect()
        } else {
            Vec::new()
        };
        (cam_f, cascade_f)
    }

    /// ADR 0051.
    fn choosing(&self) -> lod::Choosing {
        lod::Choosing {
            settings: self.lod,
            eye: self.view.lod_eye.0,
            pixels_per_metre: self.view.lod_eye.1,
            texels: self
                .view
                .cascade_mats
                .map(|m| lod::cascade_texel(&m, SHADOW_SIZE)),
            least_pixels: self.view.least_pixels,
        }
    }

    fn write_occlusion(&mut self, main: &[Batch], lookups: &Lookups) {
        let meshes = &self.tables.meshes;
        let rows = main.iter().map(|b| {
            let ball = meshes.get(b.mesh.key()).map_or(Vec4::ZERO, |m| m.bounds);
            (b.start, b.count, ball, lookups.range_of(b))
        });
        self.occlusion.write(
            &self.ctx.device,
            &self.ctx.queue,
            self.view.lens,
            (&self.instances.buffer, &self.motion.prev_models),
            rows,
        );
    }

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
            m.map_or(0, |m| match m.desc.surface {
                Surface::Water(water) => water.flow.over(),
                _ => 0,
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

    /// By material, mesh, index; the same items as last frame (her body) keep last frame's order.
    fn sort_items(&mut self, items: &[DrawItem]) -> u64 {
        let s = &mut self.scratch;
        let keys = read_list(&self.jobs, items, &mut s.sort.read);
        let (last, order) = &mut self.order_cache;
        if *last != keys.hash || order.len() != items.len() {
            // Mostly a few things more or less than last frame's, else radix-sorted (ADR 0044).
            let mends = s.narrow && keys.narrow;
            let (read, mended) = (&s.sort.read, &mut s.sort.mended);
            if mends && mend_order((&s.pairs, order), read, mended) {
                std::mem::swap(order, mended);
            } else {
                let read = std::mem::take(&mut s.sort.read);
                order_into(items, &keys, &read, &mut s.sort, order);
                s.sort.read = read;
            }
            std::mem::swap(&mut s.pairs, &mut s.sort.read);
            (*last, s.narrow) = (keys.hash, keys.narrow);
        }
        keys.hash
    }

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

    /// Those of the batches that cast, each instance alone; `placed` come before them all.
    fn stood(&self, batches: &[SkinBatch], placed: usize) -> Vec<Stood> {
        let materials = &self.tables.materials;
        let hidden = self.view.hidden;
        let items = (self.skin.pending.iter())
            .filter(|it| materials.live(it.material.key()) && it.layers & hidden == 0);
        let casts = (batches.iter()).flat_map(|b| {
            let casts = self.material_gpu(b.material).casts_shadow;
            std::iter::repeat_n(casts, b.count as usize)
        });
        (items.zip(casts).zip(placed as u32..))
            .filter(|((_, casts), _)| *casts)
            .filter_map(|((it, _), instance)| {
                Some(Stood {
                    mesh: it.mesh,
                    instance,
                    ball: self.skin.ball(it)?,
                })
            })
            .collect()
    }

    /// The palette offset rides in the normal matrix's unused fourth column.
    fn skinned_instances(
        &mut self,
        placed: usize,
        motion: bool,
        passes: &[&cull::Frustum],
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
        let hidden = self.view.hidden;
        let drawn =
            |it: &&SkinnedItem| materials.live(it.material.key()) && it.layers & hidden == 0;
        for it in sk.iter().filter(drawn) {
            let mut normal = [[0.0f32; 4]; 4];
            normal[0][0] = it.wet.amount.clamp(0.0, 1.0);
            normal[0][1] = it.wet.below.min(1e30);
            normal[3][0] = it.palette_offset as f32;
            normal[3][1] = it.layers as f32;
            skin_instances.push(InstanceU {
                model: it.transform.to_cols_array_2d(),
                normal,
            });
            let n = (placed + skin_instances.len()) as u32 - 1;
            let sees = |ball: Vec4| {
                let each = passes.iter().enumerate();
                each.fold(0, |mask, (p, pass)| mask | u8::from(pass.sees(ball)) << p)
            };
            let seen = self.skin.ball(it).map_or(0, sees);
            match skin_batches.last_mut() {
                Some(b) if b.mesh == it.mesh && b.material == it.material => {
                    b.count += 1;
                    b.seen |= seen;
                }
                _ => skin_batches.push(SkinBatch {
                    mesh: it.mesh,
                    material: it.material,
                    start: n,
                    count: 1,
                    seen,
                }),
            }
        }
        let skin_models = &mut scratch.skin_models;
        skin_models.clear();
        skin_models.extend(skin_instances.iter().map(|i| i.model));
        let skin_hash =
            skinned::skin_hash(sk.iter().filter(drawn), self.skin.pending_palette.len());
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

    /// Every group binding the instance buffer is made again over the new one.
    fn grow_instances(&mut self, total: usize) {
        let needed = total.max(1) as u64;
        if needed <= self.instances.capacity {
            return;
        }
        self.instances.capacity = needed.next_power_of_two();
        let device = &self.ctx.device;
        self.instances.buffer = Instances::instance_buffer(device, self.instances.capacity);
        self.motion.grow(device, self.instances.capacity);
        self.occlusion
            .grow(device, &self.ctx.queue, self.instances.capacity);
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

    /// Shadow passes read the model alone (shadow.wgsl): normals only for the camera (ADR 0040).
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

    /// The same list sorts to the same order: last frame's model at the same place (ADR 0037).
    fn write_motion(
        &mut self,
        (hash, items): (u64, usize),
        order: &[u32],
        scratch: &mut Scratch,
        placed: usize,
        skin_prev: &[[[f32; 4]; 4]],
    ) {
        let s = scratch;
        let known = !self.reset && self.motion.knows_items();
        let same =
            known && self.motion.same_items(hash, items) && s.last_models.len() == order.len();
        if !same {
            s.names.clear();
            let pairs = &s.pairs;
            s.names
                .extend(order.iter().map(|&item| pairs[item as usize]));
            s.before.clear();
            if known {
                let last = (&s.last_names[..], &s.last_models[..]);
                motion::places_before(&self.jobs, (&s.names, &s.models), last, &mut s.before);
            }
            std::mem::swap(&mut s.names, &mut s.last_names);
        }
        let (main_slots, models, last) = (&s.passes[0].0, &s.models, &s.last_models);
        let before = &s.before;
        let place_of = |k: u32| match same {
            true => k,
            false => before.get(k as usize).copied().unwrap_or(motion::NEW),
        };
        let staged = (self.motion).first_models(&self.ctx.queue, main_slots.len());
        if let Some(mut view) = staged {
            let mut rest = view.slice(..);
            self.jobs.scope(|s| {
                for piece in main_slots.chunks(INSTANCES_PER_UPLOAD_JOB) {
                    let (head, tail) = rest.split_at(piece.len() * MODEL_SIZE);
                    rest = tail;
                    s.spawn(move |_| {
                        let (whole, _) = head.into_chunks::<MODEL_SIZE>();
                        for (out, &k) in whole.into_iter().zip(piece) {
                            let was = motion::prev_model(last, models[k as usize], place_of(k));
                            out.write(bytemuck::cast(was));
                        }
                    });
                }
            });
        }
        self.motion.write_models(&self.ctx.queue, placed, skin_prev);
        self.motion.keep_items(hash, items);
        std::mem::swap(&mut s.models, &mut s.last_models);
    }

    fn write_draw_args(&mut self, lists: &[Vec<Batch>], count: u64, lookups: &Lookups) {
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
            let [index_count, first_index, base_vertex] = lookups.range_of(b);
            let a = [index_count, b.count, first_index, base_vertex, b.start];
            out.write(bytemuck::cast(a));
        }
    }
}

/// Every pass's batches, their starts moved to where the pass's instances lie, and how many.
fn in_one_buffer(scratch: &mut Scratch, faces: usize) -> (Vec<Vec<Batch>>, usize) {
    // Camera, cascades, see-through, faces, then skinned; batch starts moved to their pass's.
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
    for (slots, batches) in &mut scratch.faces[..faces] {
        lay(slots.len(), std::mem::take(batches));
    }
    (lists, placed as usize)
}

/// `in_one_buffer`'s lists, each to its pass.
struct Parted {
    main: Vec<Batch>,
    shadow: Vec<Vec<Batch>>,
    clear: Vec<Batch>,
    faces: Vec<Vec<Batch>>,
}

fn parted(scratch: &mut Scratch, mut lists: Vec<Vec<Batch>>) -> Parted {
    let mut shadow = std::mem::take(&mut scratch.shadow_lists);
    let mut faces = std::mem::take(&mut scratch.face_lists);
    let (main, clear) = {
        let mut lists = lists.drain(..);
        let main = lists.next().unwrap_or_default();
        shadow.clear();
        shadow.extend(lists.by_ref().take(CASCADES));
        let clear = lists.next().unwrap_or_default();
        faces.clear();
        faces.extend(lists);
        (main, clear)
    };
    scratch.lists = lists;
    Parted {
        main,
        shadow,
        clear,
        faces,
    }
}

/// The page kept in `draw` meanwhile: draws are numbered only once the lists are laid.
fn by_buffers(pages: &[u32], batches: &mut [Batch]) {
    for b in batches.iter_mut() {
        b.draw = pages
            .get(b.mesh.index() as usize)
            .copied()
            .unwrap_or(u32::MAX);
    }
    batches.sort_unstable_by_key(|b| (b.draw, b.mesh.index(), b.lod));
}

fn cull_items(
    jobs: &shoal_jobs::JobPool,
    items: &[DrawItem],
    order: &[u32],
    lookups: &Lookups,
    (cam_f, cascade_f): (&cull::Frustum, &[cull::Frustum]),
    (hidden, shadeless): (u32, u32),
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
                    let shades = if it.layers & shadeless == 0 {
                        cascade_f
                    } else {
                        &[]
                    };
                    *out = match it.layers & hidden {
                        0 => Seen::of(it, bounds, looks, cam_f, shades),
                        _ => Seen::hidden(it),
                    };
                }
            });
        }
    });
}

/// Back to front (ADR 0028); whether any of them is water.
fn see_through_batches(
    eye: glam::Vec3,
    seen: &[Seen],
    overs: &[u8],
    clear_pass: &mut PassList,
) -> bool {
    let far_first = back_to_front(
        eye,
        seen.iter()
            .enumerate()
            .filter(|(_, v)| v.mask & SEEN_CLEAR != 0)
            .map(|(k, v)| {
                let over = overs.get(v.material.index() as usize).copied();
                let over = over.unwrap_or(0);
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

/// Mask bit 0 the camera, 1 + c a cascade; returns each pass's items too small (ADR 0051).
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
        // Depth only, so any order: by page then mesh, shared buffers bound once (ADR 0018, 0047).
        if p > 0 {
            by_buffers(pages, batches);
        }
    });
    left_out
}

/// Whom each face that holds people sees, within its lamp's reach.
fn people_before(faces: &[lights::FaceJob], stood: &[Stood]) -> Vec<Vec<Stood>> {
    let seen = |f: &lights::FaceJob| {
        let frustum = cull::Frustum::new(&f.view_proj, true);
        let reached =
            |b: Vec4| (b.truncate() - f.light_pos).length() <= f.range + b.w && frustum.sees(b);
        (stood.iter().copied())
            .filter(|one| f.people && reached(one.ball))
            .collect()
    };
    faces.iter().map(seen).collect()
}

/// Casters within a light's reach found once for its six faces, then each face's frustum.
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
                r.end = k + 1;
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
