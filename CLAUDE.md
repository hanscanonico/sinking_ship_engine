# CLAUDE.md

**Last One Dry on Shoal** — third version of the sinking-ship brawl, on an engine written here in Rust + wgpu, specialised in parallel agents. Before changing direction, read the ADR index
(`docs/adr/README.md`: one line per decision, with what superseded what) and the ADRs it
points to for the part you change; record a new decision as the ADR numbered by `python tools/adr.py next` and add its
line to the index.

Its words are in `GLOSSARY.md` (seat, dry, out, her, piece, cell, the soak, the looks): write
code, data, ADRs and commits in them, and add a word there when a change settles one.

## References (read, never edit from here)

- `../sinking_ship` — Godot game, the reference for behaviour (`core/`, `ai/`, `data/`).
- `../sinking_ship_unity` — Unity port: `Data/` (the Godot data as JSON) and `sim/Core.Tests/Golden/` (golden answers) are what `game/sim`'s rules are held to (`game/sim/tests/golden/`, run on the reference's own fleet frozen in `game/sim/tests/fixtures/reference`, ADR 0117: `data/ships` is ours to change); the bots have goldens of our own (`game/sim/tests/ours/`, ADR 0059); `Assets/Art` is the art source.

## Rules

- `game/sim` is engine-free and deterministic: no floats from hashing order, no wall clock, no thread-count-dependent results.
- Engine crates (`shoal/*`) never depend on `game/*`.
- The GPU is shared by one game played by hand and up to three scripted runs (playtests, shots,
  films; ADR 0290), and a `--replay` takes no place (ADR 0244): a run that finds the owner
  playing, or another run on, goes unseen (no window shown, no sound, no pad or cursor taken,
  low priority) and says `beside …` on its first line and in its log; a fourth ends with exit 3,
  naming the holder. A run beside another proves what happens and what is drawn, never how long
  a frame took: what is timed (frame times, `PROFILE=1`, slow frames, a bench) is run with
  `--alone`, which ends with exit 3 unless the GPU is its own. `--unseen` hides any run.
  Sub-agents work in git worktrees.
- `generate_3d` through Blender MCP spends the owner's credits: ask first.
- Every session works in a worktree of its own, the lead session included, not only its
  sub-agents: `git worktree add .claude/worktrees/NAME -b BRANCH origin/main` (or
  EnterWorktree), its edits, branches, builds and outputs all there. The main checkout stays on
  `main` and only follows origin/main (fetch, `merge --ff-only`, worktrees added and removed). A
  hook holds Claude Code to it (`tools/hooks/claude_main_checkout_guard.py`, ADR 0115).
- Once its pull request is merged, a session removes its worktree (`git worktree remove PATH`
  from the main checkout): each holds 4 to 9 GB of `target/`. `python tools/worktrees.py`
  lists them all; `prune --yes` removes those merged, clean and idle 2 h (ADR 0125).
- Comments (ADR 0124): one line at most, and only where the code cannot say it: why, a unit, a
  trap, a reference. Never one that restates a name or the code below it, never one on an
  obvious field, variant or function; good names first. Most items need none, and no item needs
  a doc comment for its own sake (no `missing_docs`). An `unsafe` block keeps its `// SAFETY:`
  line; a licence's `Copyright` notice stays whole. CI and both hooks hold every comment to one
  line, comments parted only by blank lines counted as one.

## Commands

```sh
cargo test --workspace            # everything; sim goldens included
cargo test -p sim                 # the sim only
REWRITE_OURS=1 cargo test --release -p sim --test all -- whole_matches:: walk_graph_golden:: bot_floor_way_golden::   # rewrite the bots' own goldens (ADR 0059); say why in the commit
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p last_one_dry         # the game (add `--frames N` to quit after N frames)
python tools/lint.py [NAME...]    # what is not Rust, linted (below); a linter not installed is skipped (CI: --strict)
./play [now|bot|test NAME]        # build profile `play` (release without LTO, incremental: ADR 0114) and play; target/play
./play check [--all]              # what CI runs, in its order (below): a line a step, a failed one's errors, logs in check-out/
```

CI (`.github/workflows/ci.yml`, Windows and Linux) runs `cargo fmt --all --check`, clippy as
above, `cargo test --workspace --profile ci` (optimised, debug assertions and overflow checks
on; in two jobs per system side by side, the game's crates and the rest), the quick soak
(`cargo run --profile ci -p bots --example soak -- --quick`),
`python tools/check_gltf.py`, `python tools/comment_blocks.py` (no comment over one line, ADR
0124; tables, fences, `SAFETY` and licence notices exempt), `python tools/test_looks.py` (Pillow) and
`RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`; beside it, `python tools/lint.py
--strict` (ADR 0075: ruff on `tools/`, typos, actionlint, shellcheck, PSScriptAnalyzer, the
Markdown's links, no `shoal/*` crate depending on a `game/*` one, cargo-machete), Miri on
`shoal_jobs`'s unit and pool tests (four seeds side by side) and `cargo deny check` (licences,
advisories: `deny.toml`). A lint silenced in Rust says why, as `#[expect(lint, reason = "…")]`
(`#[allow]` only where some build has nothing to silence); a word typos takes for a slip goes
in `typos.toml`. Rust is pinned in `rust-toolchain.toml` (CI
takes it from there): a newer one goes in there and in Cargo.toml's `rust-version` together,
in a change of its own that CI has passed.

Playtesting (GPU; beside the owner's game or another run it goes unseen, ADR 0290): the game played by a script or by a bot in your seat, with
screenshots and a JSON-lines log of state and events (body changes, feed, banners, slow
frames, the results). Script commands are listed at the top of `game/client/src/playtest.rs`;
examples in `scripts/playtests/`.

```sh
last_one_dry --drive scripts/playtests/walkabout.txt           # a script plays seat 0
last_one_dry --drive "move 0 -1; wait 3; shot a.png; quit"     # or commands inline
last_one_dry --autopilot --drive scripts/playtests/autopilot.txt --speed 3   # a bot plays it, 3x pace
#   --log FILE (default playtest-out/log.jsonl, `-` stdout), --quit-after S, --ship, --seed, --seats,
#   --time afternoon|dusk|night (over the settings'); `last_one_dry --help` lists every switch
last_one_dry --menu --drive scripts/playtests/flow.txt --autopilot --speed 4   # from the menu, by its buttons
```

- Press the UI by its words, not by place: `press Settings`, `press Watch replay`; `labels` logs
  every word on screen and where it would press; `until Menu 900` holds the script until the words
  show. Words match from a word's start, any case ("play" never presses "Replays").
- `fight` chases and shoves the nearest dry seat; `chaos` mashes random inputs; `outside` and
  `camera X Y Z TX TY TZ` put the free eye somewhere for shots.
- Once a script holds a key (`hold_key`), the keys drive the seat through the player's bindings;
  the real mouse's movement is then left out, so the owner's hand on it does not turn the look.
- A playtest keeps fresh settings of its own, in English (`playtest-out/settings`, wiped at each
  start; or `--settings DIR`): it never touches the player's. Matches started from its menu are
  recorded into that folder's `replays/`.
- A playtest sounds on the owner's speakers: unless the sound is what is tested, run it with
  `SHOAL_AUDIO=silent` (no sound card opened; the cues are still taken and counted in the log).
- A graphics glitch: see which buffer holds it (ADR 0136). `--view grid` (or a script's `view
  grid`, or F3 in the window) tiles them all, each named: scene, stops (light in stops from
  middle grey), depth, normals, roughness, occlusion, bent, reflections, bounce, contact,
  motion, reactive, sea_mask, local, bloom; `--view NAME` / `view NAME` one alone, `view off`
  the frame. `last_one_dry --shot a.png --view grid --outside` needs no match.
- `PROFILE=1` adds the cause of any frame over 40 ms (and the sinking view's parts over 20 ms).
- Filming (ADR 0121): `--record DIR` gives every frame the same length of the run's own clock
  and steps the match to it, so the frames play back smooth; the script's `rec NAME` / `rec
  off` save them (`DIR/NAME/`), `glide S X Y Z TX TY TZ`, `track SEAT`, `pace X`, `hud off`
  and `fov DEG` shoot them; `put SEAT X Y Z` stages a seat. A replay films too (`--replay F --at
  T --record DIR`; time its script by `wait`, slow motion by `--fps 75`). `python
  tools/trailer.py scripts/trailers/NAME.json` cuts a trailer from the shots (Pillow, ffmpeg
  from imageio-ffmpeg); the shots' scripts are beside it (`epic/shoot.sh` films the trailer's).
- Read the log with `python tools/log.py [--log FILE]`: a summary (kinds, banners, body, results,
  slow frames, problems); `--kind feed,banner --seat N --from 1:30 --to 2:00 --grep TEXT` list
  records, `--fields a,b`, `--json`, `--limit N` (50; `--last` the latest).
- A state record holds `ev`, the exposure its frame was metered to (EV100; `--kind state
  --fields ev,feet`): about 15 on a sunlit deck, 6 to 8 in her rooms by day, 0 at night. Its
  `buttons` are what the seat is given: shove 1, brace 2, jump 4, grab 8. Its `camera`
  is where the frame was drawn from, in world metres (`every 0.01` writes one each tick).

The look held to a baseline (GPU): 19 fixed shots across the fleet (`--list`) compared pixel
by pixel with the accepted ones in `looks/baseline` (tracked, in LFS). They are deterministic,
so a single pixel off by more than the tolerance marks a shot. Run it before and after any
change to what is drawn; look at `looks-out/sheet.png` and `looks-out/diff/`, and commit the
accepted shots with the change they show. A changed shot gets a line (pixels off, their box,
max delta, regions) and a close-up, `looks-out/close/NAME.png`: baseline | new | diff, at most
1200 px wide; look at that first, not the full frames.

```sh
python tools/looks.py              # take, compare: ends on "looks: SAME" or "looks: CHANGED n of m" (a shot waits while the GPU has no place left)
python tools/looks.py --compare-only   # the shots kept in looks-out/now compared again (CPU, no game)
python tools/looks.py --accept     # the shots just taken become the baseline (looks/baseline)
```

The people close up (GPU; ADR 0163): every seat's face, body, back, hands and wet clothes, to
compare before and after a change to them:

```sh
cargo run --profile play -p last_one_dry --example portraits -- OUT_DIR [only=close_day,hands] [seats=0,1]
```

A bug the owner saw in a match: their replays are in `%APPDATA%/LastOneDry/replays` (newest
last by name). Check it on the CPU first, then open it at the moment on the GPU, paused:

```sh
cargo run --release -p bots --example replay_check -- FILE.replay --seat 0   # every tick checked, the seat traced
cargo run --release -p bots --example replay_check -- FILE.replay --dump-at 01:01.5 [--seat 0]   # the match then as JSON on stdout: pose, her pieces, seats, bots' intents, with --seat the props near it (A..B --every K, tick:N)
last_one_dry --replay FILE.replay --at 01:01.5 --seat 0 --drive "wait 2; key space; wait 0.5; key space; shot a.png; quit"
```

A bug the owner filed from inside the game (F8, ADR 0205): each is a folder in
`%APPDATA%/LastOneDry/reports` (newest last by name), with `report.md` (their words, where the
game stood, and the `replay_check` and `--replay --at` lines for its moment), `shot.png` (the
frame they saw), `match.replay` (the match up to then) and `log.txt`. Read the report and look
at the shot first, then start from its replay as above.

A `--replay` script runs by the wall clock from the moment the replay is shown. In Git Bash,
write paths inside `--drive "…"` as `C:/…`: they are not converted there.

The owner sees things blink (GPU, ADR 0145): `tools/flicker.py` films the replay in 30 s
chunks and lists every blink, meaning a block that leaves what the frames on either side agree
on for 1 to 3 frames. Each comes with its time, kind, share, box, the seat's state, a
close-up (`flicker-out/close/`) and a repro line. Each blink is said to be a patch, edges
shimmering, or the eye: a bot's facing zigzagging flips a replay's whole picture. It ends on "flicker: NONE" or
"flicker: N episodes". Copy `flicker-out/report.json` aside before a fix and hold the run after it to that
copy with `--against`. A replay made on older data needs `--exe` from a worktree built at its
commit.

```sh
python tools/flicker.py [FILE.replay] [--seat 0 --from 0:30 --to 1:30 --time night]   # the newest replay by default
python tools/flicker.py --buffers          # each light blink filmed again under `view grid`: the buffers blinking at its frames
python tools/flicker.py --against before.json   # each kind's seconds blinking before and now, gone, new
python tools/flicker.py --frames DIR --start 0:14   # frames already filmed (CPU)
```

Her water inside (CPU; ADR 0159): `cargo run --release -p last_one_dry --example flood_map --
[SHIP [X Y Z [FROM TO EVERY]]]` runs the drawn field round an eye at X Y Z, says how far each
deck's water lies from the sim's, and draws it from above into `flood-out/`.

Her sound (CPU, no sound card; ADR 0176): a match of bots as one seat hears it, written to a WAV,
its levels and rooms printed each 5 s, its captions (ADR 0187) tallied at the end:

```sh
cargo run --profile play -p last_one_dry --example listen -- listen-out/a.wav --ship=titanic --seed=5 seat=2 from=0 to=120 [night] [mono]
```

Her engine, pours, fires, steam, glass, gulls, thump, breaths and the score's layers are files made
by `python tools/make_sounds.py` (numpy; ADR 0178, 0180, 0182, 0188): change them there. Levels are in
`assets/audio/soundkit.json`, read at run time.

The soak (CPU, no window): bots-only matches played to their end, every tick checked
(positions finite, seats on their floors, knockouts consistent, matches ending, no panic;
stuck bots, eyes in her solids and bodies thrown, moved 20 cm in a tick by no speed of their
own (ADR 0278), reported softly). Run it after changing the sim or the bots; a finding's repro line
replays with `--ships S --seeds N --seats K`, and `--trace FROM..TO --trace-seats a,b` follows
it tick by tick (each seat's goal and next leg, her cargo, the bonuses aboard). ADR 0020. A change to the bots is
judged over 960 matches (`--ships barque,ferry,steamer,trawler,tug --seeds 1..192 --seats 8
--no-replay`, ~8 min) by distinct bots stuck and by each match's `events` in `report.json`
(shoves landed, bonuses taken, seats out): fewer matches say little (ADR 0228). Her shapes are built ahead of each match, as the game builds them
(`--cold`: by their first readers, on their ticks; ADR 0084). Each match is replayed from its
log, cold, to the same digest (`--no-replay` skips it), and the quick set's digests are held to `game/bots/soak_baseline.txt`: it ends on
"soak digests: SAME" or "CHANGED n of m" (exit 1); `--accept` takes the new ones, for a change
to the bots or the sim that should move them, said so in its commit (ADR 0059).

```sh
cargo run --release -p bots --example soak -- --quick      # ~15 s; writes soak-out/report.md, exits 1 on a hard finding or a changed digest
cargo run --release -p bots --example soak -- --ships all --seeds 1..10 --seats 8,64   # the full sweep (over an hour; --memory-gb N, default 8)
```

Her contacts as a player feels them (CPU, ~1 min for the fleet; ADR 0264, 0296): on her level
and dry, her sinking put off, seats stood on a 1.5 m grid over her floors, her rooms under the
waterline too, and walked 2 s each of 16 ways into whatever holds them; a walk is a finding
when it snags (stopped where a wall owes a slide; under a low deck, by the crawl's speed),
buzzes (walks and gets nowhere), hops off a level floor, ends a tick sunk 10 cm in her, or is
thrown (moved 20 cm in a tick by no speed of its own). Run it before and after changing how a body
meets her (movement, surfaces, railings, props) or her layout, and compare the counts: the
fleet is not clean (`thrown` among her cargo and under a deck's edge over a stair), so CI does
not run it. It ends on "contacts: CLEAN" or "contacts: N findings" (exit 1).

```sh
cargo run --release -p bots --example contacts                 # the fleet; contacts-out/report.md, each finding with its --trace line
cargo run --release -p bots --example contacts -- titanic --room saloon --fine   # one ship, some rooms; --fine as when a seat falls fast (ADR 0110), --reference without our rules
cargo run --release -p bots --example contacts -- titanic --trace 26.2188 0.0 -2.9375 0   # one walk tick by tick: what it presses on, what stands near its end
```

Her rooms checked for sense (CPU, ~2 s for the fleet; ADR 0148): each room as the game draws
it, held to named rules: a way in that leads out, a door hung in a cabin, bathroom, lavatory
or dormitory, doorways left passable, pieces apart and their fronts clear, each piece in a room
of its use, WCs not side by side, a seat at every desk and table, and what the room's name
promises (a lavatory's WC, a cabin's berth). Run it after changing her data, the furnisher or
a family that dresses rooms. It ends on "rooms: CLEAN" or "rooms: N findings in M rooms" (exit
1); the fleet is not clean yet, so CI does not run it, but a test holds each ship's findings by
rule to the counts written in `game/drawing/tests/room_check.rs` (`STILL_WRONG`, ADR 0236): a
room put right lowers its count there, one made worse fails.

```sh
cargo run --release -p drawing --example rooms                  # the fleet; rooms-out/report.md and findings.json
cargo run --release -p drawing --example rooms -- titanic --rule no_door,missing --room lavatory --limit 50
cargo run --release -p drawing --example rooms -- titanic --show --room "#1793"   # what a room holds, as the rules read it (--rules lists them)
```

Her wares (CPU; ADR 0280): the barrels, sacks, luggage and deck chairs about her decks are
loose props of her data, laid by `cargo run --release -p drawing --example wares -- --write`.
Run it after changing her layout or `deck_life`: a test holds her data to what it lays.

`cargo` lives in `~/.cargo/bin`: in a fresh Bash, `export PATH="$HOME/.cargo/bin:$PATH"`.
Once per clone, `pwsh scripts/setup.ps1` (or `sh scripts/setup.sh` on Linux): Git LFS's art,
the pre-commit hook (`tools/hooks/install.sh`: staged Rust files held to rustfmt and staged
.rs and .wgsl files to the comment check, as CI holds them), the pinned toolchain with rust-analyzer (for Claude Code's
`rust-analyzer-lsp` plugin, enabled in `.claude/settings.json`: an LSP tool and diagnostics
after each edit), Pillow (`tools/requirements.txt`) and the
asset cache's bake. In Claude Code, `.claude/settings.json` runs `tools/hooks/claude_after_edit.py`
after each Edit or Write, and after each shell command on the .rs and .wgsl files it changed
(ADR 0119): a .rs file put through rustfmt in place, and a comment over one line (ADR 0124)
reported back at once. Before each shell command, Edit or Write
it runs `tools/hooks/claude_main_checkout_guard.py`: in the main checkout it refuses a file
written, a branch made or switched to, a commit, rebase or cherry-pick (ADR 0115; a command
holding `MAIN_CHECKOUT_OK=1` passes, for what the owner asked to have done there).

## Working with sub-agents

- Before porting any sim file read `docs/porting.md`. Data is in `data/`, the goldens and fixtures in `game/sim/tests/`.
- Each agent works on its own branch in a worktree, keeps `cargo test` and clippy green for its crate, and leaves the merge to the lead session.
- Change code with Edit or Write: rust-analyzer's diagnostics come back after them, and a worktree-isolated agent's script that writes a file (`python - <<EOF`, `cat >>`) is refused as unverifiable.
