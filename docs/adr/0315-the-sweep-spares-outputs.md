# 0315 — The worktrees' sweep spares outputs

Status: accepted (2026-12-22)

Summary: `worktrees.py prune` leaves a worktree holding over 200 MB of outputs git ignores (films, soaks; its build left out) and says so; `remove NAME` takes it once looked at

Changes: revises 0125 (nothing lost by the sweep)

## Context

`python tools/worktrees.py prune --yes` removes a worktree with nothing uncommitted whose HEAD is
on origin/main (ADR 0125), which held that nothing is lost by it but a build and a folder. It
is not so: what git ignores is not in `git status`. On 2026-12-21 the sweep was ready to take
`trailers`, with four finished trailers and 3.7 GB of footage in `trailers-out/`.

## Decision

1. The sweep leaves a worktree, or a stray folder, that holds over 200 MB of what git ignores,
   `target/` left out, and says how much and in which folder. A session's shots and logs are
   under that and go as before.
2. `remove NAME` is how such a one goes, once looked at: it says what outputs went with it.
3. A removal goes on past a file a program holds, and says how many stay. It stopped at the
   first: rust-analyzer holds some ten DLLs of the proc macros while its session lives, and two
   worktrees removed on 2026-12-21 left 30 GB of `target/` behind them. (Added 2026-12-22.)

## Consequences

- A worktree with long films or soaks stays until someone looks. `list` names it.
- Outputs under 200 MB are still swept without a word, a small video among them.
