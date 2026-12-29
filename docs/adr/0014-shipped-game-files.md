# 0014 — A shipped game finds its files beside its executable

Status: accepted (2026-12-06); revised by 0605

Summary: A shipped game finds its files beside its executable

Changes: revises 0003 (cache sources named by their path from the cache)

## Context

ADR 0001 asks for a GitHub Release with a Windows build. Every file the game read at run
time was found from `env!("CARGO_MANIFEST_DIR")`: `data/` (`bots::data_root`), the models,
textures, figures, sounds and fonts under `assets/`, the credits' register, and the baked
cache `target/asset-cache`. Those are paths into the checkout the executable was built in,
and they do not exist on another machine.

The baked cache (ADR 0003) also named each model file, and each picture's stamp, by a hash
of the source's whole path. A cache baked in one folder was therefore stale in any other, so
a zip could not ship one.

## Decision

1. **`shoal_paths`**, an engine crate with no dependencies, says where a file is.
   `find(rel, source)` gives `rel` beside the executable when it is there, and else `source`,
   the checkout's path. `made(rel, source)` is for what the game writes, such as its cache.
   It gives `rel` beside the executable of a *shipped* game (one with an `assets` folder
   beside it) even when `rel` is not there yet. Every run-time path goes through one of the
   two: `bots::data_root`, `shoal_ui::fonts_dir`, `shoal_asset::bake::default_cache_dir`,
   and the client's `asset_path` (models, textures, figures, audio, sprites, `SOURCES.md`).
   Tests and examples still read the checkout. Their executables have no `assets` beside them.
2. **A shipped game keeps the checkout's layout under its folder**: `assets/`, `data/` and
   `asset-cache/` beside `last_one_dry.exe`.
3. **The cache names a source by its path from the cache's folder**, `/`-separated and folded
   without asking the file system. That is `../assets/models/deck.glb` in a shipped game. It
   falls back to the whole path where no relative path leads there (another drive). A cache
   moved together with its sources still loads without a bake
   (`tests/cache.rs: a_cache_moved_with_its_sources_still_loads`). Texture files were
   already named by their content.
4. **`last_one_dry --bake`** loads everything the game reads from the cache and bakes what
   is missing, with no window or GPU. `scripts/package.ps1` runs it on the staged copy, so
   the zip ships the cache the game will read and nothing stale.
5. A picture's stamp that cannot be written (a read-only folder) is skipped. It only spares
   the next read.

## Consequences

- The first build after this change rebakes a checkout's cache once, because the names
  moved. Nothing prunes the old files (ADR 0003).
- Unpacking a zip gives files new mtimes. The cache then checks each source by its
  content hash instead (ADR 0003). The stamps are not rewritten, so every start hashes the
  sources again, but nothing is baked. Measured with `--bake` on a busy machine: 0.89 s to
  load the whole cache unpacked by `Expand-Archive`, against 0.93 s in the staged folder.
  A bake from nothing takes 43–46 s.
- The 0.1.0 zip is 370 MiB: a 24 MiB executable (profile `dist`, without line tables),
  160 MiB of `assets/`, 6 MiB of `data/` and a 393 MiB cache (147 files), 572 MiB unpacked.
- A release is built locally with `scripts/package.ps1`. No CI builds it, because no
  Windows GPU runner is available.
