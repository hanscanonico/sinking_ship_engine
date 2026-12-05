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
