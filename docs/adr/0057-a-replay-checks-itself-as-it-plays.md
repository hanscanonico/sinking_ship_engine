# 0057 — A replay checks itself as it plays

Status: accepted (2026-12-09); revised by 0137

Summary: A replay checks itself as it plays

Changes: revises 0019 (format 2)

## Context

A replay is the match its choices make, fed its input log (ADR 0019, D4). The only check that it
still is that match was `InputLog::matches`: the seed, the seats and the data hash. Three things
slipped through:

- **The data hash left out data the match reads.** `physics/sea.json` (`MatchConfig::sea`) feeds
  the bake and every stepper; `sim/index.json` (`MatchConfig::grid`) sets the spatial index's
  cells, and some answers come in their order. A change to either replayed old files wrong.
- **A change to the sim itself was never seen.** A build whose physics or bots moved plays an old
  log into another match, and nothing said so. The runner folds a digest of the snapshot once a
  second (`SnapshotDigest`), but the file kept none of it.
- **Bad data panicked late.** The sea, the grid and the pacing were read on their first ask,
  possibly on the match's thread or a bot's worker, and a replay's choices could name files to
  read and panic on (finding 4 of the review, below).

## Decision

1. **Replay format 2** (`ReplayFile::FORMAT`). After the summary the file keeps the build that
   recorded it and the digest's
   **checkpoints**: `(tick, digest)` every 10 s of the log (`SnapshotDigest::CHECKPOINT_TICKS`,
   kept by `MatchRunner` as it steps) and one where it ended. A checkpoint falls on a fold of
   the digest, so it covers the state at its tick exactly.
2. **Played again, a replay is held to them** (`ReplayCheck`): after each step the runner's
   digest is compared with the checkpoint of its tick. The first that differs is told once, as
   "diverged at mm:ss" (it went wrong in the 10 s before); the verdict is `Verified`, `Holding`,
   `Diverged(tick)` or `Unverified`. `replay_check` prints both builds, every divergence and the
   verdict. The client puts the notice in the prompt's place under the crosshair: from the
   divergence on, and for the first 5 s of a file that cannot be checked.
3. **The build is told, not enforced.** Another build may well play the same match; the
   checkpoints say whether it does. The sim does not know its build: the caller names it, where
   the replay is written (`ReplayFile::with_checkpoints`, through `ReplayStore::record`) and
   where it is played again (`ReplayCheck::of`), and a divergence names both. The client names
   itself `{version}+{commit}`, the commit `LAST_ONE_DRY_COMMIT` from its own build script
   (`unknown` without one); `replay_check` and the tests give the version alone. So only the
   binary that embeds the commit is built again as HEAD moves, never the sim and what uses it.
4. **Format 1 still reads**, unverified: no build, no checkpoints. Its input log (`SSIL` format 1)
   is held to the data hash of its day, without the sea and the grid
   (`MatchConfig::data_hash_before_sea`), so the owner's replays still play. Logs are format 2
   now: the hash takes in the sea and the grid (`describe_fields!` walks `SeaPhysics` and
   `IndexRules` like the rest). `holds` compares the sea and grid by what they describe, as each
   config reads its own, so a replay's config still skips walking her ship (#645).
5. **A config reads its sea, grid and shared pacing as it is made** and reports what did not
   read, and `SeaPhysics::problems` / `IndexRules::problems` / `SinkPacing::problems`, among its
   problems (`MatchConfig::problems`), the sea and pacing only where physics sinks her. Asking a
   config that has these problems for its sea or grid still panics: the flow refuses such a
   config first.
6. **A data class missing from the hash's walk does not compile**: `describe_fields!` takes the
   struct apart without `..`, its deliberately unhashed fields listed (`unhashed: resource_name`,
   `kinds`, `resource_path`, and the private caches `end`, `ends`, walked in their own modules).
7. **Choices read from a file are problems, never a panic or a path.** A ship, open sea, scenario
   or hit that does not read is one of `MatchChoices::problems`. A scenario or hit given as a file
   is read only where fixtures are given (the tools and tests); a replay's choices have none. A
   scenario or bot tier must be a plain name (letters, digits, `_`, `-`).

## Consequences

- Every replay saved before this plays, unverified. A replay saved from now on tells whether the
  build playing it makes its match, and where it stopped doing so.
- A replay grows by 72 bytes a checkpoint, 6 a minute of match.
- A replay recorded by a test, or by a client built without its build script, names
  only a version: the checkpoints still hold it, the build line says less.
- The default match's data hash changed (`tests/survival.rs` pins both, before and with the sea).
