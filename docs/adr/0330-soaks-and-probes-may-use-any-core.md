# 0330 — Soaks and probes may use any core

Status: accepted (2026-12-22); extends 0321

Summary: Soaks and probes may use any core: Windows kept them to the slow cores at times (a soak's 57 s against 15.6), so `shoal_jobs::give_way` (that throttling off, priority below normal) starts the soak, `contacts` and the like; benchmarks `on_any_core` alone; the game played by hand as it was

Changes: extends 0321

## Context

Windows may keep a process with no window shown to the slow cores (ADR 0321). What the sessions
start is such a process, not only the game. On 2026-12-22 at 05:12 a session's soak of 20 threads
held the 8 slow ones at 100% while most of the 12 fast ones stood under 11%; it had been getting 7.2
threads' worth all night. A small soak took 57 s so kept and 15.6 s beside it with the throttling
off, to the same digests. It comes and goes: the same soak started a few minutes later had every
core.

## Decision

1. `shoal_jobs::give_way` (any core, priority below normal), moved there from the game's
   `gpu_lock`, is the first line of the soak, `contacts`, `pressures`, `sink_variety`,
   `replay_check`, `load` and `loose_churn`. Below normal, because a soak on every core at
   normal priority would take them from a game played by hand and from other sessions' builds.
2. The benchmarks (`bench`, `benchmarks`, `profile`) call `on_any_core` alone: a time taken on slow
   cores one run and fast ones the next says nothing.
3. A game played by hand asks for nothing: throttled when not looked at, it saves the battery.

## Consequences

- A soak started throttled, as Windows would have it, in turn with the one before this, other
  builds running: 12.1 and 12.3 s, not 23.7 and 29.4 s, the digests the same.
- Beside other sessions' builds, a soak that was not being throttled now takes longer: it gives way
  to them (34.8 s once, against some 16).
- `cargo`, `rustc` and the tests are not ours to change and may still be throttled.
