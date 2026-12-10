# 0085 — A mesh's levels made off the window's thread

Status: accepted (2026-12-11)

## Context

ADR 0051 gave every mesh two chains of levels of detail, made when it is added
(`Renderer::add_mesh_parts`): the simplifying runs on the renderer's pool, and the window's
thread waits for it. For what is loaded behind the loading screen that wait is nothing. For
what goes up while a match plays it is the frame:

- **Her pieces' bodies.** A match on the Titanic starts drawn as her whole body; the bodies
  of her pieces (2.1 M corners) are worked out on a thread of their own and uploaded 6 MB a
  frame (`UPLOAD_BUDGET`). Each frame's share took 45 to 65 ms, 35 frames running: her first
  two seconds at 15 to 20 frames a second, in every match on her (9 frames over 50 ms with 8
  seats, 27 with 128).
- **The gash's rents.** The Titanic's six rents (15,000 triangles each) are torn and uploaded
  in the frame she is holed: 134 ms of levels, a frame of 160 ms at the strike.

With `SHOAL_LOD=0` neither shows: the time is the levels' making, not the upload.

## Decision

1. **The levels can be made anywhere** (`shoal_render::MeshLevels::of(corners, parts,
   making)`): the slow half of `add_mesh_parts`, a pure function of the mesh and of what the
   renderer makes of meshes (`Renderer::lod_making`, a `LodMaking`), on the calling thread.
   `Renderer::add_mesh_parts_made(corners, parts, &levels)` is then the upload alone. Levels
   made otherwise than the renderer makes them now, or of other counts than the mesh's, are
   made again there: a wrong call costs the time, never a wrong mesh. `add_mesh_parts` is the
   two in a row, its making on the pool as before.
2. **Her bodies' levels are made where they are cut** (`body::chunked_with_levels`): by the
   dressing's task for her whole body, by the "sinking bodies" thread for her pieces, the
   stretches shared out over the threads that job already uses. `Uploading::step` uploads
   them as made.
3. **A rent's levels are made on a task of its own** (`SinkingGpu::lay_rents`): the rent is
   uploaded when its task is done, in the order rents were laid, so a slot laid twice ends as
   its last. A rent shows a few frames after it is torn. A shot waits for them
   (`uploading`).
4. **Her funnels and collapsing decks go up one a frame**, each in its place, and take the
   last bodies' place together once every one is up; the meshes they replace are freed (they
   were left to the match's end).

Not chosen: a smaller upload budget (the same two seconds of making, spread thinner over
more of them); rents with no levels (87,000 triangles drawn whole by every shadow cascade).

## Consequences

- The Titanic's first eight seconds, 8 seats, frames over 50 ms / p99 / worst: 9 / 53.7 /
  71.7 ms before, 0 / 12.8 / 28.5 ms after (four runs after: 0, worst 27.7 to 29.9 ms). With
  128 seats over 40 s: 28 frames over 50 ms before, 1 after.
- The frame she is holed, 8 seats: 161 ms before, under 50 ms after. With 128 seats it is
  still 63 ms: the rents' plating is built in that frame (`show`, 26 ms) and turned into a
  mesh (14 ms). Left.
- What is drawn does not change: the same levels, made elsewhere. The looks are the same.
- One frame of some 22 ms stays at the start of her pieces' upload. Not looked into.
- A test holds levels made beforehand to the renderer's own, and levels made otherwise or of
  another mesh to being made again (`noop_frame.rs`).
