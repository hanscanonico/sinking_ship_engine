# 0364 — An ADR holds its own summary; the shared table is gone

Status: accepted (2026-12-22)

Summary: Each ADR holds its own `Summary:` and `Changes:` lines, and the index's table is gone: two branches with an ADR each no longer conflict on GitHub; `tools/adr.py find` and `list` read the ADRs themselves

Changes: revises 0125 (the index merged by union), 0303 (`find` reads the index)

## Context

Every ADR added a row at the end of one table, `docs/adr/README.md`, 140 KB by now. ADR 0125 had
git keep both sides' rows (`merge=union`), but GitHub does not honour that rule, and does not run
CI on a pull request in conflict. Of the 25 times a branch took in `main` from 2026-12-19 to
2026-12-22, 8 were stopped by that table alone (the merges replayed without the rule): each a
merge by hand and another run of CI, some seven and a half minutes, during which another row could
land.

The union also kept both versions of a row changed on both sides, and the table said again what
the files say: six rows had lost their date and status, and four files lacked a revision their
row had.

## Decision

1. An ADR's head holds a dated `Status:` line, a `Summary:` line and, if it changes others, a
   `Changes:` line, each on one line. The 346 rows moved there; where row and file differed, the
   file took what it lacked.
2. `docs/adr/README.md` says how ADRs are kept and holds no table; its merge rule is gone.
3. `python tools/adr.py find WORD...` reads the ADRs, and `list` prints them all. `check` (in the
   lint) holds each to its lines and refuses a row left in the page.

## Consequences

- Two branches meet only where both revise the same ADR, on its status line, which is a question
  worth stopping for.
- The list is no longer browsed on GitHub; `list` prints it.
- A branch cut before this that adds or changes a row moves its words into the ADR once, when it
  takes in `main`: `check` names the row.
