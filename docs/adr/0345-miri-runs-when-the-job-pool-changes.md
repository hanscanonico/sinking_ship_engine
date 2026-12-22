# 0345 — Miri runs when the job pool changes

Status: accepted (2026-12-22); extends 0310

Summary: Miri runs when the job pool changes: a workflow of its own, on a change to `shoal/shoal_jobs/` only (10 of 359 merges), as its four jobs were a third of each CI run's machine time while runs waited up to 18 minutes for machines

Changes: extends 0310

## Context

With five sessions merging, a CI run waits for machines: on 2026-12-22 the jobs of one run on `main`
waited 700 to 1,077 s before they started, and the run took 24 minutes where 9 is usual. A run is
14 jobs of some 3,850 s in all, and GitHub gives only so many machines at once.

Four of the 14 are Miri on `shoal_jobs`, one a seed: 1,280 s of the 3,850, a third. The crate depends
on no other, and 10 of the 359 merges of the last 14 days touched it. For the rest Miri went over the
same code again.

## Decision

Miri has a workflow of its own (`.github/workflows/miri.yml`), run on a pull request or a push to
`main` that changes `shoal/shoal_jobs/` or the workflow, and by hand (`gh workflow run miri`). The
job is as it was: four seeds, the unit and pool tests.

## Consequences

- A run is 10 jobs and some 2,600 s of machine time, 14 and 3,850 when the pool changes.
- Miri comes from the nightly toolchain, unpinned: what a newer one would find shows at the
  pool's next change, not the day it comes out.
- A pull request's checks are 10 or 14: whoever waits for them reads what is listed and counts no
  fixed number.
