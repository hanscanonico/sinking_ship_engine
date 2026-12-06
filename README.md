# Last One Dry — on Shoal

The third version of *Last One Dry* (working title *Sinking Ship*): a first-person battle-royale brawl on a sinking ship. Shove the others into the sea, keep your feet; the last one dry wins.

This time the game runs on **Shoal**, an engine written from scratch in Rust on top of `wgpu`, built for one thing: **many agents thinking in parallel** while the match stays deterministic.

| Version | Engine | Repo |
|---|---|---|
| 1 | Godot 4.7 | [sinking_ship](https://github.com/hanscanonico/sinking_ship) |
| 2 | Unity 6 HDRP | [sinking_ship_unity](https://github.com/hanscanonico/sinking_ship_unity) |
| 3 | Shoal (this repo) | — |

## Status

Playable, pre-release. You play solo against bots: menu, match, pause, results and settings. The targets come from [ADR 0001](docs/adr/0001-foundations.md); see [Benchmarks](#benchmarks) for where they stand.

**The match (`game/sim`, `game/bots`)**
- The Godot game's deterministic 30 Hz sim and its bots, ported file for file. They are held to the Unity port's golden answers, including three whole matches played to their digest.
- The bots think side by side on Shoal's job pool. A match plays to the same digest on 1 thread or 20 ([ADR 0005](docs/adr/0005-bots-side-by-side.md)). Each bot's floors are copied from one walk graph built once ([ADR 0010](docs/adr/0010-decks-walk-graph-built-once.md)).
- **Crowd mode**: the Titanic with 64 to 128 seats (`--seats 128`). It changes her layout, not the rules ([ADR 0006](docs/adr/0006-crowd-mode.md)).
- The match steps on a thread of its own, so a slow tick delays the match, not the frame ([ADR 0007](docs/adr/0007-match-thread.md)).
- Her ships in `data/ships`, from the tug and the trawler to the Titanic.

**The engine (`shoal/`)**
- `shoal_jobs`: a work-stealing pool whose results never depend on the thread count. `shoal_ecs`: an archetype ECS with deterministic parallel queries.
- `shoal_render`: PBR, physical light units and automatic exposure ([ADR 0002](docs/adr/0002-physical-light-and-exposure.md)), cascaded shadows, SSAO, bloom, fog and AgX. It also draws the open sea, interiors lit by clustered lamps with cached shadows ([ADR 0004](docs/adr/0004-interiors-layers-and-room-probe.md)), skinned figures, and lit sprites ([ADR 0011](docs/adr/0011-sprites.md)).
- `shoal_asset`: glTF, baked offline into a cache of GPU-ready meshes and BC7/BC5 textures, loaded with one read per file ([ADR 0003](docs/adr/0003-baked-asset-cache.md)).
- `shoal_audio`: a lock-free mixer with buses and 3D voices. `shoal_ui`: text, panels and menu widgets. `shoal_app`: the window, input and frame loop.

**The presentation (`game/drawing`, `game/sound`, `game/shell`, `game/client`)**
- Her hull, rooms and fittings are drawn from her data, in the Unity materials ([ADR 0009](docs/adr/0009-her-paints-from-unity-materials.md)).
- The seats are MakeHuman people with Quaternius animations.
- The match is heard through the Unity game's MatchAudio ([ADR 0008](docs/adr/0008-match-audio.md)). The HUD, the knockout feed, the menus and the results are ported from the Unity game.

**Not yet**
- No online play: solo against bots ([ADR 0001](docs/adr/0001-foundations.md) §8).
- The replays' list is not drawn in the menu yet.
- Godot's and Unity's columns in the benchmark table come from ADR 0001, not from runs on the same machine.

## Running it

```sh
cargo run --release -p last_one_dry                         # the menu
cargo run --release -p last_one_dry -- --play               # straight into a match: Titanic, 8 seats
cargo run --release -p last_one_dry -- --play --seats 128   # Crowd mode
cargo run --release -p last_one_dry -- --bake               # bake the asset cache, no window
```

The first start bakes the asset cache (`target/asset-cache`, about a minute on 20 threads). Every later start loads it.

Click to take the mouse, Esc to free it. WASD to walk, Space to jump, left click or F to shove, right click or Shift to brace, G to grab. Tab flies a free camera, F12 quits.

## Benchmarks

ADR 0001's targets, on the Titanic with 8 seats unless a row says otherwise.

| Metric | Target | Godot | Unity | Shoal |
|---|---|---|---|---|
| Cold load (process start to match ready) | < 10 s | 95–153 s | ~170 s | *to fill (GPU run)* |
| Frame time p99 | ≤ 16.7 ms | — | 86 ms | *to fill (GPU run)* |
| Sim + bots tick p99 (CPU bench) | < 8 ms | 21 ms | — | 27.6 ms (busy machine, see below) |
| Sim + bots tick p99 (in the game) | < 8 ms | 21 ms | — | *to fill (GPU run)* |
| Crowd mode, 128 seats: frame p99 | ≤ 16.7 ms | — | — | *to fill (GPU run)* |
| Crowd mode, 128 seats: tick p99 (CPU bench) | — | — | — | 32.1 ms (busy machine) |

### CPU: match load and ticks

`cargo run --release -p bots --example benchmarks`. Each case is a match with every seat a bot, seed 1701, 120 s of match at 30 Hz. The first 5 s are left out of the tick figures; the first tick is shown on its own. The bots think on a pool of every hardware thread but two, the size the game uses. *Load* is her config, her sinking schedule, the sim and every bot's floors. It does not include the window, the GPU or the art.

| Ship | Seats | Config | Schedule | Sim & bots made | Load | First tick | Ticks | Tick median | Tick p99 | Tick max | Bots p99 | Sim p99 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| titanic | 8 | 0.39 s | 6.20 s | 0.70 s | **7.29 s** | 19.2 ms | 3450 | 1.88 ms | **27.59 ms** | 45.3 ms | 26.18 ms | 7.55 ms |
| titanic | 64 | 0.25 s | 2.67 s | 0.49 s | **3.41 s** | 45.6 ms | 3450 | 5.04 ms | **17.26 ms** | 37.1 ms | 15.27 ms | 2.09 ms |
| titanic | 128 | 0.25 s | 3.00 s | 0.56 s | **3.81 s** | 89.4 ms | 3450 | 13.10 ms | **32.12 ms** | 50.8 ms | 28.81 ms | 4.06 ms |
| steamer | 8 | 0.01 s | 0.09 s | 0.02 s | **0.13 s** | 1.5 ms | 3450 | 0.63 ms | **20.05 ms** | 34.0 ms | 19.85 ms | 0.36 ms |

Machine: 13th Gen Intel(R) Core(TM) i7-13650HX, 20 hardware threads, windows; bots on a pool of 18 threads (hardware threads - 2, as the game sizes it).

*These figures were measured on 2026-12-06 while other builds kept the CPU at 100%. A fork-join tick over 18 threads waits for its slowest thread, so the p99 and max columns are inflated. The medians are closer to the truth. An earlier 10 s run of the Titanic at 8 seats gave a p99 of 4.7 ms. Rerun on an idle machine before quoting.*

### The game (GPU)

`pwsh scripts/bench.ps1` runs the CPU table above and then the game itself: `last_one_dry --play --frames 3600`, at 8 and at 128 seats. The asset cache is baked first. *Cold load* is from the process's start to "match made", when the window, the GPU, her drawing, the people, the match and its bots are all ready. Frames and ticks are what the game prints when it quits. The script writes `bench-out/benchmarks.md`.

| Seats | Cold load | Frame median | Frame p99 | Frame max | Tick median | Tick p99 | Tick max |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | *to fill* | *to fill* | *to fill* | *to fill* | *to fill* | *to fill* | *to fill* |
| 128 | *to fill* | *to fill* | *to fill* | *to fill* | *to fill* | *to fill* | *to fill* |

GPU: *to fill* (target: RTX 5070 Laptop GPU).

## Release build

`pwsh scripts/package.ps1` builds the game in release and writes `dist/LastOneDry-<version>-windows-x64.zip`. The zip holds the executable, `assets/`, `data/`, the asset cache baked beside the executable (`last_one_dry --bake`), the licence, this README and `RUN.txt`. The game reads its files from beside its executable when an `assets` folder is there, and from this checkout otherwise (`shoal/shoal_paths`). The cache names its sources by their path from the cache, so it stays valid wherever the zip is unpacked. `-NoCache` leaves the cache out; the game then bakes it on its first start.

## Layout

- `shoal/`: the engine. `shoal_jobs` (work-stealing pool), `shoal_ecs`, `shoal_asset` (glTF and the baked cache), `shoal_render`, `shoal_audio`, `shoal_ui`, `shoal_app` (window and loop), `shoal_paths` (where a shipped game's files are).
- `game/`: the game. `sim` (the deterministic match), `bots` (the bots, side by side), `drawing` (her drawing, the people, effects, as data), `sound`, `shell` (menus, HUD, settings, words), `client` (the executable).
- `data/`: ships, rules, bots and words, as JSON. `assets/`: the art and sounds (Git LFS).
- `docs/adr/`: architecture decisions. `scripts/`: benchmarks and packaging.

## License

MIT for the code. Art is CC0 from the sources listed in [assets/SOURCES.md](assets/SOURCES.md).
