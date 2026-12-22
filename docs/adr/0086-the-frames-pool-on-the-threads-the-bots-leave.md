# 0086 — The frame's pool on the threads the bots' leaves

Status: accepted (2026-12-11)

Summary: The frame's pool on the threads the bots' leaves: half the hardware threads each, so a crowd's culling no longer stalls a time slice behind a bot's thread (its worst frames 29–53 ms to 25–30 ms)

Changes: revises 0044 (the frame's pool: no longer a thread a core)

## Context

ADR 0044 left two pools: the frame's (the renderer's batching and recording, her fittings,
the figures' poses), a thread a core, and the bots', cut to half the threads by its
amendment. Its goal for a crowd, a p99 of 16.7 ms, stayed open at 23 ms.

With 128 seats on the Titanic (`PROFILE=1`, 40 s), a frame's batching, 2 to 4 ms as a
rule, took 12 to 36 ms a few times a run: the worst frames of the match, 40 to 53 ms. All
of it was in one step, the culling (`cull_items`): some fifty short jobs handed to the
pool, the window's thread waiting for the last. Nothing else runs on that pool then. On 20
hardware threads the game had 20 of the frame's, 10 of the bots', the match's and the
sound's: a frame's worker that had taken a job could be put off its core for a time slice
behind a bot's thread, and the frame waits for its slowest job.

| Titanic, 128 seats, 40 s | frames p99 | worst frame | runs with a stalled culling | ticks p99 |
|---|---|---|---|---|
| frame's pool 20, bots' 10 (before), 6 runs | 22.2–23.2 ms | 28.7–52.9 ms | 5 of 6 | 16.9–18.0 ms |
| frame's pool 10, 5 runs | 20.6–22.2 ms | 24.9–29.6 ms | 0 of 5 | 15.9–17.6 ms |
| frame's pool 20, its workers above normal, 2 runs | 27.9–31.2 ms | 240–250 ms | 2 of 2 (19, 21 frames) | 34–39 ms |
| frame's pool 10, above normal, 2 runs | 20.9–21.5 ms | 25.9–27.3 ms | 1 of 2 | 17.4–17.5 ms |

## Decision

**The frame's pool has the threads the bots' pool leaves** (`game/client/src/lib.rs`): of
`n` hardware threads the bots think on `n / 2` and the frame's jobs run on `n − n / 2`,
both at the process's priority. No thread of the one waits behind a thread of the other.

Not chosen: the frame's workers above the process's other threads (a new priority in
`shoal_jobs`). With a thread a core it starves the bots and the frames with them; with half
the threads it does no better than without.

## Consequences

- The crowd's worst frames go from 29–53 ms to 25–30 ms, its p99 from 22.2–23.2 to
  20.6–22.2 ms: nearer 0044's goal, not there.
- With 8 seats nothing is lost: frames median 8.59 against 8.60–8.69 ms, p99 11.0 against
  11.2–11.9 ms, her load the same (7.1–7.3 s against 7.3–7.5 s).
- A machine of four cores, imitated (the process held to four, the bots on two): the frame's
  pool of two against four gives the Titanic's frames a median of 8.56–8.61 against
  8.47–8.51 ms and a p99 of 11.7–11.9 against 11.3–11.5 ms, the steamer's 4.53 against
  4.89 ms. Her load takes 0.1 to 0.3 s more.
- `shoal_render::pool_per_core` stays for tools and examples with no bots beside them.
