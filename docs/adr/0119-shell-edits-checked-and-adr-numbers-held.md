# 0119 — Shell edits held to what Edit is held to; ADR numbers taken from every branch

Status: accepted (2026-12-12); revised by 0303, 0313; extended by 0387

Summary: Shell edits held to what Edit is held to: `claude_after_edit.py` runs after Bash and PowerShell too, on each `.rs` and `.wgsl` file git sees changed in the checkouts the command touched, once per change; ADR numbers from `python tools/adr.py next` (one past any ref's or worktree's), held by `adr.py check` (in `tools/lint.py`), moved by `adr.py renumber`

## Context

A retrospective of the sessions of 2026-12-09 to 2026-12-12 found two costs that recurred.

- Of the edits to `.rs` files, about 2,400 were made by shell (`python - <<EOF` writing the
  file, `sed -i`, `cat >>`) against about 1,000 by Edit or Write. `claude_after_edit.py`
  (rustfmt, the 3-line comment rule) ran only after Edit or Write, so a dozen comment blocks
  over 3 lines and an unformatted file were first seen by the pre-commit hook or by CI.
- In 16 sessions an ADR was renumbered after its number turned out to be taken by a branch
  written side by side (0054, 0061, 0064, 0067, 0071, 0075, 0114, 0116 among them): its file,
  title, index row and every reference rewritten by hand. One pair reached main (0055).
  Sessions and their sub-agents share one repository, so each branch and worktree is visible to
  every other, but "the next number" was read from the session's own checkout.

## Decision

1. `tools/hooks/claude_after_edit.py` runs after Bash and PowerShell too. It checks every `.rs`
   and `.wgsl` file git sees changed or new in the checkouts the command touched (where it
   ran, where it `cd`s or `git -C`s, a `.claude/worktrees/NAME` path it names), each once per
   change of size or time (kept in the checkout's git dir, `claude-after-shell.json`). About
   0.15 s per command. Its tests: `tools/test_after_edit.py`, in CI and `./play check`.
2. `python tools/adr.py next` gives a new ADR's number: one past the highest that any ref
   (`git log --all`) or any worktree on disk holds.
3. `python tools/adr.py check` holds each number to one file (0055's pair excepted), each title
   to its number, the index to every ADR and every `ADR NNNN` written in the repository to an
   ADR that exists. It runs in `tools/lint.py` (`adrs`), so in CI and `./play check`.
4. `python tools/adr.py renumber OLD [NEW]` moves an ADR of this branch to a free number: its
   file, its title, bare numbers in `docs/adr/` and `ADR OLD` or its file name elsewhere. Run
   it before merging main into the branch, while OLD is still the branch's alone.

## Consequences

- A file written by a script is formatted and its comment blocks reported at once, as an
  Edit's is; rustfmt may rewrite it under a script of several steps (it says so).
- Numbers can be skipped (a branch abandoned holds its number); the index tolerates gaps.
- A branch pushed from another machine and not yet fetched is not seen by `next`.
- This ADR was first written under the number the `online/*` branches already held, and
  moved to this one by `renumber`.
