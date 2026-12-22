# 0047 — A pass drawn in few commands: the mesh pool and multi-draws

Status: accepted (2026-12-07); revised by 0063

Summary: A pass drawn in few commands: the mesh pool and multi-draws

Changes: reverses 0040's "not done" on multi-draw indirect

## Context

Crowd mode (128 seats, `PROFILE=1`, 1800 frames, the owner's GPU, idle): frames playing median
14.8 ms, p99 21.8 ms (8 seats: 10.1 and 14.8), against 16.7 ms. The GPU's passes take about
7 ms; the frame is the CPU's, in the renderer. A frame draws some 44,000 items as about 8,400
draw calls in 11 passes (four sun cascades of 530–1,440 draws, the depth prepass and the lit
pass about 1,520 each, the cube faces), and their recording took 6–9 ms of wall time even cut
across eight threads (ADR 0018), the batching (ADR 0040, 0044) 2–4 ms of it.

Every mesh had a vertex and an index buffer of its own (only the parts of one `add_mesh_parts`
shared theirs), so nearly every draw bound two buffers before drawing. For each of those
commands wgpu checks and tracks the buffer (its usage in the pass, its memory's
initialisation), and the backend then sets it and draws: the cost is per command, on the
CPU, in `wgpu-core` and the D3D12 backend, not on the GPU.

ADR 0040 left multi-draw indirect out because the passes were not then the larger cost and the
lists change every frame. Both still hold for the lists; but a draw's arguments are five
numbers worked out on the CPU anyway, and writing a frame's 8,000–16,000 of them costs
almost nothing beside recording as many commands.

## Decision

1. **The mesh pool** (`pool.rs`). `add_mesh`, `add_mesh_slices` and `add_mesh_parts` write a
   mesh's corners and indices into a page of the pool: one large vertex buffer and one large
   index buffer. A mesh is drawn from them by its base vertex and first index; the corners and
   indices are the same, so what is drawn is the same.
   - Pages are added as needed: the first holds 2^16 corners (3 MiB) and 2^18 indices (1 MiB),
     each next twice the last's, up to 2^21 corners (96 MiB) and 2^23 indices (32 MiB); a
     mesh larger than that gets a page its own size.
   - A mesh takes the first stretch of a page that holds both its corners and its indices
     (first fit). The parts of one `add_mesh_parts` share one place, given back when the last
     part is removed; freed stretches join their neighbours. A place given back may be
     written again at once: the queue's writes come after the frames already submitted.
   - A pooled mesh rewritten (`update_mesh`, ADR 0016) leaves the pool for buffers of its
     own, as a shared part already did. An empty mesh gets buffers of its own as before.
   - `Renderer::pool_meshes` (`SHOAL_MESH_POOL=0` turns it off) says where meshes added from
     then on go.
2. **Each batch's draw arguments are written once a frame** (`Renderer::draw_args`,
   `write_draw_args`): the lists of batches (the camera's, each cascade's, the see-through
   pass's, each cube face's) one after another, every batch numbered (`Batch::draw`) by its
   place there, `DrawIndexedIndirectArgs` from its mesh and its instances. Written straight into
   the queue's staging memory, a job per list (or 4,096 batches), side by side.
3. **A pass's batches are drawn as multi-draws** (`Renderer::draw_batches`): each run of
   consecutive batches over the same buffers (one page) and, where the pass binds materials
   (the prepass, the lit pass, the see-through pass), the same material is one
   `multi_draw_indexed_indirect` over their arguments. The draws, their order and their
   instances are the batches', so the pass draws the same pixels; the see-through pass's back
   to front order is kept (a multi-draw draws in order). The instance index reaches the
   shaders through the first instance, as it did: no shader changes.
   - The shadow cascades' and cube faces' batches are sorted by page, then by mesh (they draw
     depth only, so their order does not change what they write, ADR 0018): a cascade is one
     multi-draw per page.
   - The skinned figures, the sea, the sky and the sprites are drawn as before.
4. **When the device cannot, the batches are drawn one by one**, from the pool as well (no
   buffer bound between them). Multi-draws need:
   - `Features::INDIRECT_FIRST_INSTANCE`, now asked of the device when offered
     (`gpu::wanted_features`; every D3D12 and Vulkan desktop device offers it). Without it wgpu
     zeroes any indirect draw with a first instance.
   - `DownlevelFlags::INDIRECT_EXECUTION`.
   - On D3D12, wgpu's indirect checks (`InstanceFlags::VALIDATION_INDIRECT_CALL`, on by
     default, off with `WGPU_VALIDATION_INDIRECT_CALL=0`): they write each draw's first instance
     where the shader's instance index reads it. Without them the instance index would lose it.
   `Renderer::multi_draw_supported` says whether all hold; `set_multi_draw(false)` and
   `SHOAL_MULTI_DRAW=0` draw one by one.
5. **The runs' costs are weighed for it** (ADR 0018's `Plan`): a batch in a multi-draw costs
   about 1 unit in any pass (0.05 µs: wgpu's check of its arguments, timed on the noop backend),
   a material only where the pass binds one.
6. **The measures:** `Renderer::recorded_draws` counts the draw commands the passes recorded
   (a multi-draw once; `FrameStats::draw_calls` still counts the draws, so the HUD and the
   stats are unchanged). The noop bench prints the passes' recording and the submission apart,
   with the draw commands; `SHOAL_BENCH_WAYS=all` times the same frames with the batches drawn
   one by one and without the pool too. The record example captures each place again with the
   batches drawn one by one and compares.

## Evaluated, not done

- **Materials without bind groups** (their uniforms in one storage buffer, indexed by the
  instance; textures in an array): the prepass and the lit pass would be one multi-draw each
  rather than one per material. Every material-reading shader would change (and be checked on
  FXC), and the materials' textures differ in size and format; the per-material bind is now a
  small share of the recording (about 64 to 300 binds a pass against 1,500 draws before).
- **Culling and the arguments on the GPU** (`multi_draw_indexed_indirect_count` from a compute
  pass): the culling is not the cost (ADR 0040), and it would move the instances' order off the
  CPU, which TAA's last models (ADR 0040, `prev_models` by place) depend on.
- **The skinned figures in the pool**: about a hundred draws of their own vertex layout; left
  on their own path.

## Measured

On the CPU, without the GPU: i7-13650HX (20 threads). The machine was not quiet: another
process's software-adapter run held about four cores throughout, and builds came and went, so
each bench ran at High priority and before and after were alternated, three rounds each.

`a_crowded_frame_is_timed` (wgpu's noop backend: wgpu-core's checks and tracking, not the
D3D12 backend's own work; 40,800 items, 16,088 draws a frame, 36 cube faces), medians:

| | before (`feaa9af`) | now |
|---|---|---|
| draw commands a frame | 16,088 | 168–171 |
| frame, parallel (staging apart) | 5.19 · 5.50 · 5.49 ms | 4.84 · 4.83 · 4.49 ms |
| frame, serial | 7.33 · 7.88 · 7.76 ms | 4.97 · 5.02 · 5.09 ms |
| the passes recorded, parallel | about 2.1 ms (frame less prepare) | 0.77–0.79 ms |
| the passes recorded, serial | about 4.3–4.5 ms | 1.43–1.45 ms |

The same build, the three ways side by side (`SHOAL_BENCH_WAYS=all`, two rounds), the passes
recorded in parallel: every mesh its own buffers 1.55–1.87 ms; pooled, drawn one by one
0.96–0.98 ms; pooled, multi-draws 0.79–0.82 ms. The submission (wgpu's checks of the command
buffers' resources) went from 2.57–2.74 ms to 2.31–2.46 ms with the pool: fewer buffers tracked.

Each pass on one thread (`SHOAL_PROFILE=passes`, one frame of 18,086 draws), before → now:
cube faces 0.89 → 0.22 ms; cascades 0.22 · 0.27 · 0.34 · 0.59 → 0.07 · 0.09 · 0.12 · 0.23 ms;
depth prepass 0.44 → 0.13 ms; lit pass 0.45 → 0.12 ms.

The batching gains a phase, `args` (the draw arguments): 0.11 ms, of it 0.04–0.09 ms the noop
backend's staging allocation (on D3D12, placed memory).

On the noop backend a command costs wgpu-core's work alone. On D3D12 each command also costs
the backend's (root constants, vertex and index buffer views, the draw into the command
list), which is why the game's 8,400 draws took 4–5 ms of recording wall time where the bench's
16,000 take 2: that share falls from one per draw (and per buffer bound) to one per
multi-draw. Expected in the game: most of the passes' recording gone (several ms of a crowd's
frame), the batching about as it was; the GPU run is the judge.

The pictures: on WARP (D3D12, the `record` example, 840 items at 320x180, the pool on), the
frame drawn with multi-draws is byte for byte the one drawn one by one, serial or parallel
(`0 of 230400 bytes differ`). Pool against no pool on WARP was not finished (a WARP run now
takes hours); the 17 looks shots on the owner's GPU are the judge.

## Consequences

- The GPU runs wgpu's check of the indirect arguments before each pass (a small compute
  dispatch over its draws), and on D3D12 each draw of a multi-draw sets its first instance as a
  root constant from the checked arguments (`ExecuteIndirect`). The GPU's time per frame is to
  be watched on the owner's GPU against the CPU saved; `SHOAL_MULTI_DRAW=0` is the A/B.
- The pool holds GPU memory in pages: up to a page's room more than the meshes need, and
  stretches freed by a ship's dressing (ADR 0016's `free_added`) are taken again by the next.
  A page's unwritten room is zeroed once by wgpu the first time it is drawn from.
- Meshes are written into the pool with `queue.write_buffer` at load, rather than mapped at
  creation.
- Anything else that draws a `MeshSlot`'s buffers must pass its `base_vertex`.
