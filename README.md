# Last One Dry — on Shoal

The third version of *Last One Dry* (working title *Sinking Ship*): a first-person battle-royale brawl on a sinking ship. Shove the others into the sea, keep your feet; the last one dry wins.

This time the game runs on **Shoal**, an engine written from scratch in Rust on top of `wgpu`, built for one thing: **many agents thinking in parallel** while the match stays deterministic.

| Version | Engine | Repo |
|---|---|---|
| 1 | Godot 4.7 | [sinking_ship](https://github.com/hanscanonico/sinking_ship) |
| 2 | Unity 6 HDRP | [sinking_ship_unity](https://github.com/hanscanonico/sinking_ship_unity) |
| 3 | Shoal (this repo) | — |

## Status

Scaffold. See [ADR 0001](docs/adr/0001-foundations.md) for the decisions and the targets this version is measured against.

## Layout

- `shoal/` — the engine: `shoal_jobs` (work-stealing scheduler), `shoal_ecs`, `shoal_asset`, `shoal_render`, `shoal_app`.
- `game/` — the game: `sim` (deterministic match), `bots` (parallel AI), `client` (the executable).
- `docs/adr/` — architecture decisions.

## License

MIT for the code. Art is CC0 from the sources listed with it.
