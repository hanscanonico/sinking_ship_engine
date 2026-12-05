# ADR 0003 — Baked asset cache

Date: 2026-12-05 · Status: accepted (verified on the RTX 5070: BC7/BC5 frames match the source at 60 dB PSNR)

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
5. **Figures**: meshes and materials bake like models; skins and animation clips are left for
   extension chunks (`EXT_SKIN`, `EXT_ANIMATIONS`) in the model file.

## Consequences

- All 30 models and figures: bake 17 s once (20 threads), then 30 ms to load from the cache
  (CPU side), 209 MiB on disk against 99 MiB of sources (BC7 is 1 byte per texel, JPEG less).
- The cache is a build product; nothing prunes texture files no model references any more.
