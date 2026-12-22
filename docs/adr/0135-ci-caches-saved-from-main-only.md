# 0135 — CI's caches saved from main only, one LFS copy for both systems

Status: accepted (2026-12-13); revised by 0310, 0354

Summary: CI's caches saved from main only (`save-if`, `actions/cache/restore` on every run and `save` on main), one LFS copy for both systems (`enableCrossOsArchive`); the merged pull requests' caches and main's superseded keys deleted once

## Context

GitHub Actions keeps 10 GB of caches per repository. Past that it evicts the least recently
used, and it drops any cache not read for 7 days. On 2026-12-13 the store held 9.86 GB:

- about 4.5 GB of pull requests' caches (#128, #129, #132, #135, #137). A pull request's cache
  is read only by that pull request's runs, so once it is merged nothing reads it again;
- about 3 GB of main's superseded keys: two older LFS copies, each stored once per system
  (~0.5 GB a copy), and five older `asset-cache` keys per system;
- about 2.5 GB in use: the current LFS copy, the current baked art, main's Rust caches.

A large pull request could push main's Rust caches out, and main's next runs then built cold.

## Decision

1. Caches are saved only by runs on `main`. Pull requests restore main's caches (a branch may
   read its base branch's) and save none: `Swatinem/rust-cache` takes `save-if` on the ref, and
   the LFS and baked-art caches are split into `actions/cache/restore` on every run and
   `actions/cache/save` on main, when the exact key was not already there.
2. The baked art is saved in a step after the tests, before rust-cache's post step empties
   `target/`, instead of by `actions/cache`'s own post step.
3. The LFS copy is saved once for both systems (`enableCrossOsArchive`), not once per system.
   The LFS copy is saved right after `git lfs pull`, so a failed test still leaves it saved.
4. The dead entries were deleted once by hand (`gh cache delete`): the merged pull requests'
   caches and main's superseded keys.

## Consequences

- The store holds about one copy of each live cache, ~2.5 GB, and pull requests no longer
  push main's caches out.
- A pull request that changes the art, the asset sources or the dependencies builds those
  parts from main's older copy (or cold) on each of its runs until it merges.
- Several main jobs may try to save the same new LFS key at once; all but one fail with a
  warning ("unable to reserve cache"), which does not fail the job.
