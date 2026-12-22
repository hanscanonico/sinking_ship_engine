# 0071 — Each crate's test files one binary: `sim`'s and `drawing`'s `tests/all.rs`

Status: accepted (2026-12-10); revised by 0128 (the folders modules of `all.rs`)

Summary: Each crate's test files one binary: `sim`'s and `drawing`'s `tests/all.rs`, the files where they were, a test that no file is left out

Changes: revises 0059 (its rewrite command: `--test all -- whole_matches:: …`)

## Context

Cargo makes every file of a crate's `tests/` its own crate: compiled, optimised and linked
alone, run as a process of its own, one after another. `sim` had 104 such binaries and
`drawing` 53. A CI run spent most of its time on them. Of the test build's 1048 s of units
(measured with `--timings`), 616 s were `sim`'s test crates and 173 s `drawing`'s, about 6 s
each against 11 s for the `sim` library itself: each one compiled its own copy of `common/`
and the generics it uses from the library, then linked them all. CI's runners have 4 cores,
so that build took 3 minutes on Linux and 6 to 8 on Windows. The binaries then ran one at a
time, so most of a binary's short tests left 3 of the 4 cores idle.

## Decision

1. **Each of the two crates' test files are modules of one binary**, `tests/all.rs`
   (`autotests = false`, one `[[test]]` named `all`). The files stay where they were, each
   loaded by `#[path]`, so a branch that edits a test file still merges.
2. **`common/` (and `drawing`'s `sinking_common/`) is a module of `all.rs`, built once**; each
   file says `use crate::common;` where it said `mod common;`.
3. **The folders that were a binary of their own already** (`sim`'s `bake/`, `flooding/`,
   `ship_decks/`, `titanic_decks/`, each with a `main.rs`) stay binaries, named in
   `Cargo.toml`: their modules name each other from their own crate root.
4. **A test file left out runs nowhere, so a test says so**:
   `every_test_file_is_in_a_test_binary` fails for a `.rs` file of `tests/` that `all.rs` does
   not list, and for a folder with a `main.rs` that is not a `[[test]]` of `Cargo.toml`. A new
   test file is a line in `all.rs`.
5. **A file's tests are picked by their module**: `cargo test -p sim --test all -- whole_matches::`
   runs what `--test whole_matches` did. ADR 0059's rewrite of the bots' goldens is now
   `REWRITE_OURS=1 cargo test --release -p sim --test all -- whole_matches:: walk_graph_golden:: bot_floor_way_golden::`.

The other crates keep their test files apart (`shell` 7, `shoal_asset` 6, fewer elsewhere):
too few to be worth it, and some need a process of their own (`shoal_audio`'s `no_alloc` sets
the global allocator).

Later the same day, `bots` too (`tests/all.rs`): its four files hold seven tests, three of them
15 to 26 s alone on CI's Windows runner. One after another they left three of its four cores
idle; side by side they take about as long as the longest.

## Consequences

- The test build is one crate instead of 157 for the two of them, with `common/` built once.
  The same 875 tests of `sim` and 350 of `drawing` run (counted before and after).
- The tests of the old files now run side by side in one process, on all cores. Those that
  shared setup through a `OnceLock` of `common/` share it across files now.
- Tests that once had a process each now share one. None set environment variables or the
  current directory, and the two that write files write under folders named for themselves.
  A test that needs a process of its own goes in a folder with a `main.rs` of its own (item 3).
- Revises 0059 (its rewrite command, item 5).
