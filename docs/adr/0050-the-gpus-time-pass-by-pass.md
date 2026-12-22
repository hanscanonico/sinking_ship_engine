# 0050 — The GPU's time, pass by pass

Status: accepted (2026-12-07); revised by 0063

Summary: The GPU's time, pass by pass

## Context

Crowd mode (128 seats, `PROFILE=1`, the owner's GPU): frames median about 14.6 ms, p99 about
21 ms, against 16.7 ms. After ADR 0047 the CPU's recording is 4–6 ms and the batching 2.3 ms,
yet `render` on the `PROFILE=1` line is still 9–15 ms, and halving the render scale changes
nothing (14.3 against 14.6 ms median). About 5 ms are unexplained. Some candidates:

- the GPU's vertex work: the people's 1.45M triangles drawn in the prepass, the lit pass and
  four cascades, the ship's static geometry, the cube faces;
- the compute dispatch D3D12 adds to check a multi-draw's arguments (ADR 0047);
- a wait in `Surface::get_current_texture` or `Queue::present`.

The renderer had no GPU timing. `SHOAL_PROFILE=passes` times the CPU's recording only.

## Decision

1. **`SHOAL_PROFILE=gpu` times the GPU with timestamp queries** (`timing.rs`, `GpuTimer`).
   `SHOAL_PROFILE` is now a list of words split by commas:
   - `gpu`: the GPU's times;
   - `passes`: ADR 0018's pass-at-a-time frames (and the CPU's phases);
   - any other word (`1`): the CPU's phases, as before.

   So `gpu,passes` gives both. `gpu` alone prints none of the CPU's `shoal encode` or
   `shoal prepare` lines.
2. **Off, it costs nothing.** `GpuContext::new` asks the device for `TIMESTAMP_QUERY` and
   `TIMESTAMP_QUERY_INSIDE_ENCODERS`/`_INSIDE_PASSES` (where offered, `timing_features`) only
   under `SHOAL_PROFILE=gpu`. Every pass's `timestamp_writes` is `None`, as before, and no
   query set is made.
3. **When the device lacks the features** (the noop backend unless a test asks, a GPU without
   timestamps), the renderer says so once on stderr and times nothing:
   - without `TIMESTAMP_QUERY`, nothing is timed;
   - without `_INSIDE_ENCODERS`, the steps are not timed;
   - without `_INSIDE_PASSES`, the parts of passes are not timed.

   `Renderer::set_gpu_timing(on)` turns it on or off at run time and returns whether it took.
4. **Three kinds of stretch are timed:**
   - **a pass**: every render and compute pass in `shoal_render`, from its own
     `timestamp_writes`, labelled by its pass (`main`, `depth prepass`, `shadow c0`…`c3+`,
     `point shadows`, `clear`, `hiz`, `gtao`, `ssr`, `ssgi blur`, `air`, `ocean sim`,
     `taa resolve`, `bloom down`, `tonemap`…). A pass split across runs (ADR 0018), or drawn
     once per mip, sums under its label; `(xN)` says how many a frame.
   - **a step**: each piece of a run (ADR 0018's `record::Pass`: `light clusters`,
     `cube faces`, `cascade N`, `depth prepass`, `screen (…)`, `air`, `lit`, `clear (…)`,
     `history`), the `tail` and the `overlay` (the UI). Timestamps are written on the encoder
     before and after the step. Its **outside** is its time less its passes' time: the barriers
     wgpu puts before a pass, the copies (the depth and colour copies), and wgpu's indirect
     validation. wgpu-core encodes that validation (`validate_draw.wgsl`, a compute dispatch over
     the pass's indirect draws) in a command list it puts before the pass, inside the step but
     outside the pass's own timestamps.
   - **a part of a pass**: stamps written inside it, each part from the stamp before.
     - Compute passes: each dispatch group (`air: sky view`, `air: fog inject`,
       `ocean sim: fft`, `exposure: histogram`…).
     - The camera's and shadows' render passes: `main: items`, `main: people`, `main: sea`,
       `main: sky`, `main: sprites`, `depth prepass: items`/`people`, `shadows: items`/`people`
       (all cascades together).

     Work inside a pass overlaps, so a part is where the GPU's progress stood when its stamp
     was reached, not that part's work alone. Read parts as shares, not exact costs.
5. **Never stalling the frame.**
   - Each frame's stamps go into one of four query sets in a ring (2,048 queries each; a frame
     takes a few hundred).
   - The frame's last command buffer resolves its queries and copies them into a read-back
     buffer. After the submit, that buffer is asked to map.
   - At the start of each later frame the device is polled without waiting
     (`PollType::Poll`), and every frame the GPU has finished is read, oldest first.
   - When all four sets are still in flight, that frame is not timed; the head line counts
     these.
   - The query indices are handed out by an atomic counter, so the eight recording threads
     stamp side by side.
6. **The room probe's refresh** (`refresh_room_probe`) is timed with the frame drawn after it.
   Its steps are reported apart, averaged over every frame (so `(x0.1)` for a refresh every
   ten frames). Its passes are not printed beside the frame's.
7. **The CPU's side of `render`** (`PROFILE=1`, game/client):
   - `target`: `Renderer::acquired_in`, the time blocked in `get_current_texture`;
   - `submit`: `queued_in`, the time in `Queue::submit`;
   - `present`: `presented_in`, the time in `Queue::present`.

   `submitted` is still submit and present together. `overlay and rest` is what `render` holds
   beside these and the recording (the UI's recording, mostly). With `SHOAL_PROFILE=gpu` the
   line ends with the last printed GPU averages: `gpu busy X ms, frame to frame Y ms`.

Nothing drawn changes: timestamps write only to their query sets, and no shader changed.

## How to read them

Run: `PROFILE=1 SHOAL_PROFILE=gpu last_one_dry --play --seats 128 --frames 1800`. At the start,
stderr says `shoal gpu: timestamps on: passes, steps, parts of passes; N ns a tick` (or why
not). Every 60 frames read, it prints:

```
shoal gpu: 60 frames, N queries a frame: busy B ms, first to last stamp S ms, frame start to next P ms (idle I); in passes Q ms
  passes (ms a frame, times a frame):
      x.xxx  main (x2.0)
      x.xxx  depth prepass (x2.0)
      x.xxx  shadow c3+
      ...
  steps, stamped on the encoder (outside: in none of its passes: barriers, copies, wgpu's indirect-draw checks):
      x.xxx  lit (x2.0), outside x.xxx
      ...
  parts of passes (stamped inside them; work overlaps):
      x.xxx  main: people
      ...
  the room probe's refreshes, averaged over every frame:
      x.xxx  lit (x0.6), outside x.xxx
```

- **busy**: the time inside any timed pass or step, overlaps joined. This is the GPU's work
  on the frame (a room probe's refresh before it included; so is `in passes`). Not inside it:
  - the queue's own copies at the head of a submit (`write_buffer`: the instances, the draw
    arguments, the uniforms);
  - the swap chain's present and composition.
- **frame start to next**: the GPU's frame period, from one frame's first stamp to the next
  frame's.
  - It is about `busy` when the GPU is the bottleneck: every frame starts the moment the last
    ends.
  - It is well above `busy` when the GPU waits for the CPU. The difference is `idle`.
- **first to last stamp**: from a frame's first stamp to its last. Above `busy` by the gaps
  between its command buffers (a probe refresh submitted earlier, the CPU between submits).
- **A frame bound by the GPU**: busy ≈ frame to frame ≈ the frame time, and on the
  `PROFILE=1` line `target` (or `present`) is large. The CPU then waits for a back buffer the
  GPU has not finished. Read the passes by cost to see where the time goes.
- **A frame bound by the CPU**: busy well under frame to frame, `target` and `present` near 0,
  `recording` and the batching large.
- **The people's vertex cost**: `main: people` + `depth prepass: people` + `shadows: people`.
- **wgpu's indirect checks**: the `outside` of the `lit`, `depth prepass` and `cascade N`
  steps. For an A/B, run with `SHOAL_MULTI_DRAW=0` (no multi-draws, so no checks), or with
  `WGPU_VALIDATION_INDIRECT_CALL=0` (no checks, but the multi-draws then draw wrong
  instances: for timing only, never for looks).
- **A pass's cost against the render scale**: a pass whose time does not fall with the scale
  is vertex-bound or fixed-cost (the cascades, the cube faces, the air's tables); one that
  halves is pixel-bound.

Timing adds a few hundred queries a frame, a resolve, and a read-back of 8 bytes a query. On
the CPU it adds a few atomic and mutex operations a pass, and a poll a frame. A run with
`SHOAL_PROFILE=gpu` may time the frame a little slower than one without: take the frame's p99
from a run with `PROFILE=1` alone (as for `passes`, ADR 0044).

## Consequences

- Every render or compute pass added to `shoal_render` should pass
  `timestamp_writes: timer.render("label")` (or `.compute`). Any function that begins a pass
  takes `&GpuTimer`. A pass without it is missed from `in passes` and shows up only as a
  step's `outside`.
- `Renderer::gpu_summary`, `set_gpu_timing`, `gpu_timing`, `acquired_in`, `queued_in`,
  `presented_in` and `timing_features` are new engine API.
- The noop test `the_gpu_is_timed_round_every_pass_or_not_at_all` has wgpu check every stamp's
  use, with the features and without. The noop backend's stamps read 0, so no times come of
  them there: the numbers themselves are checked only on a GPU.
- Not covered: `shoal_ui`'s own passes are inside the `overlay` step, not timed one by one.
  Captures (`capture`, stills) open no timed frame of their own.
