//! A frame's passes cut into runs recorded in parallel, submitted in row order (ADR 0018).

use std::ops::Range;

use crate::occlusion::List;
use crate::{lights, Flow, FrameStats, MaterialHandle, MeshHandle, Prepared, Renderer, Surface};

/// Below this cost a run is not worth another thread and command buffer.
pub(crate) const MIN_RUN_COST: u64 = 3000;

pub(crate) const DEFAULT_RUNS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    Clusters,
    Faces,
    Cascade(usize),
    /// What of the camera's batches to draw first, by last frame's depth (ADR 0559).
    Guess,
    /// All of them, or a list where hidden ones are left out: the people come with the last.
    Depth(Option<List>),
    /// What the first ones' depth does not hide of the rest.
    Sift,
    /// The depth copy, then the screen-space passes (ADR 0036).
    Screen,
    /// Sky tables, aerial perspective, fog (ADR 0035); after the cascades and clusters it reads.
    Air,
    Lit,
    /// The transparent pass (ADR 0028).
    Clear,
    /// The HDR colour kept for the next frame's reflections and bounce (ADR 0036).
    History,
}

impl Pass {
    /// Its name among the GPU's steps (ADR 0050).
    pub(crate) fn label(self) -> &'static str {
        match self {
            Pass::Clusters => "light clusters",
            Pass::Faces => "cube faces",
            Pass::Cascade(0) => "cascade 0",
            Pass::Cascade(1) => "cascade 1",
            Pass::Cascade(2) => "cascade 2",
            Pass::Cascade(_) => "cascade 3+",
            Pass::Guess => "occlusion guess",
            Pass::Depth(Some(List::After)) => "depth prepass, the rest",
            Pass::Depth(_) => "depth prepass",
            Pass::Sift => "occlusion sift",
            Pass::Screen => "screen (depth copy, sea sum, hiz, gtao, ssr, ssgi, contact)",
            Pass::Air => "air",
            Pass::Lit => "lit",
            Pass::Clear => "clear (colour copy, see-through, sprites)",
            Pass::History => "history",
        }
    }

    fn cascade_label(c: usize) -> &'static str {
        ["shadow c0", "shadow c1", "shadow c2", "shadow c3+"][c.min(3)]
    }
}

pub(crate) struct PassTargets<'a> {
    pub faces: &'a [lights::FaceJob],
    /// The probe draws one.
    pub cascades: usize,
    pub depth: &'a wgpu::TextureView,
    pub mask: &'a wgpu::TextureView,
    pub normal: &'a wgpu::TextureView,
    /// Each pixel's motion (ADR 0037).
    pub velocity: &'a wgpu::TextureView,
    pub color: &'a wgpu::TextureView,
    /// Off for a probe face.
    pub screen: bool,
    pub sprites: bool,
    /// The transparent pass's reactive mask; none for a probe face.
    pub clear: Option<&'a wgpu::TextureView>,
    /// The transparent pass drawn even with nothing see-through, for the reactive mask (TAA).
    pub always_clear: bool,
    /// Off for a probe face, which reads the last frame's sky.
    pub air: bool,
    /// A mirror's picture: only so much of the targets drawn into, from their corner.
    pub part: Option<(u32, u32)>,
    /// The depth is given, shut outside a mirror's glass: kept, not cleared.
    pub shut: bool,
}

/// Of a picture's height, how far under its bars a lens's blur and a shutter's still reach.
const BARS_CLEAR: f32 = 0.05;

/// The rows at either end of a picture so many `high` that nothing of it is seen of.
fn under_bars(barred: f32, high: u32) -> u32 {
    let share = (barred - BARS_CLEAR).clamp(0.0, 0.4);
    (share * high as f32) as u32
}

impl PassTargets<'_> {
    fn keep_to_part(&self, pass: &mut wgpu::RenderPass) {
        if let Some((w, h)) = self.part {
            pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, w, h);
        }
    }

    /// When so, the sprites are drawn there, after the see-through items, not in the lit pass.
    pub fn draws_clear(&self, prep: &Prepared) -> bool {
        self.clear.is_some() && (self.always_clear || !prep.clear.is_empty() || prep.fringed)
    }

    pub fn shape(&self, prep: &Prepared, history: bool) -> Shape {
        Shape {
            faces: self.faces.len(),
            cascades: self.cascades,
            screen: self.screen,
            sprites: self.sprites,
            clear: self.draws_clear(prep),
            history: self.screen && history,
            air: self.air,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    pub faces: usize,
    pub cascades: usize,
    pub screen: bool,
    pub sprites: bool,
    /// The transparent pass, with the sprites in it rather than in the lit pass.
    pub clear: bool,
    pub history: bool,
    pub air: bool,
}

pub(crate) struct Plan {
    passes: Vec<(Pass, Range<usize>)>,
    costs: Vec<u32>,
}

impl Plan {
    /// `shared(a, b)`: whether meshes `a` and `b` draw from the same buffers (ADR 0047).
    pub fn new(
        prep: &Prepared,
        t: &Shape,
        sprite_runs: usize,
        shared: impl Fn(MeshHandle, MeshHandle) -> bool,
        multi_draw: bool,
    ) -> Plan {
        let mut plan = Plan {
            passes: Vec::new(),
            costs: Vec::new(),
        };
        // Costs in ~0.05 µs (software adapter): buffers 9, material 4, draw 2/3/9, multi 1.
        let seen = |pass: usize| prep.skin.iter().filter(|b| b.is_seen(pass)).count() as u32;
        let skin = seen(0);
        let costs = |batches: &[crate::Batch], draw: u32, binds_material: bool| -> Vec<u32> {
            let draw = if multi_draw { 1 } else { draw };
            let mut last: Option<&crate::Batch> = None;
            batches
                .iter()
                .map(|b| {
                    let mesh = last.is_none_or(|l| !shared(l.mesh, b.mesh));
                    let material = (binds_material || !multi_draw)
                        && last.is_none_or(|l| l.material != b.material);
                    last = Some(b);
                    draw + 9 * mesh as u32 + 4 * material as u32
                })
                .collect()
        };
        plan.push(Pass::Clusters, [2]);
        if t.faces > 0 {
            let faces = prep.faces[..t.faces].iter().enumerate();
            let people = |k: usize| prep.people.get(k).map_or(0, |all| 11 * all.len() as u32);
            plan.push(
                Pass::Faces,
                faces.map(|(k, f)| 8 + people(k) + costs(f, 2, false).iter().sum::<u32>()),
            );
        }
        for (c, batches) in prep.shadow.iter().enumerate().take(t.cascades) {
            plan.push(
                Pass::Cascade(c),
                (costs(batches, 2, false).into_iter()).chain([2 + 11 * seen(1 + c)]),
            );
        }
        let drawn = costs(&prep.main, 3, true);
        let last = if prep.culls {
            plan.push(Pass::Guess, [4]);
            plan.push(Pass::Depth(Some(List::First)), drawn.iter().copied());
            plan.push(Pass::Sift, [16]);
            Some(List::After)
        } else {
            None
        };
        plan.push(Pass::Depth(last), drawn.into_iter().chain([2 + 16 * skin]));
        if t.screen {
            // Some twenty fullscreen passes: the pyramid's mips and the parts'.
            plan.push(Pass::Screen, [60]);
        }
        if t.air {
            plan.push(Pass::Air, [8]);
        }
        let sprites = if t.sprites { 6 * sprite_runs as u32 } else { 0 };
        let clear = t.clear;
        let tail = 20 + 22 * skin + if clear { 0 } else { sprites };
        plan.push(
            Pass::Lit,
            costs(&prep.main, 9, true).into_iter().chain([tail]),
        );
        if clear {
            // The copy, the pass begun and hair's edges, each see-through batch, then the sprites.
            let fringe = if prep.fringed { 22 * skin } else { 0 };
            plan.push(
                Pass::Clear,
                [10 + fringe]
                    .into_iter()
                    .chain(costs(&prep.clear, 9, true))
                    .chain([2 + sprites]),
            );
        }
        if t.history {
            plan.push(Pass::History, [20]);
        }
        plan
    }

    fn push(&mut self, pass: Pass, costs: impl IntoIterator<Item = u32>) {
        let start = self.costs.len();
        self.costs.extend(costs);
        self.passes.push((pass, start..self.costs.len()));
    }

    /// `jobs` runs of equal cost, or with 0 up to `threads`, none cheaper than [`MIN_RUN_COST`].
    pub fn runs(&self, jobs: usize, threads: usize) -> Vec<Range<usize>> {
        match jobs {
            0 => cut(&self.costs, threads.min(DEFAULT_RUNS), MIN_RUN_COST),
            n => cut(&self.costs, n, 1),
        }
    }

    /// A run per pass, for timing each (`Profile::passes`).
    pub fn each_pass(&self) -> Vec<Range<usize>> {
        self.passes.iter().map(|(_, r)| r.clone()).collect()
    }

    pub fn cost(&self) -> u64 {
        self.costs.iter().map(|&c| u64::from(c)).sum()
    }

    pub fn run_cost(&self, run: Range<usize>) -> u64 {
        self.costs[run].iter().map(|&c| u64::from(c)).sum()
    }

    /// Each pass's steps within `run`, counted from the pass's own start.
    pub fn pieces(&self, run: Range<usize>) -> impl Iterator<Item = (Pass, Range<usize>)> + '_ {
        self.passes.iter().filter_map(move |(pass, r)| {
            let (s, e) = (run.start.max(r.start), run.end.min(r.end));
            (s < e).then(|| (*pass, s - r.start..e - r.start))
        })
    }
}

/// At most `jobs` non-empty runs of about equal cost, none under `min_cost` on average.
pub(crate) fn cut(costs: &[u32], jobs: usize, min_cost: u64) -> Vec<Range<usize>> {
    let total: u64 = costs.iter().map(|&c| u64::from(c)).sum();
    let jobs = jobs
        .min((total / min_cost.max(1)) as usize)
        .min(costs.len())
        .max(1);
    let mut runs = Vec::with_capacity(jobs);
    let (mut start, mut acc) = (0, 0u64);
    for (i, &c) in costs.iter().enumerate() {
        acc += u64::from(c);
        let next = runs.len() as u64 + 1;
        if next < jobs as u64 && acc * jobs as u64 >= total * next {
            runs.push(start..i + 1);
            start = i + 1;
        }
    }
    if start < costs.len() || runs.is_empty() {
        runs.push(start..costs.len());
    }
    runs
}

/// Buffers bound last in a pass, so parts of one `add_mesh_parts` do not bind them again.
#[derive(Default)]
struct Bound<'a> {
    buffers: Option<(&'a wgpu::Buffer, &'a wgpu::Buffer)>,
}

impl<'a> Bound<'a> {
    fn mesh(&mut self, pass: &mut wgpu::RenderPass<'_>, m: &'a crate::GpuMesh) {
        if let Some((v, i)) = self.buffers {
            if *v == m.vertices && *i == m.indices {
                return;
            }
        }
        pass.set_vertex_buffer(0, m.vertices.slice(..));
        pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
        self.buffers = Some((&m.vertices, &m.indices));
    }
}

/// Batch `b` drawn alone, at its level of detail (ADR 0051).
fn draw(pass: &mut wgpu::RenderPass<'_>, m: &crate::MeshSlot, b: &crate::Batch) {
    let (first, count) = m.range(b.lod);
    pass.draw_indexed(
        first..first + count,
        m.gpu.base_vertex,
        b.start..b.start + b.count,
    );
}

fn same_buffers(a: &crate::GpuMesh, b: &crate::GpuMesh) -> bool {
    a.vertices == b.vertices && a.indices == b.indices
}

impl Renderer {
    /// Returns the draw commands the batches took (a multi-draw counted once).
    pub(crate) fn record_run(
        &self,
        enc: &mut wgpu::CommandEncoder,
        plan: &Plan,
        run: Range<usize>,
        prep: &Prepared,
        t: &PassTargets,
        stats: &mut FrameStats,
    ) -> u32 {
        let mut commands = 0;
        let timer = &self.timer;
        for (pass, steps) in plan.pieces(run) {
            let step = timer.begin_step(enc, pass.label());
            match pass {
                Pass::Clusters => self.lights_gpu.build_clusters(enc, timer),
                Pass::Faces => commands += self.record_faces(enc, t.faces, prep, steps, stats),
                Pass::Cascade(c) => commands += self.record_cascade(enc, c, prep, steps, stats),
                Pass::Guess => self.occlusion.guess(enc, timer),
                Pass::Sift => self.occlusion.sift(enc, timer),
                Pass::Depth(list) => {
                    commands += self.record_depth(enc, prep, t, (steps, list), stats);
                }
                Pass::Screen => {
                    if self.ocean.is_some() || (t.draws_clear(prep) && prep.refracts) {
                        self.targets.copy_depth(enc);
                    }
                    // The sea's waves summed for this frame (ADR 0033).
                    if self.ocean.is_some() {
                        self.ocean_gpu
                            .simulate(&self.ctx.queue, enc, self.time, timer);
                    }
                    self.ripples
                        .simulate(&self.ctx.queue, enc, self.time, self.view.eye, timer);
                    self.screen_gpu.encode(enc, &self.indirect, timer);
                }
                Pass::Air => self.air.record(enc, timer, self.volumetrics),
                Pass::Lit => commands += self.record_lit(enc, prep, t, steps, stats),
                Pass::Clear => commands += self.record_clear(enc, prep, t, steps, stats),
                Pass::History => self.screen_gpu.encode_history(
                    enc,
                    &self.indirect,
                    &self.exposure_gpu.state,
                    timer,
                ),
            }
            timer.end_step(enc, step);
        }
        commands
    }

    /// Binds materials (group 1) if `materials`; a multi-draw per material and buffers (ADR 0047).
    fn draw_batches<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        bound: &mut Bound<'a>,
        batches: &[crate::Batch],
        materials: bool,
    ) -> u32 {
        self.draw_listed(pass, bound, (batches, None), materials)
    }

    /// The camera's batches, of each only the instances in `list`, if given one.
    fn draw_listed<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        bound: &mut Bound<'a>,
        (batches, list): (&[crate::Batch], Option<List>),
        materials: bool,
    ) -> u32 {
        let (args, from) = match list {
            Some(list) => self.occlusion.args(list),
            None => (&self.instances.draw_args, 0),
        };
        let mut material: Option<MaterialHandle> = None;
        let mut commands = 0;
        let mut k = 0;
        while k < batches.len() {
            let b = &batches[k];
            if materials && material != Some(b.material) {
                pass.set_bind_group(1, &self.material_gpu(b.material).bind_group, &[]);
                material = Some(b.material);
            }
            let m = self.mesh_gpu(b.mesh);
            bound.mesh(pass, m);
            if self.multi_draw {
                let mut end = k + 1;
                while end < batches.len() {
                    let next = &batches[end];
                    if (materials && next.material != b.material)
                        || !same_buffers(self.mesh_gpu(next.mesh), m)
                    {
                        break;
                    }
                    end += 1;
                }
                debug_assert_eq!(
                    batches[end - 1].draw - b.draw,
                    (end - k - 1) as u32,
                    "a pass's batches' draw arguments follow one another"
                );
                pass.multi_draw_indexed_indirect(
                    args,
                    from + u64::from(b.draw) * crate::DRAW_ARGS_SIZE,
                    (end - k) as u32,
                );
                k = end;
            } else {
                draw(pass, self.mesh_slot(b.mesh), b);
                k += 1;
            }
            commands += 1;
        }
        commands
    }

    /// In parallel on the pool, or in turn to time each alone; the buffers come in row order.
    pub(crate) fn record_runs(
        &self,
        plan: &Plan,
        runs: &[Range<usize>],
        prep: &Prepared,
        t: &PassTargets,
        stats: &mut FrameStats,
        parallel: bool,
    ) -> (Vec<wgpu::CommandBuffer>, u32, Vec<f64>) {
        let record = |run: &Range<usize>| {
            let clock = std::time::Instant::now();
            let mut enc = self
                .ctx
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("frame passes"),
                });
            let mut drawn = FrameStats::default();
            let commands = self.record_run(&mut enc, plan, run.clone(), prep, t, &mut drawn);
            // Finishing is most of wgpu's work, so it is done here, on this run's thread.
            let cmd = enc.finish();
            (cmd, drawn, commands, clock.elapsed().as_secs_f64() * 1e3)
        };
        let recorded = if parallel {
            self.jobs.par_map(runs, 1, record)
        } else {
            runs.iter().map(record).collect()
        };
        let mut cmds = Vec::with_capacity(recorded.len());
        let mut times = Vec::with_capacity(recorded.len());
        let mut all = 0;
        for (cmd, drawn, commands, ms) in recorded {
            stats.add_drawn(&drawn);
            cmds.push(cmd);
            all += commands;
            times.push(ms);
        }
        (cmds, all, times)
    }

    fn record_faces(
        &self,
        enc: &mut wgpu::CommandEncoder,
        faces: &[lights::FaceJob],
        prep: &Prepared,
        steps: Range<usize>,
        stats: &mut FrameStats,
    ) -> u32 {
        let mut commands = 0;
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("point shadows"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.lights_gpu.atlas_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.timer.render("point shadows"),
            ..Default::default()
        });
        let mut bound = Bound::default();
        for k in steps {
            let job = &faces[k];
            let (x, y, size) = self.lights_gpu.shadows.tiles.rect(job.slot, job.face);
            pass.set_viewport(x as f32, y as f32, size as f32, size as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, size, size);
            pass.set_pipeline(&self.pipelines.tile_clear);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.pipelines.point_shadow);
            let offset = (k as u64 * lights::FACE_UNIFORM_STRIDE) as u32;
            pass.set_bind_group(0, &self.lights_gpu.face_group, &[offset]);
            let batches = &prep.faces[k];
            commands += self.draw_batches(&mut pass, &mut bound, batches, false);
            stats.draw_calls += batches.len() as u32;
            let people = prep.people.get(k).filter(|all| !all.is_empty());
            let Some(people) = people else {
                continue;
            };
            pass.set_pipeline(&self.skin.lamp_shadow);
            pass.set_bind_group(1, &self.skin.palette_group, &[]);
            for one in people {
                let Some(m) = self.skin.mesh(one.mesh) else {
                    continue;
                };
                bound.mesh(&mut pass, m);
                pass.draw_indexed(
                    m.first_index..m.first_index + m.index_count,
                    0,
                    one.instance..one.instance + 1,
                );
                stats.draw_calls += 1;
                commands += 1;
            }
        }
        commands
    }

    fn record_cascade(
        &self,
        enc: &mut wgpu::CommandEncoder,
        c: usize,
        prep: &Prepared,
        steps: Range<usize>,
        stats: &mut FrameStats,
    ) -> u32 {
        let batches = &prep.shadow[c];
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow.layer_views[c],
                depth_ops: Some(wgpu::Operations {
                    load: if steps.start == 0 {
                        wgpu::LoadOp::Clear(1.0)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.timer.render(Pass::cascade_label(c)),
            ..Default::default()
        });
        let mut laps = self.timer.laps(&mut pass);
        pass.set_pipeline(&self.pipelines.shadow);
        pass.set_bind_group(0, &self.shadow.bind_groups[c], &[]);
        let mut bound = Bound::default();
        let mine = &batches[steps.start.min(batches.len())..steps.end.min(batches.len())];
        let mut commands = self.draw_batches(&mut pass, &mut bound, mine, false);
        stats.draw_calls += mine.len() as u32;
        laps.lap(&mut pass, "shadows: items");
        if steps.end > batches.len() && !prep.skin.is_empty() {
            pass.set_pipeline(&self.skin.shadow);
            pass.set_bind_group(0, &self.shadow.bind_groups[c], &[]);
            pass.set_bind_group(1, &self.skin.palette_group, &[]);
            for b in prep.skin.iter().filter(|b| b.is_seen(1 + c)) {
                let casts = self.material_gpu(b.material).casts_shadow;
                let Some(m) = self.skin.mesh(b.mesh).filter(|_| casts) else {
                    continue;
                };
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(
                    m.first_index..m.first_index + m.index_count,
                    0,
                    b.start..b.start + b.count,
                );
                stats.draw_calls += 1;
                commands += 1;
            }
            laps.lap(&mut pass, "shadows: people");
        }
        commands
    }

    /// Depth, sea mask, normals and motion for the screen-space passes; spares the lit overdraw.
    fn record_depth(
        &self,
        enc: &mut wgpu::CommandEncoder,
        prep: &Prepared,
        t: &PassTargets,
        (steps, list): (Range<usize>, Option<List>),
        stats: &mut FrameStats,
    ) -> u32 {
        let batches = &prep.main;
        let first = steps.start == 0 && list != Some(List::After);
        let colour = |view, clear| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: if first {
                        wgpu::LoadOp::Clear(clear)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        // Where nothing is drawn, the resolve takes the camera's motion.
        let still = crate::taa::NO_VELOCITY as f64;
        let still = wgpu::Color {
            r: still,
            g: still,
            b: 0.0,
            a: 0.0,
        };
        let none = wgpu::Color::TRANSPARENT;
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("depth prepass"),
            color_attachments: &[
                colour(t.mask, none),
                colour(t.normal, none),
                colour(t.velocity, still),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: t.depth,
                depth_ops: Some(wgpu::Operations {
                    load: if first && !t.shut {
                        wgpu::LoadOp::Clear(0.0)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.timer.render("depth prepass"),
            ..Default::default()
        });
        t.keep_to_part(&mut pass);
        let mut laps = self.timer.laps(&mut pass);
        pass.set_pipeline(&self.pipelines.pbr_depth);
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        let mut bound = Bound::default();
        let mine = &batches[steps.start.min(batches.len())..steps.end.min(batches.len())];
        let mut commands = self.draw_listed(&mut pass, &mut bound, (mine, list), true);
        if list != Some(List::After) {
            stats.draw_calls += mine.len() as u32;
        }
        laps.lap(&mut pass, "depth prepass: items");
        if steps.end > batches.len() && !prep.skin.is_empty() {
            pass.set_pipeline(self.skin.depth.of(false));
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(2, &self.skin.palette_group, &[]);
            for b in prep.skin.iter().filter(|b| b.is_seen(0)) {
                let Some(m) = self.skin.mesh(b.mesh) else {
                    continue;
                };
                pass.set_pipeline(self.skin.depth.of(self.fringes(b)));
                pass.set_bind_group(1, &self.material_gpu(b.material).bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(
                    m.first_index..m.first_index + m.index_count,
                    0,
                    b.start..b.start + b.count,
                );
                stats.draw_calls += 1;
                commands += 1;
            }
            laps.lap(&mut pass, "depth prepass: people");
        }
        commands
    }

    fn begin_lit<'e>(
        &self,
        enc: &'e mut wgpu::CommandEncoder,
        t: &PassTargets,
        label: &'static str,
        clear: bool,
    ) -> wgpu::RenderPass<'e> {
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: t.color,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: t.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.timer.render(label),
            ..Default::default()
        });
        t.keep_to_part(&mut pass);
        pass
    }

    fn record_lit(
        &self,
        enc: &mut wgpu::CommandEncoder,
        prep: &Prepared,
        t: &PassTargets,
        steps: Range<usize>,
        stats: &mut FrameStats,
    ) -> u32 {
        let batches = &prep.main;
        let mut pass = self.begin_lit(enc, t, "main", steps.start == 0);
        let mut laps = self.timer.laps(&mut pass);
        pass.set_pipeline(&self.pipelines.pbr);
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        let mut bound = Bound::default();
        let mine = &batches[steps.start.min(batches.len())..steps.end.min(batches.len())];
        let list = prep.culls.then_some(List::All);
        let mut commands = self.draw_listed(&mut pass, &mut bound, (mine, list), true);
        self.count_drawn(mine, stats);
        laps.lap(&mut pass, "main: items");
        if steps.end <= batches.len() {
            return commands;
        }
        if !prep.skin.is_empty() {
            pass.set_pipeline(self.skin.pbr.of(false));
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(2, &self.skin.palette_group, &[]);
            for b in prep.skin.iter().filter(|b| b.is_seen(0)) {
                let Some(m) = self.skin.mesh(b.mesh) else {
                    continue;
                };
                pass.set_pipeline(self.skin.pbr.of(self.fringes(b)));
                pass.set_bind_group(1, &self.material_gpu(b.material).bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(
                    m.first_index..m.first_index + m.index_count,
                    0,
                    b.start..b.start + b.count,
                );
                stats.draw_calls += 1;
                stats.instances += b.count;
                stats.triangles += u64::from(m.index_count / 3) * u64::from(b.count);
                commands += 1;
            }
            laps.lap(&mut pass, "main: people");
        }
        // The sea is seen through and mirrors what is drawn: a pass of its own, after a copy.
        if self.ocean.is_some() && t.screen {
            drop(pass);
            self.targets.copy_color(enc);
            pass = self.begin_lit(enc, t, "sea", false);
            laps = self.timer.laps(&mut pass);
        }
        if self.ocean.is_some() {
            self.ocean_gpu.draw(&mut pass, &self.frame_bind_group);
            laps.lap(&mut pass, "main: sea");
        }
        pass.set_pipeline(&self.pipelines.sky);
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        pass.draw(0..3, 0..1);
        laps.lap(&mut pass, "main: sky");
        if t.sprites && !t.draws_clear(prep) {
            self.record_sprites(&mut pass, stats, false);
            laps.lap(&mut pass, "main: sprites");
        }
        commands
    }

    fn count_drawn(&self, batches: &[crate::Batch], stats: &mut FrameStats) {
        for b in batches {
            stats.draw_calls += 1;
            stats.instances += b.count;
            let (_, indices) = self.mesh_slot(b.mesh).range(b.lod);
            stats.triangles += u64::from(indices / 3) * u64::from(b.count);
        }
    }

    fn record_sprites(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        stats: &mut FrameStats,
        reactive: bool,
    ) {
        stats.sprite_runs = self
            .sprites_gpu
            .draw(pass, &self.frame_bind_group, reactive);
        stats.sprites = self.sprites_gpu.runs.iter().map(|r| r.count).sum();
        stats.draw_calls += stats.sprite_runs;
    }

    /// Of what is see-through, `Flow::Torrent`'s: many faces deep, and whole for the most part.
    pub(crate) fn simulated<'a>(
        &'a self,
        prep: &'a Prepared,
    ) -> impl Iterator<Item = &'a crate::Batch> {
        (prep.clear.iter()).filter(|b| match self.material_gpu(b.material).desc.surface {
            Surface::Water(water) => matches!(water.flow, Flow::Torrent { .. }),
            _ => false,
        })
    }

    pub(crate) fn fringes(&self, b: &crate::batch::SkinBatch) -> bool {
        self.material_gpu(b.material).desc.shading.fringed()
    }

    /// Hair's edges (ADR 0447), before what is see-through is laid over them, but for a film's water.
    fn record_fringe(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        prep: &Prepared,
        stats: &mut FrameStats,
    ) -> u32 {
        pass.set_pipeline(&self.skin.fringe);
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        pass.set_bind_group(2, &self.skin.palette_group, &[]);
        let mut commands = 0;
        let seen = prep.skin.iter().filter(|b| b.is_seen(0));
        for b in seen.filter(|b| self.fringes(b)) {
            let Some(m) = self.skin.mesh(b.mesh) else {
                continue;
            };
            pass.set_bind_group(1, &self.material_gpu(b.material).bind_group, &[]);
            pass.set_vertex_buffer(0, m.vertices.slice(..));
            pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(
                m.first_index..m.first_index + m.index_count,
                0,
                b.start..b.start + b.count,
            );
            stats.draw_calls += 1;
            commands += 1;
        }
        commands
    }

    /// Its nearest faces' depth, that none behind them is shaded.
    fn record_fronts(&self, pass: &mut wgpu::RenderPass<'_>, prep: &Prepared) -> u32 {
        pass.set_pipeline(&self.pipelines.clear_front);
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        pass.set_bind_group(2, &self.clear_group, &[]);
        self.simulated(prep)
            .map(|b| self.draw_batches(pass, &mut Bound::default(), std::slice::from_ref(b), true))
            .sum()
    }

    /// ADR 0028: tested against `depth`, `first` of the frame's to clear the reactive mask.
    fn begin_clear<'a>(
        &self,
        enc: &'a mut wgpu::CommandEncoder,
        t: &PassTargets,
        depth: &wgpu::TextureView,
        first: bool,
    ) -> wgpu::RenderPass<'a> {
        let reactive = t
            .clear
            .expect("the transparent pass is drawn with its reactive mask");
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: t.color,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: reactive,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: match first {
                            true => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            false => wgpu::LoadOp::Load,
                        },
                        store: wgpu::StoreOp::Store,
                    },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: t.velocity,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                }),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.timer.render("clear"),
            ..Default::default()
        });
        // No mirror looks for what is see-through: where bars lie over it, it is not drawn.
        let (wide, high) = self.scene;
        let from = under_bars(self.barred, high);
        pass.set_scissor_rect(0, from, wide, high - 2 * from);
        pass
    }

    /// ADR 0028: tested against the prepass and the sea; her water's depth is laid for the sprites.
    fn record_clear(
        &self,
        enc: &mut wgpu::CommandEncoder,
        prep: &Prepared,
        t: &PassTargets,
        steps: Range<usize>,
        stats: &mut FrameStats,
    ) -> u32 {
        let mut commands = 0;
        let first = steps.start == 0;
        if first && prep.refracts {
            self.targets.copy_color(enc);
        }
        // Step 0 is the copy; step 1 + b batch b; the last the sprites.
        let batches = &prep.clear;
        let (from, to) = (
            steps.start.saturating_sub(1).min(batches.len()),
            steps.end.saturating_sub(1).min(batches.len()),
        );
        let last = steps.end > batches.len() + 1;
        let front = (self.targets.front_depth_view.as_ref())
            .filter(|_| self.simulated(prep).next().is_some());
        // Simulated water hides what is behind it: laid first, hair's edges before it were gone.
        let fringed_last = last && prep.fringed && front.is_some();
        let tested = front.filter(|_| first || from < to || fringed_last);
        if let (true, Some(front)) = (first, front) {
            crate::targets::copy_whole(enc, t.depth, front);
        }
        let mut pass = self.begin_clear(enc, t, tested.unwrap_or(t.depth), first);
        let mut laps = self.timer.laps(&mut pass);
        if first && prep.fringed && front.is_none() {
            commands += self.record_fringe(&mut pass, prep, stats);
            laps.lap(&mut pass, "clear: hair");
        }
        if first && front.is_some() {
            commands += self.record_fronts(&mut pass, prep);
        }
        if from < to {
            pass.set_pipeline(&self.pipelines.clear);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(2, &self.clear_group, &[]);
            let mut bound = Bound::default();
            let mine = &batches[from..to];
            // Back to front: a multi-draw keeps its draws' order.
            commands += self.draw_batches(&mut pass, &mut bound, mine, true);
            self.count_drawn(mine, stats);
            laps.lap(&mut pass, "clear: items");
        }
        if fringed_last {
            commands += self.record_fringe(&mut pass, prep, stats);
            laps.lap(&mut pass, "clear: hair");
        }
        if last && t.sprites {
            // Mist hangs over water and through it: the sprites are not tested against its faces.
            if tested.is_some() {
                drop(pass);
                pass = self.begin_clear(enc, t, t.depth, false);
                laps = self.timer.laps(&mut pass);
            }
            if prep.refracts && !self.sprites_gpu.runs.is_empty() {
                pass.set_pipeline(&self.pipelines.hides);
                pass.set_bind_group(0, &self.frame_bind_group, &[]);
                pass.set_bind_group(2, &self.clear_group, &[]);
                commands += self.draw_batches(&mut pass, &mut Bound::default(), batches, true);
            }
            self.record_sprites(&mut pass, stats, true);
            laps.lap(&mut pass, "clear: sprites");
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covers(runs: &[Range<usize>], len: usize) {
        assert_eq!(runs.first().map(|r| r.start), Some(0));
        assert_eq!(runs.last().map(|r| r.end), Some(len));
        for w in runs.windows(2) {
            assert_eq!(w[0].end, w[1].start, "runs follow on: {runs:?}");
        }
        assert!(
            runs.iter().all(|r| !r.is_empty()),
            "no run is empty: {runs:?}"
        );
    }

    #[test]
    fn under_bars_nothing_is_drawn_but_what_a_blur_reaches() {
        let rows = [0.0, BARS_CLEAR, 0.1285, 0.9].map(|barred| under_bars(barred, 1000));
        assert_eq!(rows, [0, 0, 78, 400]);
    }

    #[test]
    fn one_job_is_one_run_over_everything() {
        let costs = vec![1u32; 5000];
        assert_eq!(cut(&costs, 1, MIN_RUN_COST), vec![0..5000]);
    }

    #[test]
    fn runs_cover_the_row_in_order_and_share_it_evenly() {
        let costs: Vec<u32> = (0..6000).map(|i| 1 + (i % 7 == 0) as u32).collect();
        let total: u64 = costs.iter().map(|&c| u64::from(c)).sum();
        for jobs in [2, 3, 5, 8] {
            let runs = cut(&costs, jobs, 100);
            assert_eq!(runs.len(), jobs);
            covers(&runs, costs.len());
            for r in &runs {
                let c: u64 = costs[r.clone()].iter().map(|&c| u64::from(c)).sum();
                assert!(
                    c.abs_diff(total / jobs as u64) <= 2,
                    "{jobs} jobs: {c} of {total}"
                );
            }
        }
    }

    #[test]
    fn a_small_frame_is_not_cut_finer_than_it_is_worth() {
        let costs = vec![1u32; 1000];
        let runs = cut(&costs, 8, 400);
        assert_eq!(runs.len(), 2);
        covers(&runs, 1000);
        assert_eq!(cut(&[1, 1, 1], 8, 400), vec![0..3]);
    }

    #[test]
    fn a_dear_step_does_not_leave_an_empty_run() {
        let mut costs = vec![1u32; 100];
        costs[50] = 100_000;
        let runs = cut(&costs, 6, 100);
        covers(&runs, costs.len());
        assert!(runs.len() <= 6);
    }

    fn prepared(main: usize, clear: usize) -> Prepared {
        let batch = |k: usize| crate::Batch {
            mesh: MeshHandle::placeholder(k as u32),
            material: MaterialHandle::placeholder(0),
            start: k as u32,
            count: 1,
            draw: k as u32,
            lod: 0,
        };
        Prepared {
            main: (0..main).map(batch).collect(),
            shadow: (0..4).map(|_| (0..main).map(batch).collect()).collect(),
            faces: Vec::new(),
            skin: Vec::new(),
            people: Vec::new(),
            clear: (0..clear).map(batch).collect(),
            refracts: false,
            fringed: false,
            culls: false,
        }
    }

    fn order(plan: &Plan) -> Vec<Pass> {
        plan.passes.iter().map(|(p, _)| *p).collect()
    }

    #[test]
    fn the_screen_step_follows_the_prepass_and_the_history_ends_the_frame() {
        let frame = Shape {
            faces: 0,
            cascades: 4,
            screen: true,
            sprites: true,
            clear: true,
            history: true,
            air: true,
        };
        let prep = prepared(5, 2);
        let plan = Plan::new(&prep, &frame, 1, |a, b| a == b, false);
        let c = Pass::Cascade;
        assert_eq!(
            order(&plan),
            vec![
                Pass::Clusters,
                c(0),
                c(1),
                c(2),
                c(3),
                Pass::Depth(None),
                Pass::Screen,
                Pass::Air,
                Pass::Lit,
                Pass::Clear,
                Pass::History,
            ]
        );
        let unread = Shape {
            clear: false,
            history: false,
            ..frame
        };
        let plan = Plan::new(&prep, &unread, 1, |a, b| a == b, false);
        assert_eq!(
            order(&plan)[5..],
            [Pass::Depth(None), Pass::Screen, Pass::Air, Pass::Lit]
        );
        let culled = Prepared {
            culls: true,
            ..prepared(5, 2)
        };
        let plan = Plan::new(&culled, &unread, 1, |a, b| a == b, true);
        assert_eq!(
            order(&plan)[5..],
            [
                Pass::Guess,
                Pass::Depth(Some(List::First)),
                Pass::Sift,
                Pass::Depth(Some(List::After)),
                Pass::Screen,
                Pass::Air,
                Pass::Lit
            ]
        );
        let probe_face = Shape {
            cascades: 1,
            screen: false,
            sprites: false,
            clear: false,
            history: false,
            air: false,
            ..frame
        };
        let plan = Plan::new(&prep, &probe_face, 0, |a, b| a == b, false);
        assert_eq!(
            order(&plan),
            vec![Pass::Clusters, c(0), Pass::Depth(None), Pass::Lit]
        );
    }

    #[test]
    fn pieces_split_a_pass_where_a_run_ends() {
        let mut plan = Plan {
            passes: Vec::new(),
            costs: Vec::new(),
        };
        plan.push(Pass::Clusters, [1]);
        plan.push(Pass::Cascade(0), [1; 10]);
        plan.push(Pass::Lit, [1; 5]);
        assert_eq!(plan.cost(), 16);
        let a: Vec<_> = plan.pieces(0..6).collect();
        assert_eq!(a, vec![(Pass::Clusters, 0..1), (Pass::Cascade(0), 0..5)]);
        let b: Vec<_> = plan.pieces(6..16).collect();
        assert_eq!(b, vec![(Pass::Cascade(0), 5..10), (Pass::Lit, 0..5)]);
        assert_eq!(plan.run_cost(6..16), 10);
    }
}
