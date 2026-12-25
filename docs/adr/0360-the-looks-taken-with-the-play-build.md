# 0360 — The looks taken with the `play` build, made by the tool itself

Status: accepted (2026-12-22); revises 0114, 0310; amended 2026-12-25

Summary: The looks and `flicker.py` taken with the `play` build, its pictures `release`'s to the pixel; the tools build it themselves and run a copy, so a session builds on meanwhile (`--exe` for a game already built)

Changes: revises 0114 (the looks' `release`), 0310 (what `--release` stays for)

## Context

The looks and `flicker.py` ran `target/release/last_one_dry.exe`, which nothing else on this
machine needs. A session changing what is drawn has `play` built already, from filming its change,
and then built `release` only for the looks: 250 and 354 s in two pull requests of one session in
one hour (2026-12-22), its one codegen unit and thin LTO beside other sessions' builds. ADR 0114
kept `release` because the baseline was taken from it, not because the pictures differ.

They do not. All 19 shots taken with both builds of one source (2026-12-22, beside other
sessions' builds and runs) are the same to the last bit of every channel, no tolerance: Rust
keeps floating point as written under any optimisation, and the shaders are the same text.

`looks.py` also never built: run after a change without a build, it reported on the old game.

## Decision

1. `looks.py` and `flicker.py` build the game themselves (`tools/built_game.py`,
   `cargo build --profile play -p last_one_dry`) and stop if it does not build. `--exe PATH` takes
   a game already built, such as `main`'s, for a before and after.
2. They run a copy, `target/looks/` or `target/flicker/`: a session goes on building `play` while
   they run, which on Windows fails on a program in use, and the game does not change under them.
3. The baseline stays as it is. `release` is for benchmarks and what is shipped.

## Amendment, 2026-12-25: they build beside a running game

A film was being recorded with `target/play/last_one_dry.exe` when the looks were asked for: cargo
could not remove the file (`Accès refusé`, os error 5) and no shot was taken. Windows lets a running
program's file be renamed, so `built_game.aside` moves a held one to `last_one_dry.exe.held-PID`
before cargo builds: the game plays on, and the next run deletes the file once its game has ended.
If the build fails, the old name is given back. The copy in `target/looks/` is replaced the same
way. A plain `cargo build` beside a running game still fails: run a copy, or rename the file.

## Consequences

- A change filmed under `play` is held to the looks without another build of minutes, and its
  worktree needs no `target/release`.
- The first looks in a worktree that never built `play` build it whole, once.
- A picture that differed between the two profiles would be a finding about the code (it would
  hang on the order of threads or on undefined behaviour), not a reason to go back.
