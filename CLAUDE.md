# CLAUDE.md

**Last One Dry on Shoal** — third version of the sinking-ship brawl, on an engine written here in Rust + wgpu, specialised in parallel agents. Before changing direction, find the
decisions on the part you change: `python tools/adr.py find WORD...` prints the summary
of every ADR holding every word, with what revised it; then read those ADRs. Record a new
decision as the ADR numbered by `python tools/adr.py next`, with its `Status:` and `Summary:`
lines (`docs/adr/README.md`): there is no index to add it to (ADR 0364).

Its words are in `GLOSSARY.md` (seat, dry, out, her, piece, cell, the soak, the looks): write
code, data, ADRs and commits in them, and add a word there when a change settles one.

## References (read, never edit from here)

- `../sinking_ship` — Godot game, the reference for behaviour (`core/`, `ai/`, `data/`).
- `../sinking_ship_unity` — Unity port: `Data/` (the Godot data as JSON) and `sim/Core.Tests/Golden/` (golden answers) are what `game/sim`'s rules are held to (`game/sim/tests/golden/`, run on the reference's own fleet frozen in `game/sim/tests/fixtures/reference`, ADR 0117: `data/ships` is ours to change); the bots have goldens of our own (`game/sim/tests/ours/`, ADR 0059); `Assets/Art` is the art source.

## Rules

- `game/sim` is engine-free and deterministic: no floats from hashing order, no wall clock, no thread-count-dependent results.
- Engine crates (`shoal/*`) never depend on `game/*`.
- What a match runs asks `shoal_os` for threads, files and the time, never std: a browser has none
  of std's (ADR 0604).
- The GPU is shared by one game played by hand and up to three scripted runs (playtests, shots,
  films; ADR 0290), and a `--replay` takes no place (ADR 0244): a run that finds the owner
  playing, or another run on, goes unseen (no window shown, no sound, no pad or cursor taken,
  low priority while the owner plays, ADR 0349) and says `beside …` on its first line and in its log; a fourth, or one
  there is no memory for (6.5 GB on the Titanic, 3.5 on another ship, and 3 to spare, ADR 0346), ends with exit 3,
  saying why (`--wait S` looks again for S seconds first, ADR 0313). A run beside another proves what happens and what is drawn, never how long
  a frame took: what is timed (frame times, `PROFILE=1`, slow frames, a bench) is run with
  `--alone`, which ends with exit 3 unless the GPU is its own. `--unseen` hides any run.
  Sub-agents work in git worktrees.
- `generate_3d` through Blender MCP spends the owner's credits: ask first.
- Every session works in a worktree of its own, the lead session included, not only its
  sub-agents: `git worktree add .claude/worktrees/NAME -b BRANCH origin/main` (or
  EnterWorktree), its edits, branches, builds and outputs all there. The main checkout stays on
  `main` and only follows origin/main (fetch, `merge --ff-only`, worktrees added and removed). A
  hook holds Claude Code to it (`tools/hooks/claude_main_checkout_guard.py`, ADR 0115).
- Change Rust and WGSL with Edit (Write for a new file): rust-analyzer's diagnostics come back
  after it, and an old text not found fails before anything is written. A hook refuses an
  inline script or a redirect writing a `.rs` or `.wgsl` file
  (`tools/hooks/claude_scripted_edit_guard.py`, ADR 0303; `SCRIPTED_EDIT_OK=1` for one change
  over many files, such as a rename).
- Before a pull request, ask your diff the ten questions of `REVIEW.md`, and when reviewing one:
  the faults that kept coming back, which no tool finds (ADR 0582).
- Merge with `gh pr checks N --watch && gh pr merge N --merge`, in the background. A hook refuses a
  merge whose checks have not all passed, or whose description leaves out the contacts or looks it
  owes (the result, or "not run, because …"), and a `git reset --soft origin/main`: squash onto
  `$(git merge-base HEAD origin/main)` (`tools/hooks/claude_merge_guard.py`, ADR 0582;
  `MERGE_OK=1` for what the owner asked for).
- Once its pull request is merged, a session removes its worktree (`python tools/worktrees.py
  remove NAME` from the main checkout; `git worktree remove` fails on a file rust-analyzer
  holds): each holds 4 to 9 GB of `target/`. `python tools/worktrees.py` lists them all;
  `prune --yes` removes those merged, clean and idle 2 h, but leaves one holding films or other
  outputs over 200 MB (ADR 0125). In one kept for days, `cargo clean --profile dev --workspace`
  frees the old dev builds (30 GB once); without `--workspace` it stops at a held file.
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
cargo test --profile play -p sim  # optimised, as soaks and checks run: never --release, see below
REWRITE_OURS=1 cargo test --profile play -p sim --test all -- whole_matches:: walk_graph_golden:: bot_floor_way_golden::   # rewrite the bots' own goldens (ADR 0059); say why in the commit
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p last_one_dry --no-default-features --all-targets -- -D warnings   # the player's build, without `dev`: CI runs it too
cargo run -p last_one_dry         # the game (add `--frames N` to quit after N frames)
python tools/lint.py [NAME...]    # what is not Rust, linted (below); a linter not installed is skipped (CI: --strict)
./play [now|bot|test NAME]        # build profile `play` (release without LTO, incremental: ADR 0114) and play; target/play
./play web                        # the game in a browser, at localhost:8390 (ADR 0604)
./play check [--all]              # what CI runs, in its order (below): a line a step, a failed one's errors, logs in check-out/
```

Test, soak and check with `--profile play` (`target/play/`), not `--release`: the same answers
from the same optimisation, without the shipped build's one-unit LTO link (a change to the sim
rebuilds its tests in seconds, not minutes; ADR 0114, 0310). `--release` is for benchmarks:
`looks.py` and `flicker.py` build `play` themselves (ADR 0360). A CI run takes about ten minutes, as
long as a foreground command may: wait for it with `gh pr checks N --watch` in the background.
Shell commands sent in one message run one after another: slow checks that leave the processor
room (looks beside clippy or lint) go in one command, `(a > a.log 2>&1) & (b > b.log 2>&1) & wait`.
One at a time stay a soak or a batch of matches (each fills every core), what is timed, and two
`cargo` commands of one profile in one worktree (the second waits for the first's lock).

CI (`.github/workflows/ci.yml`, Windows and Linux) runs `cargo fmt --all --check`, clippy as
above, `cargo test --workspace --profile ci` (optimised, debug assertions and overflow checks
on; in four jobs side by side on Linux, five on Windows), the quick soak
(`cargo run --profile ci -p bots --example soak -- --quick`),
`python tools/check_gltf.py`, `python tools/comment_blocks.py` (no comment over one line, ADR
0124; tables, fences, `SAFETY` and licence notices exempt), `python tools/test_looks.py` (Pillow) and
`RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps`; beside it, `python tools/lint.py
--strict` (ADR 0075: ruff on `tools/`, typos, actionlint, shellcheck, PSScriptAnalyzer, the
Markdown's links, no `shoal/*` crate depending on a `game/*` one, cargo-machete,
`tools/feature_sets.py`: a library has the same features whichever crates are built, ADR 0380,
`tools/module_circles.py`: no modules of a crate need each other in a circle, ADR 0580) and
`cargo deny check` (licences, advisories: `deny.toml`). Miri on `shoal_jobs`'s unit and pool tests
(four seeds side by side) is a workflow of its own, run when that crate changes (ADR 0345). A lint
silenced in Rust says why, as `#[expect(lint, reason = "…")]`
(`#[allow]` only where some build has nothing to silence); a word typos takes for a slip goes
in `typos.toml`. Rust is pinned in `rust-toolchain.toml` (CI
takes it from there): a newer one goes in there and in Cargo.toml's `rust-version` together,
in a change of its own that CI has passed.

## Tools: read the page before running one

- Playing the game by a script or a bot, shots, films, buffers, reading its log, looking at
  pictures side by side, cropped or enlarged (`python tools/sheet.py`): `docs/tools/playtest.md`.
  Run it with `SHOAL_AUDIO=silent` unless sound is tested; read a shot only once its `shot` line
  says it was written.
- A change to what is drawn: `docs/tools/looks.md` (the 25 shots held to `looks/baseline`,
  before and after; the people close up).
- A bug the owner saw, filed (F8) or saw blink: `docs/tools/replays.md` (`replay_check`,
  `--replay --at`, their reports, `tools/flicker.py`).
- A change to the sim or the bots: `docs/tools/soak.md` (the quick soak and its digests; bots
  judged over 960 matches).
- A change to how a body meets her, her layout, her rooms, her wares, her openings or her water
  inside: `docs/tools/her-checks.md` (contacts, rooms, wares, bursts, flood_map).
- A change to her sound or the score: `docs/tools/sound.md` (`listen`, `tools/make_score.py`,
  `tools/make_foley.py`).
- The game in a browser, or a change to `shoal_os`, a thread, a file read, the window, the sound
  card or a shader's syntax: `docs/tools/web.md` (`python tools/web.py`, its `check` as CI runs it).
- A change to the intro film (a shot, its people, light, water or sound): `docs/tools/film.md`.

`cargo` lives in `~/.cargo/bin`: in a fresh Bash, `export PATH="$HOME/.cargo/bin:$PATH"`.
Once per clone, `pwsh scripts/setup.ps1` (or `sh scripts/setup.sh` on Linux and macOS): Git LFS's art,
the pre-commit hook (`tools/hooks/install.sh`: staged Rust files held to rustfmt and staged
.rs and .wgsl files to the comment check, as CI holds them), the pinned toolchain with rust-analyzer (for Claude Code's
`rust-analyzer-lsp` plugin, enabled in `.claude/settings.json`: an LSP tool and diagnostics
after each edit), Pillow and numpy (`tools/requirements.txt`) and the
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
