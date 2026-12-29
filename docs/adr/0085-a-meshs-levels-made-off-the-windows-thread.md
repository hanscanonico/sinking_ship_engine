# 0085 — A mesh's levels made off the window's thread

Status: accepted (2026-12-11); extended by 0607

Summary: A mesh's levels made off the window's thread: `MeshLevels::of` makes them anywhere and `add_mesh_parts_made` only uploads, so her pieces' bodies (made where they are cut) and the gash's rents (a task each) no longer stall the frames they go up in: the Titanic's first two seconds at 15–20 fps and the 160 ms frame at her strike are gone; since, the berg's levels, a piece's freeing and a rent's shaping too

Changes: revises 0051 (item 1: levels made when a mesh is added, or before it)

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
- The frame she is holed, 8 seats: 161 ms before, under 50 ms after. With 128 seats it was
  still 63 ms: the rents' plating built in that frame (`show`, 26 ms) and turned into a
  mesh (14 ms). See "Since".
- What is drawn does not change: the same levels, made elsewhere. The looks are the same.
- One frame of some 22 ms stayed at the end of her pieces' upload. See "Since".
- A test holds levels made beforehand to the renderer's own, and levels made otherwise or of
  another mesh to being made again (`noop_frame.rs`).

## Since (the same day)

Three more frames found the same way (`PROFILE=1`), each work that only happened to be on
the window's thread:

- **The berg's levels**: 140 to 200 ms in a frame of every match's first second, its mesh
  added as it was carved. Now a task waits for the carving and makes them
  (`gpu::BergMade::of`); the berg is uploaded when it is done.
- **A piece's corners freed**: an uploaded piece's lists (some hundreds of megabytes in
  thousands of them) were dropped in the frame its last stretch went up: 22 ms for the
  Titanic's largest. `body::Uploading` now frees them on a thread of their own.
- **A rent's plating shaped**: `GashRents` keeps where a rent is torn (`Tear`), and its
  plating is shaped by the task that makes its levels.

The Titanic's first twelve seconds, 8 seats, worst frame over three runs: 25 to 33 ms
before these, 14.6 to 17.4 ms after. Her strike with 128 seats: 63 ms before, no part of
the sinking's frame over 20 ms after; the worst frame of those 40 s is 43 to 48 ms.
The looks are the same.

## Since (her fittings, the day after)

Her fittings' meshes were the last whose levels the upload made: each kit piece, each shape
and each gathered stretch, one after another on the window's thread as she was sewn (the
Titanic's 885 meshes: 1.28 s of her load, the window held all the while). The task that
prepares her now makes them, side by side on its pool (`fitted::levels`, 0.21 s), and the
upload takes them (`KitGpu::made`; `MeshLevels::of_one` and `Renderer::add_mesh_slices_made`
for a mesh of its own, its borders free). Her fittings' upload: 1.28 s before, 0.12 s after;
she is sewn in 0.32 s where it took 1.48 s. A lamp's own pieces, asked for as it is hung,
are still made at their upload. The looks are the same.
