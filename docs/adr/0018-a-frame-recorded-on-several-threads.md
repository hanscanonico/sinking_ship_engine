# 0018 — A frame's passes recorded on several threads

Status: accepted (2026-12-06); revised by 0036, 0063

Summary: A frame's passes recorded on several threads

## Context

With `PROFILE=1` the game showed the renderer's recording (`Renderer::encoded_in`: culling,
batching, the instance upload and every pass's commands) as the frame's main cost: 8.5–10 ms
for a Titanic match on 8 seats (5,000–11,000 draws), 10–14.6 ms on 128. The frame's p99 was
15.5 ms on 8 seats and 20 ms on 128, against 16.7 ms.

wgpu 31 keeps a pass's commands in a list and checks and encodes them for the backend when
its encoder is **finished** (`wgpu-core`'s `encode_commands`). Most of the cost is there, and
it is that encoder's own work. `Device`, `Queue`, `CommandEncoder` and `RenderPass` are
`Send + Sync`. So encoders can be recorded and finished on different threads, and their
command buffers submitted together, in order. The GPU then does the same work as it would
from one encoder.

## Decision

1. **A frame's passes are laid end to end as one row of steps** (`record::Plan`), in this
   order:
   - the light clusters;
   - the cube faces due, a step per face;
   - each sun cascade, a step per batch, then one for the skinned;
   - the depth prepass, the same way;
   - SSAO;
   - the lit pass, a step per batch, then one for the skinned, the sea, the sky and the
     sprites.

   Each step has a cost, timed pass by pass on the software adapter (`SHOAL_PROFILE=passes`),
   in units of about 0.05 µs:
   - binding a mesh's buffers: 9, counted only where they change (`Renderer::same_buffers`);
   - binding a material: 4;
   - a draw: 2 in a shadow pass, 3 in the depth prepass, 9 in the lit pass;
   - a cube face itself: 8.
2. **The row is cut into runs of about equal cost** (`record::cut`). There is at most one run
   per thread of the renderer's job pool, at most 8 in all, and none cheaper than
   `MIN_RUN_COST` (about 0.15 ms).
   - Each run is recorded on an encoder of its own **and finished there**
     (`Renderer::record_runs`, a `par_map` on the renderer's own pool, not the bots').
   - The command buffers are submitted in row order.
   - Then comes the frame's tail: the exposure meter, bloom and the tonemap. It writes the
     meter's state (`&mut`), so it is recorded before the runs, on its own encoder.
3. **A pass that a cut falls in is begun again** in the next run. It has the same target,
   `LoadOp::Load` where the first part cleared, and the same pipeline and bind groups set
   again. The draws, their order and their instances do not change; only the pass is split in
   two (at most 7 extra passes a frame).
4. **Serial is kept.** `Renderer::record_jobs` sets how the row is cut:
   - 1 records the whole row on the calling thread in one run, as before;
   - n > 1 cuts exactly n runs, however small;
   - 0, the default, decides as in 2.

   `SHOAL_SERIAL_RECORD=1` sets 1 and `SHOAL_RECORD_JOBS=n` sets n when the renderer is made.
5. **Some steps inside a pass are cheaper.**
   - A draw does not bind its mesh's buffers again when they are the ones already bound
     (another part of the same `add_mesh_parts`, or the same mesh).
   - The shadow passes' and cube faces' batches are sorted by mesh first. These passes draw
     depth only (no fragment stage, `LessEqual`), so their order does not change what they
     write. The parts of a stretch of her body come together and are bound once.
   - The camera's passes keep their order. In the lit pass, `GreaterEqual` over the prepass
     lets the last of two equal depths win.
6. **Batching costs less** (`prepare_instances`).
   - The items are culled in batch order, so the steps after it read them front to back.
   - The camera's pass and each of the four cascades scan for their own items, all five in
     parallel.
   - A light's reach is found once for its six faces.
   - Every instance is copied once, by several jobs, straight into the queue's staging memory
     (`Queue::write_buffer_with`). Before, each was copied three times.
   - The cube faces' matrices go up in one `write_buffer`, not one per face.
7. `SHOAL_FALLBACK_ADAPTER=1` opens the software adapter (WARP on DX12). The renderer can then
   be timed and its pictures compared on the CPU while another process holds the GPU.

## Measured

All on the software adapter, with no GPU: i7-13650HX (6 performance cores, 8 efficient,
20 threads). `cargo run --release -p shoal_render --example record` draws:
- 8,400 items: 400 stretches of 12 parts, and 300 fittings placed 12 times;
- 48 paints;
- 200 lamps whose 72 cube faces are redrawn every frame;
- 12,000–21,000 draws a frame.

The recording (`bench_frame`'s CPU time, batching included), median and p90, from two runs of
before and after side by side:

| | quiet machine | under other builds (≈ 55 % load) |
|---|---|---|
| before (`b3dbbdc`) | 8.5–10.0 ms (p90 10.8–14.6) | 13.1–14.4 ms (p90 20–21.5) |
| now, serial (`SHOAL_SERIAL_RECORD=1`) | 5.3–5.6 ms (p90 6.6–7.8) | 8.2–9.3 ms (p90 12–15.5) |
| now, parallel (default, 8 runs) | 3.1–3.2 ms (p90 3.7–4.7) | 4.5 ms (p90 5.6–6.2) |

Each pass alone on one thread (`SHOAL_PROFILE=passes`), for a frame of 20,931 draws:

| pass | draws | ms |
|---|---|---|
| light clusters | — | 0.04 |
| 72 cube faces | ~2,300 | 0.76 |
| cascades 0, 1, 2, 3 | 1,070 · 1,751 · 3,109 · 5,101 | 0.25 · 0.33 · 0.57 · 0.76 |
| depth prepass | 3,797 | 2.60 |
| SSAO | — | 0.12 |
| lit pass | 3,797 | 3.94 |

The lit and depth passes are two thirds of it. Their batches follow the materials, so nearly
every draw binds a new mesh, where a shadow pass binds one stretch's buffers for its 12 parts.

A parallel frame of 21,000 draws, quiet machine:
- globals 0.06 ms, lights 0.05;
- batching 1.2–1.8;
- the eight runs 1.0–2.0 ms side by side;
- the tail 0.1.

Eight runs record 2–3 times faster than one, not 8 times. A run on an efficient core is
slower, and the threads share wgpu's reference counts and the allocator. On the GPU the
driver takes its own share of the recording. The game's `PROFILE=1` line is the measure that
counts.

The pictures are the same:
- The example captures each place serial, serial again and parallel. It uses a fixed exposure
  and the same dither phase. The three agree byte for byte.
- A capture by the code before this change agrees byte for byte with both, and so do the
  stats of all 21 frames.
- `FrameStats` is unchanged by construction: each run counts its own draws and they are
  summed.
- The seascape example (the sea, the lit pass split) agrees with 8 runs forced
  (`SHOAL_RECORD_JOBS=8`). So does the lamps example (room probe, cube shadows), except for
  its mirror shot, which differs between two serial runs as well.

## Consequences

- `SHOAL_PROFILE=1` prints, every 60th frame, the encode's phases and each run's time, cost
  and passes, beside the batching's phases. `SHOAL_PROFILE=passes` records those frames a
  pass at a time, to time each pass. (The GPU's time for each pass: `SHOAL_PROFILE=gpu`,
  ADR 0050.)
- A small frame (a menu, a probe face of a few rooms) stays one run.
- The room probe's faces go through the same runs.
- The step costs were weighed on the software adapter. If a run stands out in the profile on
  the GPU, its weights in `Plan::new` are the place to retune.
- Recording runs on the renderer's own pool (all hardware threads), beside the bots' pool.
  The two can contend while the bots think.
- A shared mesh buffer for the camera's passes (or a draw order by buffer where equal depths
  cannot meet) would cut the lit and depth passes' rebinding. That is left for later.
  (Done in ADR 0047: the mesh pool, and multi-draws.)
