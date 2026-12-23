# 0387 — An ADR's number is held from when it is asked for

Status: accepted (2026-12-23)

Summary: `tools/adr.py next` holds the number it gives for the worktree that asked, till its ADR is written or 12 hours pass; every other worktree is given the next one, so two sessions asking minutes apart no longer take the same

Changes: extends 0119 (`next`), 0313 (numbers cited count)

## Context

`next` read what is written or cited in every worktree, and only said the number. On 2026-12-23
one session asked at about 06:01, in a command that ran its tests after, and wrote its ADR at
06:06; another asked at about 06:02 and wrote at 06:04. Both had 0383. The second to merge failed
CI's lint, seven minutes, and was numbered again. Three sessions had
clashed so on 2026-12-21 (ADR 0313).

## Decision

1. `next` makes a file named by the number in the repository's own git folder (`adr-held`), which
   all its worktrees share, with the asking worktree's path in it. The file is made only if it is
   not there, so of two asking at once one gets the next number.
2. Asked again from the same worktree, it gives the same number till an ADR has it: a session may
   ask as often as it likes.
3. A number written anywhere, or held for more than 12 hours, is let go.
4. `renumber` takes its number the same way, and refuses one held for another worktree.

## Consequences

- A number asked for and never used may stay a gap in the list.
- A session that needs two numbers writes the first ADR before it asks for the second.
- A branch cut before this neither holds numbers nor sees those held, till it takes in `main`; it
  still sees what is written and cited.
