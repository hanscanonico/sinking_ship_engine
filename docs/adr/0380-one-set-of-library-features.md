# 0380 — Every crate is built on the same libraries, whichever are asked for

Status: accepted (2026-12-23)

Summary: A library has the same features whichever crates `-p` names, so what one build made the next one uses: the whole game's features asked for in `[workspace.dependencies]`, and in `sim`, `shoal_render` and `shoal_net` for libraries they only stand on; `wgpu`'s noop backend always built; held by `tools/feature_sets.py` in the lint

Changes: extends 0075 (a linter, `features`)

## Context

Cargo gives a library the features asked for by the crates chosen with `-p`, and another set of
features is another build of it and of all that stands on it. Fifteen of the 181 libraries
changed with the choice. A session builds the game, tests it, tests `drawing`, the renderer and
the bots by turns: one worktree held `wgpu` built ten times, `naga`, `glam` and `bytemuck` four
times each.

Three did most of it. The tests alone asked for `wgpu`'s noop backend, so building the game and
testing it each had a renderer of their own. `indexmap`'s `hashbrown` had two more features in the
game than under `sim` alone, so `sim` and `bots` were built twice. `log`, `indexmap`,
`num-traits`, `thiserror` and `windows` had fewer under `shoal_render` alone.

Cargo's own answer, `resolver.feature-unification = "workspace"`, is still unstable in 1.100.

## Decision

1. `[workspace.dependencies]` asks for what the whole game does (`log`'s `std`, `bytemuck`'s
   `extern_crate_alloc`, `wgpu`'s `noop`). The noop backend is only ever given to a renderer that
   asks for it by name (`NoopBackendOptions::enabled`), as the tests do.
2. Where the library is one a crate only stands on, the crate names it for its features alone,
   with a line saying so: `hashbrown` in `sim`, `indexmap`, `num-traits`, `thiserror` and four of
   `windows`' features in `shoal_render`, `log` in `shoal_net`. No library is new to the game.
3. `python tools/feature_sets.py` (the lint's `features`) chooses each crate alone, to build and
   to test, and names a library with fewer features than the whole workspace gives it. `shell`,
   `sound`, `shoal_ui`, `shoal_audio` and `shoal_asset` are left out: seldom built alone, with
   little standing on them.

## Consequences

- Seven builds the sessions make, one after another in an empty `target/play` (the game, its
  tests, `drawing`'s and the game's, `shoal_render`'s, `drawing`'s, the bots' and the sim's, the
  soak): 274 crates built instead of 304, 536 s instead of 723 on a shared machine. None of ours
  is built twice.
- After a change to `shoal_render`, the same seven build it once, not three times.
- Tests of `drawing` alone still build a few small libraries of their own.
- When cargo's setting is stable it replaces all of this.
