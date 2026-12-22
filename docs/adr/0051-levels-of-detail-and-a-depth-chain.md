# 0051 — Levels of detail, and a depth chain for the shadows

Status: accepted (2026-12-07); revised by 0063, 0085, 0328

Summary: Levels of detail, and a depth chain for the shadows

## Context

Crowd mode (128 seats) on the owner's GPU, timed by ADR 0050: the GPU is busy 13.6 of 14.3 ms,
and it is bound by vertex work. The items' share of each frame:

| pass | items |
|---|---|
| sun shadows | 3.8 ms (c0 0.94, c1 1.26, c2 1.40, c3 1.30) |
| lit pass | 3.2 ms |
| depth prepass | 2.5 ms |

Every item was drawn whole by every pass: the camera's two passes, all four cascades, and the
lamps' cube faces. That held even for a 4,000-triangle davit 120 m off, which is a few pixels
across and a few texels of cascade 3.

Most of her kit is faceted. A corner is split by each face's normal, so a mesh has two to four
times as many corners as places. The shadow passes read a corner's position alone
(`shaders/shadow.wgsl`), so they shade the same place up to four times.

## Decision

1. **Two chains of levels to a mesh, made when it is added** (`lod.rs`, `upload.rs`).
   - A level is an index list over the mesh's own corners: no corner is moved or added. Its
     indices sit after the mesh's own in the same pool range (ADR 0047), so it is drawn from the
     same base vertex. "A LOD is just another range."
   - Levels come from meshoptimizer's simplifier (`meshopt-pure`, its pure-Rust port: no C++
     toolchain on gnullvm). Each level asks for half the last level's triangles. A level is
     kept only when it spares a fifth of them; there are at most 4 levels, and none for a mesh
     under 48 triangles. Options: `ERROR_ABSOLUTE | SPARSE | PRUNE`.
   - The simplifier is deterministic, so the same mesh gives the same levels on every run.
   - Each level keeps its error, in metres of the mesh's own space, made monotonic along the
     chain.
   - **The camera's chain**, drawn by the prepass and the lit pass:
     - LOD0 is the mesh's own indices, **in their own order**.
     - Attribute seams are kept (`simplify` never welds two corners that differ in normal or
       paint).
     - The parts of `add_mesh_parts` also lock their borders (`LOCK_BORDER`). Her body's
       stretches meet there, and the stretch across may be drawn at another level.
     - The error is capped at 10% of the mesh's bounding radius.
   - **The depth chain**, drawn by the cascades and the cube faces:
     - LOD0 is the same triangles over corners **welded by position**: each index is turned to
       the first corner at the same place (bitwise, with -0 taken as 0).
     - The same triangles at the same places, each wound as it was, draw the same depth bit for
       bit, from about a third of the corners.
     - Its coarser levels simplify that with no seams and no locked border. The error is capped
       at 25% of the radius.
     - Where welding changes nothing and no level is made, the depth chain is the camera's LOD0.
   - **Reordered for the vertex cache** (`optimize_vertex_cache`): every depth-chain level, and
     the camera's coarser levels. The camera's LOD0 keeps its order, so what is drawn near the
     eye is unchanged. Reordered, a tie between two coplanar triangles in the lit pass
     (`GreaterEqual` after the prepass) could go the other way. `SHOAL_LOD_REORDER=1` reorders
     it too.
   - A mesh rewritten as things change (`update_mesh`: her water, her pours) is drawn whole.
2. **Chosen per item, per pass, per frame, with no state** (`Choosing::choose`): the coarsest
   level whose error, carried into the world by the item's largest scale, is within the
   allowance below. The same eye picks the same levels every time.
   - **The camera's passes**, one choice for both: an allowance of `pixels` (0.5) of a pixel at
     the item's nearest point, with pixels per metre = `proj.y.y × height / 2`. An eye inside
     the item's sphere draws LOD0.
   - **The sun cascades**: an allowance of `texels` (0.5) of the cascade's texel, wherever the
     item stands. The shadow bias already holds off half a texel plus the slope.
   - **The nearest cascade** (`exact_cascades`, 1) draws every caster at the depth chain's LOD0.
     That is the same depth as before, so shadows near the eye are exactly as they were.
   - **Leaving out casters**: the other cascades leave out a caster narrower than `cull_texels`
     (1.0) texels, whose shadow would be under a texel of the map.
   - **Cube faces** draw the depth chain's LOD0: the same depth from fewer corners. Choosing
     their levels by distance from the lamp is left for later.
   - Wires (`it.wire`) are always drawn at LOD0: thin lines collapse badly.
3. **Batching stays as it was when every item is at LOD0** (ADR 0040).
   - A batch now carries a level, `Batch::lod`, with `DEPTH` (0x80) marking the depth chain.
   - During a pass's scan, items at LOD0 join batches as before. Items at coarser levels are
     held back for each run of mesh and material, then batched level by level after the run.
   - Shadow lists sort by (page, mesh, level).
   - The multi-draw arguments read each level's range from a small per-frame table: camera
     levels, then depth levels, kept only for meshes whose chains differ.
   - Drawing one by one uses `MeshSlot::range(lod)`.
4. **Counted** (`FrameStats::camera`, `cascades[4]` and `faces`, each a `PassGeometry`):
   instances, batches, triangles, corners used, instances drawn coarser, and items left out.
   `game/client/src/lod_counts.rs` is an ignored test on wgpu's noop device. It dresses
   Titanic for 128 seats and prints these counts for five eyes, with levels and without:
   `cargo test --release -p last_one_dry lod_counts -- --ignored --nocapture`.
5. **Switches**, read at start:

   | variable | effect |
   |---|---|
   | `SHOAL_LOD=0` | no levels made and none chosen: drawn exactly as before |
   | `SHOAL_LOD_PIXELS` | the camera's allowance, in pixels (0.5) |
   | `SHOAL_LOD_TEXELS` | the cascades' allowance, in texels (0.5) |
   | `SHOAL_LOD_CULL_TEXELS` | the width under which a caster is left out (1.0; 0 leaves none out) |
   | `SHOAL_LOD_EXACT_CASCADES` | how many of the nearest cascades are kept exact (1; 4 keeps all) |
   | `SHOAL_LOD_REORDER=1` | the camera's LOD0 reordered too |

   `Renderer::lod` can be changed between frames.

## Numbers

Titanic, 128 seats, 1920×1080, sun at 35°. Counts are per frame from `lod_counts`. Corners
are the corners a level's triangles use, summed over instances: the lower bound of
vertex-shader runs.

Content:

- 2,110 meshes drawn; 13.2M triangles and 22.8M corners at LOD0, each item counted once.
- The camera's chain, at LOD1 / LOD2 / LOD3: 63 / 57 / 56% of the triangles. Seams hold it,
  since faceted meshes cannot collapse across their faces.
- The depth chain: LOD0 keeps 100% of the triangles but **33% of the corners**. Its LOD1 /
  LOD2 / LOD3 keep 53 / 29 / 17% of the triangles and 19 / 11 / 7% of the corners.

**Boat deck** (seat 0's height; 40,918 items), triangles and corners per pass, before → after:

| pass | triangles | corners |
|---|---|---|
| camera (each of 2) | 7.17M → 4.56M (64%) | 12.2M → 9.61M (79%) |
| c0 (kept exact) | 2.60M → 2.60M | 5.04M → 1.51M (30%) |
| c1 | 4.50M → 1.19M (27%) | 8.39M → 0.90M (11%) |
| c2 | 5.88M → 1.22M (21%) | 10.9M → 1.03M (9%) |
| c3 | 5.88M → 0.97M (17%) | 10.9M → 0.82M (8%) |

Every eye, all passes together (the camera's counted twice):

| eye | triangles | corners |
|---|---|---|
| outside (menu, crowd) | 14.9M → 7.0M (47%) | 24.7M → 13.6M (55%) |
| boat deck | 33.2M → 15.1M (46%) | 59.6M → 23.5M (39%) |
| forward well deck | 16.7M → 6.2M (37%) | 31.0M → 7.0M (22%) |
| engine room | 28.6M → 13.0M (45%) | 52.3M → 20.7M (40%) |
| smoking room | 22.9M → 10.2M (45%) | 41.8M → 14.2M (34%) |

- Cascades c1–c3 come down to 8–12% of their corners and 17–31% of their triangles. Cascade c0
  comes down to 30% of its corners, its triangles unchanged.
- The camera's passes come down to 64–76% of their triangles and 72–88% of their corners.
- About 4% of the casters in c2 and c3 are left out (400–600 of 12,000).
- If vertex work scales with corners, the items' shadows go from 3.8 ms to under 1 ms, and
  the prepass and lit pass lose some 15–25% of their 5.7 ms. This is still to be measured on
  the GPU.

**CPU.**

- Choosing levels adds 0.01–0.1 ms to the passes' scan, out of 0.2–0.5 ms. This was measured
  by alternating frames that choose and frames that do not, on the same renderer (medians of
  21).
- The whole batching time shows no change outside the noise of ±0.3 ms.
- Making the levels at load adds about 2 s to dressing Titanic (1.4 → 3.4 s with a warm
  asset cache). It is made in parallel only within one `add_mesh_parts`.

**Memory.** The meshes she draws keep 22.9 MB of indices at LOD0, and 73.6 MB with every level
of both chains: about +50 MB of index buffers in the pool. The vertex buffers are unchanged.

## What the looks shots should show

- **Near the eye**, nothing changes: the camera's LOD0 is the same indices in the same order,
  and the nearest cascade draws the same depth.
- **Far items** change, by under half a pixel of error. These are the far fittings across her
  decks in every deck shot, and most of her in `titanic-menu`, `titanic-crowd` and the
  outside shots: 49% of the camera's items are coarser from outside, and 40% from the boat
  deck.
- **Shadows** change where they fall in cascades c1–c3, beyond the first cascade's split. Edges
  may move by under half a texel there, and specks under a texel are no longer cast.
- Expect `looks: CHANGED`, with small differences mostly in distant pixels. `SHOAL_LOD=0`
  must give `SAME`.

## Risks

- The camera chain spares less than hoped. Faceted kit keeps its seams, and some heavy meshes
  get no level at all (e.g. 732 triangles over 1,584 corners). Going further needs
  attribute-aware simplification (`simplify_with_attributes`) or normals rebuilt per level.
- `PRUNE` drops small disconnected pieces within the error: rivets, thin rails and rungs at a
  distance, and their shadows in c1–c3.
- Welding is exact only bit for bit: corners that differ by one ulp stay apart. That is
  correct, merely less sparing.
- 50 MB more index memory on Titanic.
- About 2 s more at load. Levels could be baked into the asset cache instead (`shoal_asset`).
- Levels pop as the eye moves. There is no cross-fade, and the allowance is held under half a
  pixel or texel to keep the pops small.

## What to check on the GPU

1. `SHOAL_PROFILE=gpu`, crowd mode: the cascades' and prepass/lit items' times, with
   `SHOAL_LOD=0` and without.
2. `python tools/looks.py` with `SHOAL_LOD=0`: it must be `SAME`. Without it, look at the diff
   images: near the eye they should be clean.
3. Walk the boat deck looking aft: watch for popping davits and lifeboats, and for shadows
   flickering at cascade splits.
4. If the camera's passes gain too little, try `SHOAL_LOD_PIXELS=1`. That spares 1–5% more
   triangles: the camera chain is limited by its seams, not by the allowance.
