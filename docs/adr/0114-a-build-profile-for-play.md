# 0114 — A build profile for play

Status: accepted (2026-12-12); revised by 0360; extended by 0606

Summary: A build profile for play: `./play` builds `play` (release without LTO, 16 codegen units, incremental): a change to the game playable in 2 s, to the sim in 13 s, against 76 s and 4 min; `./play looks` still builds `release`

## Context

`./play` (and `./play now`, `bot`, `test`) built the game with `--release`: thin LTO over a single
codegen unit per crate, with line tables. That is the shipped build's shape (`dist` inherits it),
and its cost fell on every edit-and-play turn. Measured on the owner's machine (20 threads):

| change            | `release`                                  | `play` (below) |
|-------------------|--------------------------------------------|----------------|
| none              | 0.6 s                                      | 0.6 s          |
| the game's crate  | 76 s (all of it the bin's LTO link)        | 2 s            |
| `sim`'s API       | 4 min 17 s (sim 56 s, drawing 58 s, game's lib 124 s, one thread each, then the link) | 13 s |
| cold, deps built  | —                                          | 2 min 25 s     |

The quick soak (CPU: sim and bots) took 17.2 s at best under `release` and 17.6 s under `play`
(eight runs each, alternating, the machine not idle): about 2 %.

## Decision

1. A `play` profile in the workspace's `Cargo.toml`: it inherits `release` (opt-level 3, line
   tables) without LTO, with 16 codegen units and incremental compilation.
2. `./play`, `./play now`, `./play bot` and `./play test` build and run
   `target/play/last_one_dry.exe`.
3. `./play looks` still builds `release`: `tools/looks.py` runs `target/release/last_one_dry.exe`
   and the baseline was taken from it. `dist`, `ci` and `release` are unchanged.

## Consequences

- An edit to the game is playable in seconds rather than minutes; the first `./play` after this
  builds the dependencies once for the new profile (about 2.5 min) into `target/play/`.
- What `./play` runs is not byte for byte the shipped build. Rust keeps floating point semantics
  under any optimisation, so the sim's results are the same; a frame-time question that hangs on
  a few percent is measured on `release` (`cargo run --release -p last_one_dry`).
- Two optimised builds of the game may now sit in `target/`: `play` and `release` (for the looks).
