# 0040 — A crowd's frame batched with less

Status: accepted (2026-12-06); revised by 0047, 0063

Summary: A crowd's frame batched with less

## Context

Crowd mode (`last_one_dry --play --seats 128`, `PROFILE=1 SHOAL_PROFILE=passes`) on the RTX 5070
laptop: frames median 16.5 ms, p99 23.8 ms, against 16.7 ms. The GPU's passes take about 5 ms;
the CPU is the bottleneck. Of the renderer's 11.4–14.4 ms, recording took 7.6–11.2 ms, and of
that the batching (`prepare_instances`) 7.8 ms over 41,416 items and 60,978 instances:

| phase (cumulative ms) | sorted | seen | passes | faces culled | faces | written |
|---|---|---|---|---|---|---|
| before | 0.28 | 1.86 | 3.22 | 3.64 | 5.09 | 7.84 |

The passes themselves, eight runs side by side (ADR 0018), were the smaller part. The batching
did more than the frame needs:

- Every item's instance (128 bytes: model and normal matrix, the normal matrix a 4x4 inverse)
  was worked out, culled or not, into a list of 160-byte entries, and every later scan (the
  passes, each lamp's reach) strode through it.
- Every instance of every pass was copied whole. The cascades and the cube faces draw with
  `shaders/shadow.wgsl`, which reads an instance's model alone, and most of a frame's instances
  are theirs (19 in 20 in the bench below).
- For the motion (ADR 0037) every item's model was copied again into a fresh list each frame.
- The large lists (the culled items' 6.5 MB, the models' 2.6 MB, the client's 3.6 MB of items)
  were allocated and freed every frame. On Windows an allocation that large is mapped afresh
  each time, and each of its pages faults in on first touch, beside the bots' threads.

## Decision

1. **What the passes read is kept apart from the instances.** Culling writes, per item in batch
   order, a 32-byte `Seen` (world sphere, mesh, material, mask) and its model (64 bytes). The
   scans read the small entries.
2. **The normal matrix is worked out only for what the camera draws.** The upload writes the
   camera's instances (the prepass and lit pass, the see-through pass) whole, the normal matrix
   computed there from the item, as before. A shadow pass's instance (each cascade, each cube
   face) is written its model only; the other 64 bytes of its slot in the staging memory are
   left as they are, as no shader reads them. A test holds `shadow.wgsl` to reading `.model`
   alone: a shadow shader that reads more must write more here.
3. **The motion keeps last frame's models by place in the batch order.** The same list sorts to
   the same order, so last frame's model of the item at place k is last frame's models' k. The
   models are double-buffered (`Scratch::models`, `last_models`) and swapped after a frame (not
   a probe face); nothing is copied for it.
4. **The lists are kept from frame to frame** (`Renderer::scratch`): the culled items, the
   models and last frame's, the masks, the camera's and the cascades' places, the casters, the
   motion's last models. Once warm a frame like the last allocates none of them. The game keeps
   its list of items the same way (`Play::drawn`).
5. **Each cascade's batches are sorted by mesh in its own job**, beside the scan that made them,
   and the instance upload is cut along each pass's places directly, without first laying them
   end to end in a list of their own.
6. **A new list sorts on 64-bit keys** (`batch_order`) while every handle is under 2^16, as in
   the game, else on 128-bit keys as before. The order is the same.
7. `Renderer::prepared_in` is the batching's time, shown in the game's `PROFILE=1` line; the
   profile's phases gain `staged` (the queue's staging memory handed out) and `uploaded`.

Nothing drawn changes: the same batches in the same order, the same instances in the same
slots, every value the camera's passes or a shadow pass reads the same bits.

## Evaluated, not done

- **Instances by index** (each item uploaded once, each pass a list of indices into them) would
  cut the upload further, but every instance-reading shader would change, while the people's
  shading (ADR 0039) and the livery change them; left for later.
- **Static fittings uploaded once, her pieces' matrices per frame** (GPU-composed transforms):
  the model would be multiplied on the GPU, so no longer the same bits as the CPU's product;
  every shot would move by a rounding.
- **Multi-draw indirect, bindless materials, render bundles**: the draw lists change every
  frame (culling), the recording runs already side by side, and the passes were not the larger
  cost.

## Measured

On the CPU, without the GPU: i7-13650HX (6 performance cores, 8 efficient, 20 threads).

`a_crowded_frame_is_timed` (tests/noop_frame.rs, `--ignored`): wgpu's noop backend, a ship of
40,800 items rocking every frame, 36 cube faces, 82,000–110,000 instances, 15,000–21,700
draws. The noop backend's staging memory is a fresh zeroed `Vec` copied into an `Arc` (about
5 ms here); the D3D12 backend hands out placed memory instead, so the phases are given apart
from it.

| phase (ms) | culled | passes | faces culled | lists laid | instances written | motion |
|---|---|---|---|---|---|---|
| before | 1.4–1.9 | 0.65–0.85 | 0.5–0.65 | 0.05–0.2 | 0.5–0.6 | 1.0–2.6 |
| now | 0.25–0.3 | 0.45–0.55 | 0.25–0.4 | 0.01 | 0.45–0.7 | 0.3–1.2 |

The batching's own work, apart from the staging memory: about 5.5 ms before, 2.4 ms now.
Frame (prepare and recording), median: 12.6–12.8 ms before, 9.1–9.2 ms now, parallel; 13.8–13.9
before, 9.9–10.0 now, serial. (Measured on a quiet machine, before the bench changed its list
every eighth frame; a new list costs its frame the sort, about 0.5 ms more. Later, beside
another process's load, three alternating runs gave a prepare median of 12.5–15.3 ms before and
9.0–12.4 ms now.)

`cargo run --release -p shoal_render --example record` on the software adapter (WARP, 10,800
static items, 12,000–21,000 draws), median recording, two runs each, before and after
alternating:

| | serial | parallel |
|---|---|---|
| before | 9.38 · 10.08 ms | 5.91 · 5.74 ms |
| now | 8.83 · 8.30 ms | 4.69 · 4.40 ms |

After merging the people's shading (ADR 0039) and the livery (ADR 0038), one run each: main
10.19 ms serial, 6.07 parallel; with this change 7.56 serial, 3.98 parallel.

The pictures are the same: the record example's shots of place 0, taken by the build before and
the build after (`SHOAL_RECORD_DUMP`), agree byte for byte, serial and parallel; serial and
parallel agree within each build. After the merge the full renderer is made on D3D12 (WARP)
without a shader error, and serial and parallel still agree byte for byte. There the first shot
is not the same from run to run of the same build (main's included): of five runs, two
pictures recur, about 870,000 of 2,073,600 bytes apart, with a third 41,000 bytes off by one.
A run of main and a run of this change landed on the same one and agree byte for byte.

## Consequences

- The game's `PROFILE=1` line now ends `(recording R ms, its batching B ms)`; `SHOAL_PROFILE=1`
  prints the batching's phases with `staged` (the queue's staging memory) and `uploaded`.
- A shadow pass's slots in the instance buffer hold its model and whatever the staging memory
  held before in the other half. A shadow shader that reads the normal matrix (a normal offset,
  an alpha test with the item's layers) must have the upload write it.
- The renderer holds about 100 bytes per item of the last frame between frames.
