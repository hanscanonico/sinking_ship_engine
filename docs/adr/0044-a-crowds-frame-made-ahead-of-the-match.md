# 0044 — A crowd's frame made ahead of the match

Status: accepted (2026-12-07); amended 2026-12-07; revised by 0086

Summary: A crowd's frame made ahead of the match

Changes: its amendment cuts 0007's bots' pool to half the threads

## Context

Crowd mode (`last_one_dry --play --seats 128 --frames 1800`, `PROFILE=1 SHOAL_PROFILE=passes`)
on the owner's PC, idle: frames playing median 15.77 ms, p99 23.43 ms, against 16.7 ms (8 seats:
10.45 and 13.97). The match's ticks took a median 9.6–10 ms (p99 13) on the bots' pool, beside
the frames. Each frame:

- scene 1.5–2.4 ms (its items 1.1–1.9), people 1.2–2.2 ms (~99 drawn);
- render 7.7–14.4 ms: recording 6.2–9.1 ms, of it the batching (`prepare_instances`) 2.3–4.0;
- the batching's phases, cumulative ms: sorted 1.44–2.06, seen 1.7–2.3, passes 2.2–2.8,
  faces 2.3–2.9, staged 2.9–3.4, uploaded 3.2–3.7, written 3.7–4.1 (64,000 instances,
  44,000 items);
- the GPU's passes about 7 ms in all. The frame is the CPU's.

Four things stood out.

1. **The measure itself.** `SHOAL_PROFILE=passes` records every 60th frame a pass at a time on
   one thread, to time each pass (ADR 0018); that frame's recording is serial (the encode's
   "passes" 11.5–12.4 ms cumulative, against about 4 ms in parallel). One frame in 60 is 1.7 %
   of the frames: more than the 1 % past the p99. The p99 of a run with it is those frames'
   time, not the game's.
2. **The batch order was sorted afresh nearly every frame.** It is kept while the list's meshes
   and materials are last frame's (ADR 0037), but a crowd's list changes as the eye moves (her
   rooms' cells far off, ADR 0040's `far.rs`) and as she parts. Hashing the list, reading its
   keys and a comparison sort of 64,000 64-bit keys took 1.36 ms: the "sorted" phase.
3. **The bots thought at the frame's priority.** The bots' pool is every hardware thread but
   two (18 of 20), the renderer's every one (20). While a tick runs (a third of the time) both
   want every core; a frame's job ready behind a bot's thread at the same priority waits for
   that thread's time slice, and a frame waits for its slowest job.
4. **The client made its items and posed its people on one thread**, beside a renderer's pool
   of 20 threads idle until the batching.

## Decision

1. **The batch order is radix-sorted** (`order_into`, `radix_sort_high`) when the list is new;
   the list is hashed first, as before, and its keys read only then. Each item is one 64-bit
   key: (material, mesh) packed into as few bits as the list needs (`material * meshes + mesh`,
   two passes of 12 bits for a crowd) over its index. A stable least-significant-digit
   radix sort keeps equal keys in the list's order, so the result is the comparison sort's,
   item for item (a test holds it to `sort_unstable` on random lists; the 128-bit path, for
   handles over 2^16, is unchanged). Its lists are kept from frame to frame (`SortScratch`):
   a fresh list of a crowd's size is mapped and faulted in anew on Windows, which costs as
   much as the sort.
2. **The bots' pool runs below the frame's threads** (`shoal_jobs::Priority::Background`,
   `JobPool::with_priority`; the game's bots' pool). Its workers are `THREAD_PRIORITY_BELOW_NORMAL`
   on Windows (elsewhere unchanged): a frame's thread never waits behind a bot's time slice,
   and a tick (33 ms apart, 10 ms long) takes the cores the frame leaves. What the pool
   computes, and in what order its results are laid, does not change: the sim's results are
   the same bits (the thread that calls into the pool, the match's, keeps its priority).
3. **Her fittings are placed on the renderer's pool** (`FarFittings::drawn` with
   `Renderer::job_pool`, through `JobPool::par_extend`): each bin and cell shown is found and its
   piece's matrix taken on the window's thread, in order, then the items are multiplied out
   and written straight into the frame's list, 4,096 to a job. The list is the same, item for
   item and bit for bit (a test holds it).
4. **The figures due a pose are posed side by side** on the renderer's pool
   (`Crowd::pose_on`): each seat is stood, moved on and given its detail in order as before;
   the figures to pose (blend, bend, palette, marks) are then posed each on its own; then each
   drawn figure's palette is laid in the crowd's in order. A figure's pose depends on nothing
   but its own frame, so the crowd is posed the same (a test holds it, pool or none).
5. **The measures:** `Renderer::staged_in` (the queue's staging memory handed out),
   `submitted_in` (a window frame's submit and present) and `prepare_marks` (the batching's
   phases); the noop bench gives each phase's median, its frames without the noop backend's
   staging (a fresh zeroed allocation where D3D12 hands out placed memory), and with
   `SHOAL_BENCH_TICK=ms` (and `SHOAL_BENCH_TICK_PRIORITY=background`) a tick's load beside the
   frames, as in the game. The game's `PROFILE=1` line gains "submitted" (`submitted_in`); its
   end of run says, when `SHOAL_PROFILE=passes` was on, that its p99 is the profiled frames'.

ADR 0018's knobs (`record_jobs`, `SHOAL_SERIAL_RECORD`, `SHOAL_RECORD_JOBS`,
`SHOAL_PROFILE=1|passes`) are unchanged. Nothing drawn changes: the same items in the same
order, the same batches, the same instances.

## Evaluated, not done

- **Runs of a mesh and paint sorted as one key** (a fitting placed again and again): the sort
  of a list in runs of 1–8 went from 0.58 to 0.48 ms, but of a list with no runs from 0.58 to
  0.98 (finding the runs and laying them out item by item). Taken out again. A radix sort cut
  across the pool's threads (each pass counted and scattered a stretch at a time) would take
  most of the 0.58 ms left; not done.
- **The passes' scans cut into stretches side by side** (each of the five passes scanned 8,192
  places at a time, the stretches' batches joined): the "passes" phase was the same within the
  noise (0.65–0.83 ms before, 0.65–0.99 after), its cost the shadow cascades' batch sorts and
  the fork-joins. Taken out again.
- **The farthest cascade drawn every other frame** (its map and matrix kept a frame): stills
  would be the same (a still draws its own frames, its history reset), but it halves the cost of
  every other frame only; the p99 is the frames that draw all four. And its shadows lag a frame
  while she rocks and the eye moves.
- **The shadow passes' models in a buffer of their own** (64 bytes an instance, not 128): halves
  the staging memory and the GPU's copy of it, but changes `shadow.wgsl`'s and the skinned
  shadow's bindings. Worth doing if "staged" and "uploaded" stand out on the GPU.
- **The motion's last models in the instances' staging** (one `write_buffer_with`, not a second
  `write_buffer`): the "written" phase (0.4–0.5 ms in the game) is mostly the second staging
  buffer; it would need the prepass to read them at an offset of the instance buffer.
- **Another allocator** (mimalloc) for the recording threads: not measurable without the GPU's
  backend.

## Measured

On the CPU, without the GPU: i7-13650HX (20 threads). The machine was not quiet: other
processes held every core (100 % load) throughout, so each bench ran at High priority
(above that load) and before and after were alternated; even so p99s of a few hundred frames
are noise (16–44 ms in every configuration, the tick or none).

| | before | after |
|---|---|---|
| batch order of 64,000 items in runs of 1–8 (hash, keys, sort; median of 50) | 1.36 ms | 0.79 ms (0.21 hash and keys, 0.58 sort) |
| the same, no two items alike side by side | 1.36 ms | 0.87 ms |
| her fittings placed, 26,475 of 44,000 (median of 200) | 0.46 ms | 0.10 ms (pool of 20) |
| 128 figures posed, eye at the crowd's end (125 drawn, 38 posed) | 0.59 ms | 0.32 ms |
| the same, eye amid the crowd (61 drawn, 23 posed) | 0.42 ms | 0.28 ms |
| the same, every figure whole and posed | 1.55 ms | 0.43 ms |

`a_crowded_frame_is_timed` (40,800 items, a new list every eighth frame), parallel, three runs
each, alternated: the batching's phases are the same but for a new list's sort (prepare of a new
list 4.61–4.89 ms before, 3.94–4.16 after, staging apart; frame median 6.38–6.93 ms before,
5.95–6.26 after). With a tick beside (18 threads busy
10 ms every 33 ms), the same build, bots' threads as the frame's against below them: frame
median 6.51–7.23 ms against 5.87–6.15, p90 11.5–15.7 against 9.8–11.0; the p99s (16.0–22.8
against 25.8–43.8, three runs of a few hundred frames each, on that loaded machine) went the
other way, unexplained: the lead's GPU run is the judge (see Consequences).

Expected in the game (64,000 instances, 44,000 items): 0.6–0.8 ms off the batching on a frame
whose list is new (most of a crowd's, by its "sorted" phase), about 0.5 ms off the scene's items
(her fittings' share of them), 0.2–0.3 ms off the people, and fewer frames stretched by a tick:
some 1.5 ms off a frame's median. The p99 measured without `SHOAL_PROFILE=passes` is the one to
hold to 16.7 ms.

## Consequences

- To time the game's frames, run it with `PROFILE=1` alone; `SHOAL_PROFILE=passes` is for the
  per-pass times, and its run's p99 is the profiled frames'.
- If the game's frame p99 is worse with the bots' pool below normal (against a build with
  `Priority::Normal` in `game/client/src/main.rs`, one line), put it back: the rest stands alone.
- A tick may take a little longer while a frame's jobs run (its workers wait for the cores the
  frame leaves); the game's end-of-run "ticks:" line shows it. Its results are the same.
- The renderer's pool is shared with the client's scene and people between frames; a game
  that keeps it busy elsewhere while a frame records would slow the frame.
- `Renderer::job_pool` and `JobPool::par_extend` are new engine API.

## Amendment (2026-12-07, measured on the GPU, PROFILE=1 alone, 1800 frames, idle machine)

| | before 0044 | bots below normal | bots normal (kept) |
|---|---|---|---|
| 128 seats, frames playing median / p99 | 15.76 / 23.43 ms | 15.58 / 23.07 | 15.12 / 23.36 |
| 128 seats, ticks median / p99 | 9.63 / 13.12 | 7.77 / 31.97 | 8.00 / 12.98 |
| 8 seats, frames playing median / p99 | 10.45 / 13.97 | 10.63 / 16.23 | 10.14 / 14.84 |
| 8 seats, ticks median / p99 | 1.67 / 5.07 | 1.11 / 24.78 | 1.19 / 10.62 |

(The "after" columns also carry ADR 0045's rooms and 0046's stowage.) Below normal starved the
ticks: the bots' pool is `Priority::Normal` again. The crowd's p99 was not the profiler's: it is
23 ms without `SHOAL_PROFILE=passes` too, so the goal (16.7 ms) is still open.

The bots' pool is cut to half the threads (10 of 20 here): the crowd's frames playing went to
median 14.8 / p99 21.8 ms (two runs), its ticks to median 12.1 / p99 15–17 ms, inside a tick's
33 ms.
