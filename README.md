# Last One Dry — on Shoal

The third version of *Last One Dry* (working title *Sinking Ship*): a first-person battle-royale brawl on a sinking ship. Shove the others into the sea, keep your feet; the last one dry wins.

This time the game runs on **Shoal**, an engine written from scratch in Rust on top of `wgpu`, built for one thing: **many agents thinking in parallel** while the match stays deterministic.

| Version | Engine | Repo |
|---|---|---|
| 1 | Godot 4.7 | `sinking_ship` |
| 2 | Unity 6 HDRP | `sinking_ship_unity` |
| 3 | Shoal (this repo) | — |

## Status

Playable, pre-release. You play solo against bots or online with others: menu, match, pause, results, settings and replays. The targets come from [ADR 0001](docs/adr/0001-foundations.md); see [Benchmarks](#benchmarks) for where they stand.

**The match (`game/sim`, `game/bots`)**
- The Godot game's deterministic 30 Hz sim and its bots, ported file for file. The sim's rules are held to the Unity port's golden answers; the bots have answers of our own, including three whole matches played to their digest ([ADR 0059](docs/adr/0059-the-bots-answers-are-ours.md)).
- The bots think side by side on Shoal's job pool. A match plays to the same digest on 1 thread or 20 ([ADR 0005](docs/adr/0005-bots-side-by-side.md)). Each bot's floors are copied from one walk graph built once ([ADR 0010](docs/adr/0010-decks-walk-graph-built-once.md)).
- **Crowd mode**: the Titanic with 64 to 128 seats (`--seats 128`). It changes her layout, not the rules ([ADR 0006](docs/adr/0006-crowd-mode.md)).
- The match steps on a thread of its own, so a slow tick delays the match, not the frame ([ADR 0007](docs/adr/0007-match-thread.md)).
- Her ships in `data/ships`, from the tug and the trawler to the Titanic.
- **Online play**: private rooms by a code and quick games filled with bots, 2 to 8 players, the match held by a server; the same build and data on both ends ([ADR 0118](docs/adr/0118-online-play.md), [ADR 0120](docs/adr/0120-online-play-in-the-client.md)).
- Replays are recorded, watched at 1×, 2× or 4× and sought by a timeline or ten seconds at a time ([ADR 0199](docs/adr/0199-a-replay-sought.md), [ADR 0202](docs/adr/0202-a-replays-seek-steps-on-from-where-it-stood.md)).

**The engine (`shoal/`)**
- `shoal_jobs`: a work-stealing pool whose results never depend on the thread count.
- `shoal_render`: PBR, physical light units and automatic exposure ([ADR 0002](docs/adr/0002-physical-light-and-exposure.md)), cascaded shadows, GTAO, screen-space reflections, bounced light and contact shadows ([ADR 0036](docs/adr/0036-indirect-light-from-the-screen.md)), bloom, fog, AgX, and temporal anti-aliasing with soft shadows ([ADR 0037](docs/adr/0037-temporal-anti-aliasing-soft-shadows-and-the-post-stack.md); FXAA and specular anti-aliasing from [ADR 0022](docs/adr/0022-anti-aliasing.md) remain, FXAA as a setting). It also draws the open sea, interiors lit by clustered lamps with cached shadows ([ADR 0004](docs/adr/0004-interiors-layers-and-room-probe.md)), skinned figures, lit sprites ([ADR 0011](docs/adr/0011-sprites.md)), meshes rewritten and freed at run time, and a wet band on what the sea touches ([ADR 0016](docs/adr/0016-dynamic-and-freed-meshes.md)). The sea is held out of her hull, not out of her deckhouses gone under ([ADR 0017](docs/adr/0017-sea-held-off-in-her-hull.md)). See-through glass and water are drawn back to front after the sea, water bending, tinting and blurring the scene behind it ([ADR 0028](docs/adr/0028-a-pass-for-what-is-seen-through.md)).
- `shoal_asset`: glTF, baked offline into a cache of GPU-ready meshes and BC7/BC5 textures, loaded with one read per file ([ADR 0003](docs/adr/0003-baked-asset-cache.md)).
- `shoal_audio`: a lock-free mixer with buses, 3D voices heard by two ears, and a reverb set by the room ([ADR 0176](docs/adr/0176-her-rooms-answer-and-sound-comes-by-her-doors.md)). `shoal_ui`: text, panels and menu widgets. `shoal_app`: the window, input and frame loop.

**The presentation (`game/drawing`, `game/sound`, `game/shell`, `game/client`)**
- Her hull, rooms and fittings are drawn from her data, in the Unity materials ([ADR 0009](docs/adr/0009-her-paints-from-unity-materials.md)).
- The seats are MakeHuman people with Quaternius animations, each with its own skin and face; far figures are drawn thinner and posed less often ([ADR 0012](docs/adr/0012-crowd-figures-by-size.md)). You see your own arms.
- Her sinking is drawn: the iceberg, her heel and trim, her break with her pieces apart, falling funnels, debris, spray and foam on the sea, and the water inside her (murky and see-through: her floors and the legs in it show under it) and pouring through her openings.
- Her plain rooms are furnished in her data, each piece against a wall with a body's lane before it: berths, baths, WCs in cubicles, desks with their chairs, galleys' ranges ([ADR 0134](docs/adr/0134-her-plain-rooms-furnished-in-her-data.md), [ADR 0235](docs/adr/0235-her-galleys-get-their-ranges.md)).
- The match is heard through the Unity game's MatchAudio ([ADR 0008](docs/adr/0008-match-audio.md)). The HUD, the knockout feed, the menus and the results are ported from the Unity game.

**Not yet**
- Her rooms do not all make sense yet: the room check ([ADR 0148](docs/adr/0148-her-rooms-checked-for-sense.md)) finds 229 things wrong across the fleet, 222 of them on the Titanic (doorways with no leaf, rooms missing what their names promise, the smaller ships' bare galleys).
- Crowd mode's frame p99 (17.1 ms) was just over the 16.7 ms target when last measured (2026-12-06, commit `be914bb`, see [Benchmarks](#benchmarks)).
- Godot's and Unity's columns in the benchmark table come from ADR 0001, not from runs on the same machine.

## Setting it up

Git LFS, Rust (rustup) and Python 3 first. Then, once per clone:

```sh
pwsh scripts/setup.ps1      # Windows
sh scripts/setup.sh         # Linux and macOS
```

It pulls the art from Git LFS (~220 MB), installs the pre-commit hook (`tools/hooks`), the Rust
toolchain `rust-toolchain.toml` pins, the Python tools' packages (`tools/requirements.txt`:
Pillow; the art export also needs Blender 4.5), and bakes the asset cache (`-NoBake` /
`--no-bake` to leave it to the first start).

**Linux**: CI builds and tests it on Ubuntu; it needs ALSA's and udev's headers to
build (`libasound2-dev`, `libudev-dev`). On Windows the game draws with DX12 (ADR 0001); elsewhere with the backend
`wgpu` picks (Vulkan on Linux). `WGPU_BACKEND=vulkan` and the like override it. The benchmarks
and the looks' baseline are taken on Windows.

**macOS** ([ADR 0606](docs/adr/0606-played-on-a-mac.md)): it draws with Metal (tried on an M1 only). `./play` builds
it and plays; `sh scripts/mac_app.sh` makes `dist/Last One Dry.app` to open from the Finder or keep in the Dock. The app
reads this checkout's art and asset cache, so the checkout has to stay. No CI runs on a Mac: run the tests there after a change.

**In a browser** ([ADR 0604](docs/adr/0604-played-in-a-browser.md)): `./play web` builds the game for Chrome or Edge,
serves it at `http://localhost:8390/` and opens a window on it. [docs/tools/web.md](docs/tools/web.md) says what it needs and how to host it.

## Running it

```sh
cargo run --release -p last_one_dry                         # the menu
cargo run --release -p last_one_dry -- --play               # straight into a match: Titanic, 8 seats
cargo run --release -p last_one_dry -- --play --seats 128   # Crowd mode
cargo run --release -p last_one_dry -- --bake               # bake the asset cache, no window
```

The first start bakes the asset cache (`target/asset-cache`, about 45 s on 20 threads). Every later start loads it.

The graphics quality is chosen for you: the first start times the graphics card and picks Low, Medium or High ([ADR 0560](docs/adr/0560-the-first-preset-is-the-gpus.md)). On Low, a card too weak for the window also gets a smaller 3D resolution, down to about 960x540 ([ADR 0606](docs/adr/0606-played-on-a-mac.md)). Settings → Graphics changes both.

Click to take the mouse, Esc to free it. WASD to walk (the keys that lie there: ZQSD on an AZERTY keyboard), Space to jump, left click or F to shove, right click or Shift to brace, G to grab. Tab flies a free camera, F12 quits.

On a gamepad ([ADR 0164](docs/adr/0164-a-gamepad-plays-the-whole-game.md)): the left stick walks, the right looks, A jumps, RT or X shoves, LT or RB braces, LB grabs, Start pauses. The d-pad or the left stick goes through the menus, A chooses, B goes back. The hints on screen name the buttons of the device last touched, and the stick's speed is in Settings → Controls.

A new player is given tips in their first matches, one at a time until each is done ([ADR 0165](docs/adr/0165-tips-taught-in-a-new-players-own-matches.md)); Settings → Controls puts them out, or starts them again.

Once you are out, the view goes to the best-placed seat still dry: Q / E step through the others, C flies a free camera.

## Tools for working on it

| Tool | What it does | Command |
|---|---|---|
| Playtest | The real game played by a script (buttons pressed by their words: `press Settings`, `until Watch replay`), by a bot in your seat (`--autopilot`) or by random hands (`chaos`), from a match or from the menu (`--menu`, keys and clicks). It takes screenshots and writes a JSON-lines log of the state and the events: body changes, the feed, banners, slow frames with their cause (`PROFILE=1`), the results. Script commands are listed in `game/client/src/playtest/script.rs`. | `last_one_dry --autopilot --speed 3 --drive scripts/playtests/autopilot.txt` |
| Looks | 19 deterministic shots across the fleet (`--list`), compared pixel by pixel with the accepted baseline in `looks/baseline` (tracked, in LFS); any pixel changed marks a shot. A contact sheet and diff pictures. | `python tools/looks.py`, then `--accept` |
| Check | What CI runs: `cargo fmt --check`, clippy, the tests in the `ci` profile (optimised, debug assertions and overflow checks on), the quick soak, the GLB check, the docs built with no warning, and `python tools/lint.py` (what is not Rust: ruff, typos, actionlint, shellcheck, PSScriptAnalyzer, lychee, the engine free of the game, cargo-machete). CI also runs `cargo deny check` (`deny.toml`), and Miri on `shoal_jobs` when that crate changes. | `./play check` |
| Benchmarks | Load, frame and tick times on the CPU and in the game. | `pwsh scripts/bench.ps1` |

Bugs found by playing it so far: the view stayed under the sea at your drowned body for the rest of the match (spectating is now ported); fists curled into coils; the free camera started inside your own head; a sunlit window flooded a dark room with bloom; `--ship tug` crashed asking for more seats than she takes; the first seconds of every Titanic match stalled 50–110 ms a frame uploading her hull; the menu's Replays did nothing; the credits said the game was made with Unity; the match's HUD stayed in English whatever the language; after a match the menu's ship had no hull.

## The soak

A bug finder: bots-only matches played to their end across the fleet, every tick checked for what must never happen (ADR 0020). No window, no GPU.

```sh
cargo run --profile play -p bots --example soak -- --quick                     # 5 small ships, seeds 1..4, 8 seats
cargo run --profile play -p bots --example soak                                # every ship, seeds 1..3, 8 seats
cargo run --profile play -p bots --example soak -- --ships all --seeds 1..10 --seats 8,64
cargo run --profile play -p bots --example soak -- --ships steamer --seeds 4 --seats 8 --trace 8600..8700 --trace-seats 6
```

Checked: positions and speeds finite, seats on their floors and inside her, knockouts consistent, every match over by her sinking's end + 300 s (`--max-seconds N` to cap it otherwise), no panic. Stuck bots (asking to walk, going nowhere for 20 s on a floor they grip) are reported but do not fail. Each match runs on a thread of its own and plays the same whatever `--threads` is, so a finding's repro line (`ship=… seed=… seats=… tick=… seat=…`) replays it. It writes `soak-out/report.md` and `report.json`, with the slowest ticks split into sim and bots (timed by what the match's thread ran, not what it waited: ADR 0080) and each match's memory, and exits 1 on a panic, a hard violation or a leak (memory still held once a match is dropped). Matches run heaviest first within a memory budget (`--memory-gb`, 8 by default): a 64-seat Titanic holds up to 3 GB by her end.

## Benchmarks

*Every figure here was measured on 2026-12-06 at commit `be914bb`, before temporal
anti-aliasing (ADR 0037), the FFT sea (ADR 0033) and levels of detail (ADR 0051): the GPU rows
are stale until `pwsh scripts/bench.ps1` is run again.*

ADR 0001's targets, on the Titanic with 8 seats unless a row says otherwise.

| Metric | Target | Godot | Unity | Shoal |
|---|---|---|---|---|
| Cold load (process start to match ready) | < 10 s | 95–153 s | ~170 s | **6.43 s** |
| Frame time p99 | ≤ 16.7 ms | — | 86 ms | **12.28 ms** (median 8.68 ms) |
| Sim + bots tick p99 (CPU bench) | < 8 ms | 21 ms | — | **1.23 ms** (median 0.72 ms) |
| Sim + bots tick p99 (in the game) | < 8 ms | 21 ms | — | **3.29 ms** (median 1.16 ms) |
| Crowd mode, 128 seats: frame p99 | ≤ 16.7 ms | — | — | 17.13 ms (median 10.39 ms): **not met yet** |
| Crowd mode, 128 seats: tick p99 (CPU bench) | — | — | — | 7.04 ms (median 4.55 ms) |

### CPU: match load and ticks

`cargo run --release -p bots --example benchmarks`. Each case is a match with every seat a bot, seed 1701, 120 s of match at 30 Hz. The first 5 s are left out of the tick figures; the first tick is shown on its own. The bots think on a pool of every hardware thread but two, the size the game uses. *Load* is her config, her sinking schedule, the sim and every bot's floors. It does not include the window, the GPU or the art.

| Ship | Seats | Config | Schedule | Sim & bots made | Load | First tick | Ticks | Tick median | Tick p99 | Tick max | Bots p99 | Sim p99 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| titanic | 8 | 0.10 s | 2.48 s | 0.41 s | **2.99 s** | 11.0 ms | 3450 | 0.72 ms | **1.23 ms** | 3.8 ms | 1.02 ms | 0.38 ms |
| titanic | 64 | 0.19 s | 2.47 s | 0.44 s | **3.11 s** | 20.5 ms | 3450 | 2.04 ms | **3.77 ms** | 14.9 ms | 2.91 ms | 1.04 ms |
| titanic | 128 | 0.20 s | 2.45 s | 0.49 s | **3.14 s** | 39.2 ms | 3450 | 4.55 ms | **7.04 ms** | 21.7 ms | 5.42 ms | 2.05 ms |
| steamer | 8 | 0.00 s | 0.04 s | 0.01 s | **0.06 s** | 0.5 ms | 3450 | 0.13 ms | **0.54 ms** | 13.0 ms | 0.47 ms | 0.10 ms |

Machine: 13th Gen Intel(R) Core(TM) i7-13650HX, 20 hardware threads, windows; bots on a pool of 18 threads (hardware threads - 2, as the game sizes it).

*Measured on 2026-12-06 at commit be914bb with nothing else running. The 8-seat Titanic's tick max fell from 32.2 ms to 3.8 ms when her pieces' walk graphs stopped being built by every bot on the tick she breaks (found by the soak, ADR 0020). A fork-join tick over 18 threads waits for its slowest thread, so another busy process inflates the p99 and max columns first. Before the crowd's tick was reworked (ADR 0015) the same machine gave a 128-seat p99 of 14.07 ms quiet and 27.4 ms under load.*

### The game (GPU)

`pwsh scripts/bench.ps1` runs the CPU table above and then the game itself: `last_one_dry --play --frames 3600`, at 8 and at 128 seats. The asset cache is baked first. *Cold load* is from the process's start to "match made", when the window, the GPU, her drawing, the people, the match and its bots are all ready. Frames are the match's (the game's `frames playing:` line), from a second after it was made: the frames drawn while it loads are left out. Ticks are every tick the match thread stepped. A timed run (`--frames`) stays in a window with vsync and the frame cap off, whatever the settings say. The script writes `bench-out/benchmarks.md`.

| Seats | Cold load | Frame median | Frame p99 | Frame max | Tick median | Tick p99 | Tick max |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | **6.43 s** | 8.68 ms | **12.28 ms** | 20.97 ms | 1.16 ms | **3.29 ms** | 34.01 ms |
| 128 | **6.43 s** | 10.39 ms | **17.13 ms** | 33.44 ms | 7.27 ms | **10.52 ms** | 65.97 ms |

GPU: NVIDIA GeForce RTX 5070 Laptop GPU (Dx12), at 1600×900, on the same machine as the CPU table, 2026-12-06, commit `be914bb`. Cold load had the asset cache baked (as the release ships it) and the operating system's file cache warm from earlier runs; a first start after a reboot reads the same 400 MiB from disk. The frames are recorded on several threads since ADR 0018 (the 8-seat p99 went from 15.47 ms to 12.28 ms, the crowd's from 19.97 ms to 17.13 ms). Cold load went from 5.84 s to 6.43 s over the same commits; rebuilding older commits on the same day gave 6.05–6.29 s for the old one and 6.3–6.6 s for those between, a creep of a few tenths with no one commit to blame.

## Release build

`pwsh scripts/package.ps1` builds the game (profile `dist`: release without line tables) and writes `dist/LastOneDry-<version>-windows-x64.zip`. The zip holds the executable, `assets/`, `data/`, the asset cache baked beside the executable (`last_one_dry --bake`), the licence, this README and `RUN.txt`. The game reads its files from beside its executable when an `assets` folder is there, and from this checkout otherwise (`shoal/shoal_paths`). The cache names its sources by their path from the cache, so it stays valid wherever the zip is unpacked. `-NoCache` leaves the cache out; the game then bakes it on its first start. The zip also carries `THIRD-PARTY-NOTICES.txt`, the licence of every Rust crate in the build, written by [cargo-about](https://github.com/EmbarkStudios/cargo-about) (`about.toml`, `about.hbs`; packaging needs `cargo about` installed), and DXC's licences in `licenses/dxc`. CI holds the crates to the licences `deny.toml` allows. The 0.1.0 zip is 370 MiB, 572 MiB unpacked, of which 393 MiB is the cache.

## Layout

- `shoal/`: the engine. `shoal_jobs` (work-stealing pool), `shoal_mesh` (vertex layouts, meshes and material factors as plain data), `shoal_asset` (glTF and the baked cache; its upload behind the feature `gpu`), `shoal_render`, `shoal_audio`, `shoal_ui`, `shoal_app` (window and loop), `shoal_paths` (where a shipped game's files are), `shoal_os` (threads, a clock and files, std's or a browser's).
- `game/`: the game. `sim` (the deterministic match), `bots` (the bots, side by side), `drawing` (her drawing, the people, effects, as data), `sound`, `shell` (menus, HUD, settings, words), `client` (the executable), `web` (the page it runs on in a browser).
- `data/`: ships, rules, bots and words, as JSON. `assets/`: the art and sounds (Git LFS).
- `docs/adr/`: architecture decisions, how they are kept in [docs/adr/README.md](docs/adr/README.md), listed by `python tools/adr.py list`. `scripts/`: setup, benchmarks and packaging. `tools/`: the looks, the art pipeline, the git hook. `looks/baseline`: the accepted shots.

## Licence

All rights reserved ([LICENSE](LICENSE), [ADR 0602](docs/adr/0602-all-rights-reserved.md)); what was published before under the MIT licence stays under it. The art is CC0 or made for the game, except the fonts (Playfair Display, Inter), under the SIL Open Font License 1.1 (`assets/fonts/OFL*.txt`); every source is listed in [assets/SOURCES.md](assets/SOURCES.md). The Rust crates' licences ship in a release's `THIRD-PARTY-NOTICES.txt`.
