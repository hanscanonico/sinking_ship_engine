# 0128 — The tests quicker: the sim's tests one binary and a CI job of their own, each sinking baked once

Status: accepted (2026-12-13); revised by 0310

Summary: The tests quicker: `sim`'s folders modules of its `tests/all.rs` (one binary, 1337 tests); CI's tests in three parts a system (`sim`, the rest of the game's crates with the soak, the engine); a sinking baked once per test binary and taken by the configs that would bake it again (`MatchConfig::take_sinking`), the bake's own tests baking theirs; independent matches a test compares played side by side

Changes: revises 0071 (item 3: the folders no longer binaries of their own)

## Context

A CI run waited on its Windows job of the game's crates: 10 minutes against 5 for the engine's,
of which 195 s built the tests, 271 s ran them and 77 s ran the quick soak. The tests' time
was in five binaries: `sim`'s `all` (97 s), `bake` (57 s) and `flooding` (12 s), `drawing`'s
`all` (46 s) and `bots`' `all` (38 s). Timed test by test (`--report-time` on 4 threads, as on
CI's runners), each binary kept its 4 threads busy: what it took was the work in it, not one
test left alone at its end. On a 20-thread machine it was the reverse: each binary waited on its
longest test (`bake` 18.5 s, `all` 19 s, `bots` 18.5 s, `drawing` 16 s), one after another.

Much of the work was done twice. Timers put in the sim found `sim`'s `all` baking 126
sinkings, 20 of their 27 s on a ship, seed and scenario already baked by another test (the
weak steamer of `common::sinking::breaking`, 36 times; each ship of the fleet on seed 1, three
times). `bots`' tests baked the Titanic's six times, `drawing`'s each struck ship's once per
test. `sim`'s four folders with a `main.rs` were binaries of their own (ADR 0071's item 3):
four more links, and four more processes run one after another.

## Decision

1. **`sim`'s folders are modules of `tests/all.rs`** (`bake`, `flooding`, `ship_decks`,
   `titanic_decks`, each by `#[path = "NAME/main.rs"]`), with `common` built once for them all;
   what a folder's files share is named through the folder (`crate::flooding::box_barge`).
   `every_test_file_is_in_a_test_binary` checks a folder's `main.rs` is listed there. Its 1337
   tests are those of the five binaries, counted before and after; one picks a folder's by its
   module (`-- bake::`).
2. **CI tests in three parts on each system**: `sim` (`-p sim`, without the art or ALSA, which
   it never reads), `game` (`bots`, `drawing`, `shell`, `sound` and the quick soak) and
   `engine` as before. `sim` and `game` take about as long, each well under the one job.
3. **A sinking is baked once per test binary and taken by the configs that would bake it
   again**: `MatchConfig::take_sinking` takes another config's finished choice as if received
   (nothing left to bake, the same `Choice`); `sim`'s `common::sinking::baked_once` keeps the
   choices by data, ship, seed and scenario (their descriptions hashed), `drawing`'s
   `sinking_common::sim` by its choices, `bots`' tests' `config` by ship and seed. A test of the
   bake itself (`bots`' `bake.rs`, `sim`'s side-by-side bakes but for their in-turn answer)
   still bakes its own. `a_finished_choice_taken_makes_the_schedule_its_bake_made` holds a
   taken one to the very schedule, byte for byte.
4. **A test that plays independent matches to compare them plays them side by side**: the
   side-by-side bakes' widths, and `bots`' whole matches (own floors, copied, in turn and
   beside), its liners, its 1 and 18 threads, its fleet. On 4 cores this changes nothing; on
   more, such a test no longer holds its binary up.
5. A test's needless repeats are left out: the iceberg's corners over the sea are checked
   once each, not once per triangle that has them.

## Consequences

- On CI's Windows runners the one job of 10 minutes became `sim` in 5.6 (its tests 162 s, its
  build 101 s from a cold cache) and `game` in 3.4 (its tests 43 s against 91 s, the soak 35 s);
  on Linux 2.8 and 2.4 (a second run: 5.2, 6.2, 3.6 and 3.2). The game's job took 7.7 to 10.7
  minutes over the ten runs before; the engine's, 4.8 to 8.6, is now the run's longest.
- On a 20-thread machine the game's crates' tests went from about 97 s to 76 s: `sim` 53 s as
  five binaries to 43 s as one, `drawing` 18.7 s to 13.7 s, `bots` 18.5 s to 14 s.
- A taken sinking skips the bake in that test, so the bake is tested where it is meant to be:
  `sim`'s bake goldens, side-by-side bakes and `bots`' `bake.rs` bake theirs, and the soak bakes
  every match's.
- The cache is per binary: a test run alone still bakes its own.
- Revises 0071 (item 3: the folders are no longer binaries of their own).
