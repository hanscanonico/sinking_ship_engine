# 0310 — Sessions' frictions, measured from their transcripts and removed

Status: accepted (2026-12-21); revised by 0354, 0360

Summary: Sessions' frictions, measured from their transcripts: tests, soaks and checks run with `--profile play`, not `--release`; CI's tests in four parts (the bots' matches apart), its LFS copy without the looks, two flakes closed; both guards judge by the file written; `worktrees.py remove NAME`

Changes: extends 0114, 0125, 0303; revises 0128 (four parts), 0135 (the LFS key)

## Context

Three days of sessions (2026-12-19 to 2026-12-21, 6,550 tool calls) and CI's last 200 runs, read
for what refused, failed or waited:

- 57 hours went in calls over 90 s. About 17 of them were `cargo test`, `build` and `run` with
  `--release` for the sim, the bots and the drawing: 176 to 258 s a call, most of it one codegen
  unit a crate and the thin LTO link. `play` (ADR 0114) has neither, but CLAUDE.md and the
  tools' pages named `--release`.
- CI's longest job was the game's crates (395 to 683 s): the bots' whole matches, 240 to 273 s
  of it, ran before everything else in it.
- Two of main's runs failed for no fault of the code. `apt-get update` failed three times on
  Microsoft's package list (403), which nothing here uses. In the lint job `cargo-binstall`
  asked `rustc` its version, which set rustup installing the pinned toolchain, and ended first;
  the next step found half a toolchain and could not mend it.
- The cache store stood at 10.5 GB of its 10: six LFS copies of 1.1 GB each. Their key covered
  the looks' baseline, which no CI step reads, so each look retaken made a copy, and each copy
  carried the objects of those before it.
- The scripted edit guard (ADR 0303) refused notes that only mention a `.rs` file; twice the
  command it refused also merged a pull request. The main checkout's guard (ADR 0115) read
  `$TEMP/x.md` as a file in the main checkout.
- `git worktree remove` failed with "Invalid argument" and stopped the commands after it: the
  strays it left hold proc macros' DLLs, which rust-analyzer keeps loaded.

## Decision

1. Tests, soaks and checks run on this machine use `--profile play`. `--release` stays for what
   reads `target/release/` (the looks, `flicker.py`) and for benchmarks. CLAUDE.md says so, and
   the tools' pages, `docs/porting.md` and `./play soak` name `play`.
2. CI's tests run in four parts a system: the bots' tests leave the game's part, which keeps the
   soak. (Revises 0128's three.)
3. CI drops Microsoft's package list before `apt-get update`, and the lint job installs the
   toolchain before the tools that may ask for it.
4. CI neither fetches nor keys its LFS copy on `looks/`. The key's prefix is new (`art-`), so the
   copy starts afresh without the old objects. (Revises 0135's key.)
5. The scripted edit guard judges a script by the files it writes when it spells out every one,
   and by whether it names a source, as before, when it does not. The main checkout's guard
   reads variables set in the command or the environment; a file under an unknown one passes.
6. `python tools/worktrees.py remove NAME` removes a session's own worktree and branch, refuses
   one holding work, and leaves the files a program holds to `prune`.
7. On Windows CI's tests are built with `--tests`, and the doc tests run apart: a bare
   `cargo test` also builds the 38 examples, none of which holds a test. Linux, with time to
   spare, still builds them, so each is known to link. (Added the same day.)

## Consequences

- Measured under `play` on the owner's machine, 8 build jobs, not idle: the sim's and bots' tests
  built cold in 54 s; after a change to the sim, its tests built in 7 s; its whole suite passed
  in 79 s. `--release` was not timed beside it: the sessions' calls above and ADR 0114's table
  (a change to the sim: 4 min 17 s against 13 s; the quick soak 2% slower under `play`) stand
  for it.
- `target/play` stands beside `target/debug` in a worktree that tests this way; a worktree that
  also takes the looks holds `target/release` too.
- A file written under a variable no one can read (`$OUT/x`, set by a script) is no longer
  refused in the main checkout: the guard is against slips.
