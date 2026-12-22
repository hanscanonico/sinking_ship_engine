# 0007 — The match steps on a thread of its own

Status: accepted (2026-12-06); revised by 0044

Summary: The match steps on a thread of its own

## Context

The client stepped the match inside the window's fixed 30 Hz tick, between two frames. On
8 seats a tick takes under a millisecond, but a 128-seat crowd (ADR 0006) takes 10 ms at the
median and 90 ms at worst, and every one of those milliseconds stalled a frame.

## Decision

- The match is stepped by `match_loop::Ticking` on a thread called `match`. It keeps its own
  30 Hz clock. If it falls more than 250 ms behind, it restarts that clock from now rather
  than racing to catch up.
- After each tick it publishes the last two ticks' `Seen` (pose, seats, snapshot: all
  `Arc`s or small copies) under a mutex held only to swap them.
- Each frame the window takes `Ticking::shown()`. It draws between the two ticks by the
  time since the newer was published, and writes the local seat's `Wish`. The match's
  source reads that wish when the runner asks.
- The bots think on the job pool, which leaves two cores to the window and the match
  threads.
- A shot (`--shot --ticks N`) still steps the match on the main thread, then draws
  `Shown::of(&game)`.

## Consequences

- The window's frame time no longer depends on the bots. On 8 seats the frame p99 is
  unchanged (7.8 ms). On 128 seats, a slow tick delays the match, not the frame.
- The client prints the ticks' times at exit beside the frames'. Those are the sim + bots
  numbers for the README benchmark table, measured in the game itself.
- What the window reads of the match is only what `Seen` carries. Anything else a frame
  needs from the sim must be put in `Seen` on the match thread.
