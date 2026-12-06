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

Playtesting (GPU, one at a time): the game played by a script or by a bot in your seat, with
screenshots and a JSON-lines log of state and events (body changes, feed, banners, slow
frames, the results). Script commands are listed at the top of `game/client/src/playtest.rs`;
examples in `scripts/playtests/`.

```sh
last_one_dry --drive scripts/playtests/walkabout.txt           # a script plays seat 0
last_one_dry --drive "move 0 -1; wait 3; shot a.png; quit"     # or commands inline
last_one_dry --autopilot --drive scripts/playtests/autopilot.txt --speed 3   # a bot plays it, 3x pace
#   --log FILE (default playtest-out/log.jsonl, `-` stdout), --quit-after S, --ship, --seed, --seats
```

The look held to a baseline (GPU): 16 fixed shots across the fleet compared pixel by pixel
with the last accepted ones (they are deterministic: an unchanged build gives 0.00%). Run it
before and after any change to what is drawn; look at `looks-out/sheet.png` and `looks-out/diff/`.

```sh
python tools/looks.py              # take, compare: ends on "looks: SAME" or "looks: CHANGED n of m"
python tools/looks.py --accept     # the shots just taken become the baseline (looks-out/baseline)
```

`cargo` lives in `~/.cargo/bin`: in a fresh Bash, `export PATH="$HOME/.cargo/bin:$PATH"`.

## Working with sub-agents

- Before porting any sim file read `docs/porting.md`. Data is in `data/`, the goldens and fixtures in `game/sim/tests/`.
- Each agent works on its own branch in a worktree, keeps `cargo test` and clippy green for its crate, and leaves the merge to the lead session.
