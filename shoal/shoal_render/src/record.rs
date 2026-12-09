//! A frame's passes cut into runs of steps, each run recorded and finished on its own command
//! encoder, the runs on several threads at once (ADR 0018).
//!
//! The passes are laid end to end as one row of steps (a draw, a cube face, a pass of its own
//! such as the light clusters). A run is a stretch of that row; the runs are submitted in row
//! order, so the GPU does the same work in the same order as one encoder would. A pass a cut
//! falls inside is begun again in the next run, loading what the first part stored instead of
//! clearing it.

use std::ops::Range;

use crate::{lights, FrameStats, MaterialHandle, MeshHandle, Prepared, Renderer};

/// Below this many steps' cost a run is not worth another thread and command buffer.
pub(crate) const MIN_RUN_COST: u64 = 3000;

/// At most this many runs by default (`Renderer::record_jobs` 0).
pub(crate) const DEFAULT_RUNS: usize = 8;

/// One of a frame's passes, in the order they are recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    /// The light clusters' compute pass: one step.
    Clusters,
    /// Point-light cube faces into the atlas: a step per face.
    Faces,
    /// Sun cascade `c`: a step per batch, then one for the skinned.
    Cascade(usize),
    /// The depth prepass: a step per batch, then one for the skinned.
    Depth,
    /// The copy of the prepass depth the sea and water read, then the screen-space passes
    /// (ADR 0036): the nearest-depth pyramid, GTAO, the reflections, the bounce and the contact
    /// shadows. One step.
    Screen,
    /// The air (ADR 0035): the sky's tables, its SH, the aerial perspective and the fog, after
    /// the sun's cascades and the light clusters it reads: one step.
    Air,
    /// The lit pass: a step per batch, then one for the skinned, the sea, the sky and the
    /// sprites (when no see-through item is drawn).
    Lit,
    /// The transparent pass (ADR 0028), when a see-through item is seen: the copy of the lit
    /// pass's colour water reads (when water is seen) and a step per batch, back to front, then
    /// one for the sprites.
    Clear,
    /// The frame's HDR colour into the history the next frame's reflections and bounce read
    /// (ADR 0036), when they are on: one step.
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
            Pass::Depth => "depth prepass",
            Pass::Screen => "screen (depth copy, sea sum, hiz, gtao, ssr, ssgi, contact)",
            Pass::Air => "air",
            Pass::Lit => "lit",
            Pass::Clear => "clear (colour copy, see-through, sprites)",
            Pass::History => "history",
        }
    }

    /// Its render pass's name among the GPU's passes, for a cascade.
    fn cascade_label(c: usize) -> &'static str {
        ["shadow c0", "shadow c1", "shadow c2", "shadow c3+"][c.min(3)]
    }
}

/// Where a frame's passes draw, and what they draw beside the items.
pub(crate) struct PassTargets<'a> {
    pub faces: &'a [lights::FaceJob],
    /// Sun cascades drawn (the probe draws one).
    pub cascades: usize,
    pub depth: &'a wgpu::TextureView,
    /// The depth prepass's colour targets: the sea mask, and the normals and roughness the
    /// screen-space passes read.
    pub mask: &'a wgpu::TextureView,
    pub normal: &'a wgpu::TextureView,
    /// The depth prepass's third colour target: each pixel's motion (ADR 0037).
    pub velocity: &'a wgpu::TextureView,
    pub color: &'a wgpu::TextureView,
    /// Whether the screen-space passes run (a frame's, not a probe face's).
    pub screen: bool,
    pub sprites: bool,
    /// Whether see-through items are drawn (a frame's, not a probe face's), and the reactive
    /// mask the transparent pass writes beside the colour.
    pub clear: Option<&'a wgpu::TextureView>,
    /// Whether the transparent pass is drawn even with no see-through item seen, for the
    /// sprites to write the reactive mask and for the mask to be cleared (TAA).
    pub always_clear: bool,
    /// Whether the air step runs (a frame's; a probe face reads the last frame's sky).
    pub air: bool,
}

impl PassTargets<'_> {
    /// Whether the transparent pass is drawn over `prep`: the sprites are drawn there, after
    /// the see-through items, rather than in the lit pass.
    pub fn draws_clear(&self, prep: &Prepared) -> bool {
        self.clear.is_some() && (self.always_clear || !prep.clear.is_empty())
    }

    /// Which passes these targets draw over `prep`; `history` whether the frame ends drawing
    /// the history.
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

/// Which of a frame's passes are drawn, beside its items.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    /// Cube faces due.
    pub faces: usize,
    /// Sun cascades drawn.
    pub cascades: usize,
    /// The screen-space step after the prepass.
    pub screen: bool,
    pub sprites: bool,
    /// The transparent pass (and the sprites in it rather than in the lit pass).
    pub clear: bool,
    /// The history at the end.
    pub history: bool,
    /// The air step (ADR 0035), after the screen-space step.
    pub air: bool,
}

/// A frame's passes in order, each with its steps' range in the row, and every step's cost.
pub(crate) struct Plan {
    passes: Vec<(Pass, Range<usize>)>,
    costs: Vec<u32>,
}

impl Plan {
    /// The passes `t` asks for over the batches of `prep`, with `sprite_runs` sprite draws;
    /// `shared(a, b)` says whether meshes `a` and `b` draw from the same buffers; `multi_draw`
    /// whether the batches are drawn as multi-draws (ADR 0047).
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
        // Costs in about 0.05 µs, as timed pass by pass on the software adapter
        // (`Profile::passes`): binding a mesh's buffers costs 9, a material 4, a draw 2 in
        // a shadow pass, 3 in the depth prepass and 9 in the lit pass, a cube face itself 8.
        // A batch in a multi-draw costs about 1 in any pass (wgpu's check of its arguments), on
        // the noop backend (ADR 0047); a new multi-draw is begun where the buffers or the
        // material change (a shadow pass or cube face binds none), which their binding covers.
        let skin = prep.skin.len() as u32;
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
            let faces = prep.faces[..t.faces].iter();
            plan.push(
                Pass::Faces,
                faces.map(|f| 8 + costs(f, 2, false).iter().sum::<u32>()),
            );
        }
        for (c, batches) in prep.shadow.iter().enumerate().take(t.cascades) {
            plan.push(
                Pass::Cascade(c),
                costs(batches, 2, false).into_iter().chain([2 + 11 * skin]),
            );
        }
        plan.push(
            Pass::Depth,
            costs(&prep.main, 3, true)
                .into_iter()
                .chain([2 + 16 * skin]),
        );
        if t.screen {
            // Some twenty fullscreen passes begun: the pyramid's mips and the parts'.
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
            // The copy and the pass begun, each see-through batch, then the sprites.
            plan.push(
                Pass::Clear,
                [10].into_iter()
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

    /// The row cut into runs of about equal cost: `jobs` of them when asked for (fewer only
    /// when there are fewer steps); with 0, as many as `threads` (at most [`DEFAULT_RUNS`]) but
    /// none cheaper than [`MIN_RUN_COST`].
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

    /// The whole row's cost.
    pub fn cost(&self) -> u64 {
        self.costs.iter().map(|&c| u64::from(c)).sum()
    }

    /// The cost of a run.
    pub fn run_cost(&self, run: Range<usize>) -> u64 {
        self.costs[run].iter().map(|&c| u64::from(c)).sum()
    }

    /// What of each pass falls in `run`: the pass and its own steps there.
    pub fn pieces(&self, run: Range<usize>) -> impl Iterator<Item = (Pass, Range<usize>)> + '_ {
        self.passes.iter().filter_map(move |(pass, r)| {
            let (s, e) = (run.start.max(r.start), run.end.min(r.end));
            (s < e).then(|| (*pass, s - r.start..e - r.start))
        })
    }
}

/// Cuts a row of step costs into at most `jobs` consecutive, non-empty runs of about equal
/// cost, none (but a lone run) cheaper than `min_cost` on average. Together the runs cover
/// the row in order.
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

/// The vertex and index buffers bound last in a pass, so a draw of the same mesh (or of
/// another part of the same `add_mesh_parts`) does not bind them again.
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

/// Batch `b` of mesh `m` drawn alone, at its level of detail (ADR 0051).
fn draw(pass: &mut wgpu::RenderPass<'_>, m: &crate::MeshSlot, b: &crate::Batch) {
    let (first, count) = m.range(b.lod);
    pass.draw_indexed(
        first..first + count,
        m.gpu.base_vertex,
        b.start..b.start + b.count,
    );
}

/// Whether two meshes draw from the same buffers.
fn same_buffers(a: &crate::GpuMesh, b: &crate::GpuMesh) -> bool {
    a.vertices == b.vertices && a.indices == b.indices
}

impl Renderer {
    /// Records the pieces of `plan` in `run` into `enc`, counting what they draw in `stats`;
    /// returns how many draw commands the batches took (a multi-draw counted once).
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
            // Each piece is a step of the GPU's times (ADR 0050).
            let step = timer.begin_step(enc, pass.label());
            match pass {
                Pass::Clusters => self.lights_gpu.build_clusters(enc, timer),
                Pass::Faces => commands += self.record_faces(enc, t.faces, prep, steps, stats),
                Pass::Cascade(c) => commands += self.record_cascade(enc, c, prep, steps, stats),
                Pass::Depth => commands += self.record_depth(enc, prep, t, steps, stats),
                Pass::Screen => {
                    if self.ocean.is_some() || (t.draws_clear(prep) && prep.refracts) {
                        self.targets.copy_depth(enc);
                    }
                    // The sea's waves summed for this frame (ADR 0033), before the lit pass.
                    if self.ocean.is_some() {
                        self.ocean_gpu
                            .simulate(&self.ctx.queue, enc, self.time, timer);
                    }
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

    /// Draws `batches`, a stretch of one pass's (their draw arguments one after another), into
    /// `pass`; with `materials`, binding each one's material (group 1) as it changes. As
    /// multi-draws (ADR 0047) when on: each run of batches of one material over the same buffers
    /// is one, the same draws in the same order. Returns the draw commands recorded.
    fn draw_batches<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        bound: &mut Bound<'a>,
        batches: &[crate::Batch],
        materials: bool,
    ) -> u32 {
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
                    &self.instances.draw_args,
                    u64::from(b.draw) * crate::DRAW_ARGS_SIZE,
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

    /// Records every run of `plan`, each on an encoder of its own, the runs in parallel on the
    /// renderer's pool (or one after another on this thread, to time them alone); returns
    /// their command buffers in row order, what they drew, the batches' draw commands, and each
    /// run's recording time.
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
            // wgpu checks and encodes a pass's commands when its encoder is finished: that
            // is most of the work, so it is done here, on this run's thread.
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

    /// Cube faces `steps` of the faces due this frame.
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
            let (x, y, size) = lights::face_rect(job.slot, job.face);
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
        }
        commands
    }

    /// Steps `steps` of sun cascade `c`: its batches, then its skinned casters.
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
            for b in &prep.skin {
                if !self.material_gpu(b.material).casts_shadow {
                    continue;
                }
                let m = &self.skin.meshes[b.mesh.0 as usize];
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

    /// Steps `steps` of the depth prepass (opaque depth, the sea mask and the normals for the
    /// screen-space passes, and no overdraw in the lit pass): its batches, then the skinned.
    fn record_depth(
        &self,
        enc: &mut wgpu::CommandEncoder,
        prep: &Prepared,
        t: &PassTargets,
        steps: Range<usize>,
        stats: &mut FrameStats,
    ) -> u32 {
        let batches = &prep.main;
        let first = steps.start == 0;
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
        // Where nothing is drawn, no motion of an item's: the resolve takes the camera's there.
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
                    load: if first {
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
        let mut laps = self.timer.laps(&mut pass);
        pass.set_pipeline(&self.pipelines.pbr_depth);
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        let mut bound = Bound::default();
        let mine = &batches[steps.start.min(batches.len())..steps.end.min(batches.len())];
        let mut commands = self.draw_batches(&mut pass, &mut bound, mine, true);
        stats.draw_calls += mine.len() as u32;
        laps.lap(&mut pass, "depth prepass: items");
        if steps.end > batches.len() && !prep.skin.is_empty() {
            pass.set_pipeline(&self.skin.depth);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(2, &self.skin.palette_group, &[]);
            for b in &prep.skin {
                pass.set_bind_group(1, &self.material_gpu(b.material).bind_group, &[]);
                let m = &self.skin.meshes[b.mesh.0 as usize];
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

    /// Steps `steps` of the lit pass over the prepass depth: opaque batches, then the
    /// skinned, the ocean, the sky where nothing was drawn, and the sprites.
    fn record_lit(
        &self,
        enc: &mut wgpu::CommandEncoder,
        prep: &Prepared,
        t: &PassTargets,
        steps: Range<usize>,
        stats: &mut FrameStats,
    ) -> u32 {
        let batches = &prep.main;
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("main"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: t.color,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: if steps.start == 0 {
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
            timestamp_writes: self.timer.render("main"),
            ..Default::default()
        });
        let mut laps = self.timer.laps(&mut pass);
        pass.set_pipeline(&self.pipelines.pbr);
        pass.set_bind_group(0, &self.frame_bind_group, &[]);
        let mut bound = Bound::default();
        let mine = &batches[steps.start.min(batches.len())..steps.end.min(batches.len())];
        let mut commands = self.draw_batches(&mut pass, &mut bound, mine, true);
        self.count_drawn(mine, stats);
        laps.lap(&mut pass, "main: items");
        if steps.end <= batches.len() {
            return commands;
        }
        if !prep.skin.is_empty() {
            pass.set_pipeline(&self.skin.pbr);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(2, &self.skin.palette_group, &[]);
            for b in &prep.skin {
                pass.set_bind_group(1, &self.material_gpu(b.material).bind_group, &[]);
                let m = &self.skin.meshes[b.mesh.0 as usize];
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(
                    m.first_index..m.first_index + m.index_count,
                    0,
                    b.start..b.start + b.count,
                );
                stats.draw_calls += 1;
                stats.instances += b.count;
                stats.triangles += self.skin.triangles[b.mesh.0 as usize] as u64 * b.count as u64;
                commands += 1;
            }
            laps.lap(&mut pass, "main: people");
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

    /// Counts `batches`' draws, instances and triangles.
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

    /// Steps `steps` of the transparent pass (ADR 0028): first the copy of the lit pass's
    /// colour water reads (when water is seen), then the see-through batches back to front over
    /// the lit pass, then the sprites. Depth tested against the prepass and the sea, never
    /// written.
    fn record_clear(
        &self,
        enc: &mut wgpu::CommandEncoder,
        prep: &Prepared,
        t: &PassTargets,
        steps: Range<usize>,
        stats: &mut FrameStats,
    ) -> u32 {
        let mut commands = 0;
        if steps.start == 0 && prep.refracts {
            self.targets.copy_color(enc);
        }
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
                        load: if steps.start == 0 {
                            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    },
                }),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: t.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.timer.render("clear"),
            ..Default::default()
        });
        // Step 0 is the copy; step 1 + b batch b; the last the sprites.
        let batches = &prep.clear;
        let (from, to) = (
            steps.start.saturating_sub(1).min(batches.len()),
            steps.end.saturating_sub(1).min(batches.len()),
        );
        if from < to {
            pass.set_pipeline(&self.pipelines.clear);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            pass.set_bind_group(2, &self.clear_group, &[]);
            let mut bound = Bound::default();
            let mine = &batches[from..to];
            // Back to front: a multi-draw keeps its draws' order.
            commands += self.draw_batches(&mut pass, &mut bound, mine, true);
            self.count_drawn(mine, stats);
        }
        if steps.end > batches.len() + 1 && t.sprites {
            self.record_sprites(&mut pass, stats, true);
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
            clear: (0..clear).map(batch).collect(),
            refracts: false,
        }
    }

    fn order(plan: &Plan) -> Vec<Pass> {
        plan.passes.iter().map(|(p, _)| *p).collect()
    }

    /// The screen-space step falls between the prepass it reads and the lit pass that reads it;
    /// the history comes last, after everything that colours the frame; a probe face draws
    /// neither.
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
                Pass::Depth,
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
            [Pass::Depth, Pass::Screen, Pass::Air, Pass::Lit]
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
            vec![Pass::Clusters, c(0), Pass::Depth, Pass::Lit]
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
