# 0064 — The asset cache apart from the renderer

Status: accepted (2026-12-09)

Summary: The asset cache apart from the renderer: `shoal_mesh`, upload behind a feature, the layouts in the header

Changes: revises 0003 (vertex types from `shoal_mesh`, threads from `shoal_jobs`)

## Context

`shoal_asset` depended on all of `shoal_render`, and so on wgpu, for three things: the
`Vertex` and `SkinnedVertex` layouts its files hold, `MaterialDesc` for a material's glTF
factors, and the upload of what it loads. Baking or reading the cache built the renderer. The
model file's header did not record the vertex layout: a changed layout read old files as the
new one unless someone bumped `MODEL_VERSION` by hand. And its parallel map spawned its own
threads on `std::thread::scope` at every call, beside Shoal's job pool.

## Decision

1. **`shoal_mesh`, plain data with no GPU**: `Vertex`, `SkinnedVertex` (each with its
   `ATTRIBUTES`: location, format, offset), `MeshData` and `MaterialFactors` (a glTF
   material's factors and UV transform). `shoal_render` re-exports them, so code naming
   `shoal_render::Vertex` is unchanged; their wgpu layouts are the trait `VertexLayout`,
   tested to match `ATTRIBUTES`, and `MaterialDesc: From<MaterialFactors>`.
2. **The cache keeps `MaterialFactors`**, not `MaterialDesc`, which is the renderer's whole
   material (handles, livery, shading). The texture handles were always filled in at upload.
3. **The upload is `shoal_asset`'s feature `gpu`** (`src/gpu.rs`): `GpuModel`, `GpuFigure`,
   `upload_texture`, `AssetLibrary::upload`, `FigureLibrary::upload`, at their old paths. Not
   in `shoal_render`: they read the cache's own types, and the renderer would then build the
   baker (gltf, image, the BC encoders). Without the feature, `shoal_asset` has no wgpu.
4. **The model header's reserved `u64` (byte 40) holds a hash of both vertex layouts** (their
   sizes and attributes). A file made with others is stale and rebakes; `MODEL_VERSION` is
   left for changes to the file's own layout.
5. **Loads and bakes map on one `shoal_jobs::JobPool`**, made at the first and parked
   between, item by item as before (`par_map` with a grain of 1).

## Consequences

- A bake's files are byte for byte what they were but for the header's 8 bytes at 40; a
  cache baked before this rebakes once.
- The client turns on `shoal_asset/gpu`; a CPU tool reading the cache does not need to.
- `bc::encode` (public, with a `threads` argument) still splits a large level's block rows
  over scoped threads of its own; left as it was.
