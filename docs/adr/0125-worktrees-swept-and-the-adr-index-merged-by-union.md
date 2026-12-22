# 0125 — Worktrees swept once merged; the ADR index merged by union

Status: accepted (2026-12-13); revised by 0310, 0315, 0364

Summary: Worktrees swept once merged: `tools/worktrees.py` lists them and `prune --yes` removes one with nothing uncommitted, its HEAD on origin/main and git idle 2 h (its `target/` and branch with it), and stray folders; a session removes its own once its PR is merged; the ADR index merges by union (`.gitattributes`), `adr.py check` finding a row kept twice

## Context

Sessions and their sub-agents each work in a worktree (ADR 0115). A survey on 2026-12-13
found two costs of working side by side.

- 19 worktrees and 6 stray folders under `.claude/worktrees`, most of them done with: of 18
  branches, 16 already held by origin/main. Each worktree builds its own `target/` from cold
  (a play build: 178 s, 81% of its CPU time in third-party crates), 4 to 9 GB for each of
  dev, play and release. About 45 GB in all. Nothing removed a worktree once its pull request
  was merged.
- Of the 24 merges of origin/main into a branch since 2026-12-05, 18 had to be resolved by hand
  in `docs/adr/README.md`: two branches each adding an ADR add a row at the same place, the
  table's end, and git calls that a conflict.

## Decision

1. `python tools/worktrees.py` lists every worktree (branch, uncommitted files, commits not on
   origin/main, hours idle) and the folders in `.claude/worktrees` that are no worktree.
   `prune --yes` removes, with its `target/` and its branch, a worktree with nothing
   uncommitted whose HEAD origin/main holds and that git has not touched for `--idle` hours
   (2 by default), and a stray folder as idle. It never takes the main checkout or the one it
   runs in. Its tests (`tools/test_worktrees.py`) run in CI and `./play check`.
2. A session removes its own worktree once its pull request is merged (`git worktree remove`
   from the main checkout, which ADR 0115 allows); the sweep picks up what was left.
3. `docs/adr/README.md` merges by union (`.gitattributes`): both sides' rows are kept, without a
   conflict. A row both sides changed comes out twice; `tools/adr.py check` (CI's lint) finds
   it and says to make the two one.

## Consequences

- Idle means git's own files untouched: a session reading files there for hours without git is
  seen as idle. Nothing is lost by a wrong guess (its work is all on origin/main), only its
  build and its folder.
- Two new rows may land out of order after a union merge; the index has tolerated that since
  `renumber` (ADR 0119).
- Left out: a compile cache shared between worktrees (sccache would serve the third-party
  crates, the 81%), which needs a program installed on the owner's machine.
