# 0070 — One GPU process at a time, held by a lock

Status: accepted (2026-12-10); revised by 0244, 0290 (a seat and three places, not one process)

Summary: One GPU process at a time, held by a lock a dev build takes before its window (exit 3 if held)

## Context

`CLAUDE.md` asks for at most one GPU process at a time: two games, or a game and `looks.py`,
share the GPU, and their frame times, playtest logs and shots stop meaning anything (a shot
taken late, a slow frame reported that was the other's). The rule was held only by memory: a
session and its sub-agents do not see each other's processes, and a playtest started beside a
running game failed in ways that looked like bugs of its own.

## Decision

1. **A dev build takes a machine-wide lock before it opens a window**
   (`game/client/src/gpu_lock.rs`): an exclusive file lock on `last_one_dry.gpu.lock` in the
   user's temp folder, the same for every clone and worktree, held for the life of the process.
   The OS lets it go when the process ends, a crash included, so it never goes stale.
2. **A second game ends at once, with exit code 3**, naming the holder: its pid, start, folder
   and arguments, which the holder writes beside the lock (`last_one_dry.gpu.holder`; a locked
   file cannot be read on Windows). `looks.py`, playtests and replays all start the game, so
   they all wait their turn this way. `looks.py` starts a held shot again every 5 s, for up to
   15 minutes (`GPU_WAIT`), so two sessions' shots take turns instead of failing.
3. **What it leaves out:** `--bake` and `--help` (no GPU) end before the lock is taken; the
   shipped build (without `dev`, ADR 0058) takes no lock; `SHOAL_GPU_LOCK=0` skips it for a
   deliberate second window. Tests run wgpu's noop backend and take no lock.

## Consequences

- A GPU run started while another holds the GPU fails in a second with a line saying why,
  rather than running slow or flaky.
- A game left open (a window behind others, a paused replay) blocks every GPU run until it is
  closed; the holder line says which one to close.
