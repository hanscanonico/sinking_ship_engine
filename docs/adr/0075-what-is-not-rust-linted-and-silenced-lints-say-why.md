# 0075 — What is not Rust is linted, and a silenced lint says why

Status: accepted (2026-12-10), extended by 0380

Summary: What is not Rust linted by one script (`tools/lint.py`: ruff, typos, actionlint, shellcheck, PSScriptAnalyzer, lychee, the layers, cargo-machete); a silenced lint says why (`#[expect(…, reason)]`); the docs build with no warning

## Context

Rust here was held to rustfmt, clippy at `-D warnings` with the workspace's lints, the sim's
banned methods and types, cargo-deny and Miri. What is not Rust was held to nothing: the 14
Python tools CI and the pre-commit hook run, the workflow itself, the sh and PowerShell scripts,
the spelling, and the links between the ADRs. Two rules were only written down: that no engine
crate depends on a game crate (CLAUDE.md), and that a crate lists only the dependencies it uses.
And a lint could be silenced with a bare `#[allow]`, which says nothing and stays when what it
silenced is gone.

About 120 further clippy lints were tried across the workspace and their warnings counted. Most
cost hundreds to thousands of warnings for little (the `cast_*` family, `indexing_slicing`,
`unwrap_used`); a few cost nothing or a handful.

## Decision

1. **One script lints what is not Rust**: `python tools/lint.py [--strict] [NAME...]`, a line a
   linter. CI runs it with `--strict` in a job of its own (`lint`); `./play check` runs it too.
   A linter whose program is not installed is skipped, or fails with `--strict`.

   | Name | Holds | By |
   |---|---|---|
   | `ruff` | `tools/*.py`: lint and format (`ruff.toml`, line 100, Blender's Python as target) | ruff |
   | `typos` | spelling in code, comments and docs (`typos.toml`: our own words, the folders of numbers left out) | typos |
   | `actions` | `.github/workflows` | actionlint |
   | `shell` | the sh scripts | shellcheck |
   | `pwsh` | the PowerShell scripts (`PSScriptAnalyzerSettings.psd1`) | PSScriptAnalyzer |
   | `links` | the Markdown's links to files here | lychee, offline |
   | `layers` | no `shoal/*` crate depends on a `game/*` one | `cargo metadata`, read here |
   | `unused` | no dependency a crate does not use | cargo-machete |

   The versions pip has are pinned in `tools/requirements-lint.txt`.
2. **The docs build with no warning** (`RUSTDOCFLAGS="-D warnings" cargo doc --workspace
   --no-deps`), in CI beside clippy.
3. **A silenced lint says why** (`clippy::allow_attributes_without_reason`), and as
   `#[expect(lint, reason = "…")]` wherever the lint fires in every build, so one that silences
   nothing any more is a warning. `#[allow(…, reason)]` stays only where some build has nothing
   to silence (the tests' shared modules, of which each test takes a part).
4. **More clippy lints in the workspace's table** (Cargo.toml): one unsafe operation a block
   (`multiple_unsafe_ops_per_block`), `mem_forget`, `iter_over_hash_type` outside the sim too,
   `redundant_clone`, `semicolon_if_nothing_returned`, `manual_assert`, and those that cost
   nothing today.

## Left out

- `needless_collect`: three of its four warnings were threads spawned into a `Vec` and then
  joined, which it would have spawn and join one by one.
- `unused_self`: its four warnings were methods kept as methods for their callers.
- zizmor on the workflow: it wants every action pinned to a commit, a change of its own.
- `ruff`'s `UP031`, `B905`, `RUF005`, `RUF007`: the tools' `%` formatting and plain `zip` stay.

## Consequences

- Switching to `#[expect]` found twelve silencings that silenced nothing; they are gone.
- `shoal_app` listed `pollster` and did not use it; it is gone.
- A new word a dictionary takes for a slip (`lod`, `fiddley`) goes in `typos.toml`.
- The Python tools were reformatted once by ruff: a branch that edits them takes its own side
  of a conflict and runs `ruff format tools`.
