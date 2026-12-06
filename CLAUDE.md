# CLAUDE.md

**Last One Dry on Shoal** — third version of the sinking-ship brawl, on an engine written here in Rust + wgpu, specialised in parallel agents. Read `docs/adr/` before changing direction; record new decisions there as a numbered ADR.

## References (read, never edit from here)

- `../sinking_ship` — Godot game, the reference for behaviour (`core/`, `ai/`, `data/`).
- `../sinking_ship_unity` — Unity port: `Data/` (the Godot data as JSON) and `sim/Core.Tests/Golden/` (golden answers) are what `game/sim` is held to; `Assets/Art` is the art source.

## Rules

- `game/sim` is engine-free and deterministic: no floats from hashing order, no wall clock, no thread-count-dependent results.
- Engine crates (`shoal/*`) never depend on `game/*`.
- At most one GPU process at a time; sub-agents work CPU-only in git worktrees.
- `generate_3d` through Blender MCP spends the owner's credits: ask first.

## Commands

```sh
cargo test --workspace            # everything; sim goldens included
cargo test -p sim                 # the sim only
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p last_one_dry         # the game (add `--frames N` to quit after N frames)
```

The soak (CPU, no window): bots-only matches played to their end, every tick checked
(positions finite, seats on their floors, knockouts consistent, matches ending, no panic;
stuck bots reported softly). Run it after changing the sim or the bots; a finding's repro line
replays with `--ships S --seeds N --seats K`, and `--trace FROM..TO --trace-seats a,b` follows
it tick by tick. ADR 0018.

```sh
cargo run --release -p bots --example soak -- --quick      # ~10 s; writes soak-out/report.md, exits 1 on a hard finding
cargo run --release -p bots --example soak -- --ships all --seeds 1..10 --seats 8,64   # the full sweep (over an hour; --memory-gb N, default 8)
```

`cargo` lives in `~/.cargo/bin`: in a fresh Bash, `export PATH="$HOME/.cargo/bin:$PATH"`.

## Working with sub-agents

- Before porting any sim file read `docs/porting.md`. Data is in `data/`, the goldens and fixtures in `game/sim/tests/`.
- Each agent works on its own branch in a worktree, keeps `cargo test` and clippy green for its crate, and leaves the merge to the lead session.
