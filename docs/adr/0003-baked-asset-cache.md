# ADR 0003 — Baked asset cache

Status: accepted (2026-12-05; verified on the RTX 5070: BC7/BC5 frames match the source at 60 dB PSNR); revised by 0014, 0064

Summary: Baked asset cache

## Context

Loading glTF directly (`shoal_asset::load_gltf`) decodes every PNG/JPG and leaves mip chains to
the renderer: furniture.glb took ~0.45 s to load and ~1.2 s to upload, and all 30 models and
figures take 12.9 s to load before any mips. The cold-load target (ADR 0001) is under 10 s for
a whole match.

## Decision

1. **Bake offline, load with one read per file.** `cargo run --release -p shoal_asset --bin bake
   -- assets` writes `target/asset-cache/` (git-ignored): one model file per glTF (vertex/index
   arrays in the `shoal_render::Vertex` layout, materials, part and root names, bounds) and one
   texture file per distinct (role, source images), shared by every model that uses it.
   *Note (0064): the layouts now live in `shoal_mesh`, and the model header hashes them.*
2. **Textures are GPU-ready**: full mip chains made at bake time (sRGB-correct for colour,
   renormalised for normals) and block-compressed — BC7 for base colour and ORM, BC5 for normal
   XY — so upload is a copy and VRAM drops 4x. The shader rebuilds normal Z from XY. Encoding
   uses `block_compression` (pure-Rust port of Intel's ISPC compressor, no C toolchain);
   decoding (tests, GPUs without BC) is ours. `--rgba8` bakes uncompressed mips instead.
3. **Invalidation by content.** Each model file stamps every source (relative path, size, mtime,
   content hash). Loading checks size and mtime and rehashes only when they differ; a changed
   source makes the model stale and `load_or_bake` rebakes it. Texture files are named by the
   hash of their sources and the bake recipe, so an unchanged texture is never redone.
4. **Parallel on the CPU, single-threaded on the GPU.** Baking and loading use every core
   (`std::thread::scope`); upload stays on the render thread.
   *Note (0064): on one `shoal_jobs` pool since; upload behind `shoal_asset`'s feature `gpu`.*
5. **Figures**: meshes and materials bake like models, and any glTF with a skin also carries
   its figure in extension chunks of the model file, each with its own version: `SKIN` (the
   skeleton, and every skinned part in the `shoal_render::SkinnedVertex` layout), `ANIM` (every
   clip's keys exactly as glTF stores them) and `MRPH` (morph target deltas, sparse: only the
   vertices a target moves). `bake::load_figures` gives back the `Figure` that `load_figure`
   reads, bit for bit, with BC textures shared with the models (`FigureLibrary::upload`).
   Clips are not resampled: the exporter already samples every moving channel at 30 Hz and
   writes a still one as two keys, so resampling would only grow them.
6. **The art's run-time hooks** travel with the materials (model file version 2): a material
   the exporter marks `extras.tint` is tinted at run time by `FigureLook.Tint(slot)` with its
   own name as the slot, and the skin slot lists the skin sets it may be swapped to
   (`MaterialLook`). The model file and the texture file have separate versions, so a model
   format change does not rebake any texture.

## Consequences

- All 30 models and figures: bake 17 s once (20 threads), then 30 ms to load from the cache
  (CPU side), 209 MiB on disk against 99 MiB of sources (BC7 is 1 byte per texel, JPEG less).
- Figures: the 7 load as animated figures in 25-35 ms together (10-24 ms each alone) against
  0.17-0.5 s each through `load_figure` (plus its CPU mips at upload). Their skinned parts
  are stored beside the static ones, which adds 47 MiB to the cache (256 MiB in all).
- The cache is a build product; nothing prunes texture files no model references any more.
