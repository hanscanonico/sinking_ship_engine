# 0313 — A run waits its turn, a cited ADR number is taken, dev builds are a third the size

Status: accepted (2026-12-21); extended by 0387, 0444

Summary: `--wait S`: a scripted run that finds no place on the GPU looks again for S seconds before exit 3, with `--alone` too; `adr.py next` counts the numbers other worktrees cite before their ADR is written; the `dev` profile keeps line tables only (a test's exe 48 MB, not 154)

Changes: extends 0290 (exit 3), 0119 (`next`)

## Context

Three frictions between sessions side by side, seen on 2026-12-21:

- A run that finds no place on the GPU ends with exit 3 (ADR 0290). `looks.py` and
  `flicker.py` try again by themselves; whoever runs the game by hand does not. Within one
  hour a session timing with `--alone` was refused by another's playtests, that one by the
  timed run, and both wrote a shell loop around the game to try again.
- Three sessions took the same number, 0311. `adr.py next` counts the ADR files of every branch
  and worktree (ADR 0119), but a session cites its number in the code well before it writes the
  file.
- The disk went from 155 to 109 GB free in under two hours of four sessions building. One
  worktree's `target/debug` held 32.5 GB, 24 of it executables: each test and example carries
  the whole of its debug information.

## Decision

1. `--wait S`: a run that finds no place looks again every 2 s, for up to S seconds, before it
   ends with exit 3 as before. It says once, on stderr and in its log, whom it waits for. It
   holds with `--alone` too. Without it nothing changes: a run is refused at once.
2. `adr.py next` counts, too, the numbers another worktree's files cite, up to 20 past the last
   ADR (further is an example in a test). This checkout's own citations are left out: they are
   of the ADR it is about to write.
3. The `dev` profile keeps `debug = "line-tables-only"`, as `release` and `play` do: the sim's
   test executable is 48 MB, not 154. A panic's backtrace still names its files and lines.

## Consequences

- Nothing keeps the order of those who wait: whoever looks first after a place is let go takes
  it, and a run `--alone` may wait long while others keep coming. It ends by its S seconds.
- A foreground command of a session ends after ten minutes at most: a long wait goes in the
  background.
- A debugger shows no variables in a dev build unless it is built with
  `CARGO_PROFILE_DEV_DEBUG=full`. Nothing here used one.
- A worktree from before builds its dev profile anew once, beside the old files:
  `cargo clean --profile dev --workspace` frees those. Without `--workspace` it stops at the
  first proc macro DLL rust-analyzer holds: it left 33 of 34 GB so. (Corrected 2026-12-22.)
- CI's Rust caches are keyed by the profiles too, since this change showed they were not: the
  old copy still matched, and each run built 160 crates again for clippy, some 40 s more on Windows.
  (Added 2026-12-22.)
- Two sessions that ask for a number before either cites it still take the same one.

## Tried

A run with `--alone --wait 240` waited 120 s behind another session's playtest, then took the
place. While it held it, a run without `--wait` was refused at once, one with `--wait 1` after
1 s and one with `--wait 120` after 120 s.
