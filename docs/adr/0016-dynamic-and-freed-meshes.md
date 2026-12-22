# 0016 — Meshes rewritten and freed, handles as slots; wetness per item

Status: accepted (2026-12-06); revised by 0028, 0048, 0055, 0063

Summary: Meshes rewritten and freed, handles as slots; wetness per item

## Context

Shoal could only add: `add_mesh*`, `add_material`, `add_texture*`. What changes every frame
(her water inside, her pours) could not be drawn, a rent torn again leaked its old mesh, and
dressing another ship (`Play::dress`) left the last ship's meshes, paints and textures on the
GPU for good.

## Decision

1. **Handles are slots.** Meshes, materials and textures are kept in slot tables
   (`slots::Slots`): a handle is its slot's number, `remove_mesh`, `remove_material` and
   `remove_texture` free the slot, and the next thing added takes the slot freed last. No
   generation in the handle (`MeshHandle(pub u32)` stays as it was): a handle kept after its
   thing is removed may name the next thing added. The owner of a handle is its only remover.
2. **Drawing something removed is skipped**, and panics in a debug build (`debug_assert`
   in `prepare_instances`), so the bug is found where it is made. A mesh with no triangles
   is skipped too (not a bug: her water before any comes in).
3. **`update_mesh(handle, &MeshData)`** (and `update_mesh_slices`) rewrites a mesh and its
   bounding sphere (`mesh_sphere`): written in place (`queue.write_buffer`) while its corners
   and indices fit the buffers it has, else into new buffers sized to the next power of two
   (at least 64), so a mesh that grows a little each frame does not reallocate each frame. A
   part of `add_mesh_parts` shares its buffers with its fellows: rewritten, it takes buffers
   of its own. Every mesh buffer is made `COPY_DST` for this. Writes are ordered on the queue
   before the next submit, so a frame in flight still draws the old contents.
4. **Freeing is by drop.** A removed mesh's buffers (wgpu handles, reference counted) go once
   nothing holds them: the GPU's frames in flight, the other parts of the same
   `add_mesh_parts`. A texture removed stays alive in the materials made with it until they are
   removed too; sprites drawn with it are skipped and their cached bind group forgotten. The
   renderer's two default textures cannot be removed.
5. **Recording what was added**: `record_added()` … `take_added() -> Added` lists every mesh,
   material and texture added between, less what was removed meanwhile; `free_added(&Added)`
   frees them together. A game dresses a ship under a recording and frees it when it dresses
   another. Recordings do not nest.
6. `held()` gives how many meshes, materials and textures are held, to see a leak.
7. **Wetness per item** (no decals in Shoal): `DrawItem::wet: Wet { amount, below }` wets its
   faces lower than the world height `below` (fading over `WET_EDGE`, 5 cm), darkening their
   albedo toward its square and their roughness toward `WET_ROUGHNESS` (Lagarde's wet
   surfaces). It rides in the instance's normal matrix's free fourth column (x amount, y the
   layers, z the height), so it costs no buffer. Dry by default.

Skinned meshes stay add-only: people are made once per match.

## First users

- Her water inside, her pours and her pockets' air (`game/client/src/sinking/water.rs`): a
  mesh per paint and per pour kind for each piece of her, rewritten every frame. Shoal has no
  transparent mesh pass (sprites are cards), so as a first step her water is opaque PBR, dark
  and glossy in Unity's four paints, the pocket's glowing; a pour is its unit sheet bent by its
  throw on the CPU, opaque. Unity's see-through water and its pour shader (strength as
  opacity, scrolling streaks, fragments kept to the room) wait for a transparent mesh pass.
- Her body's pieces in the open air are wet to `hull::REACH` over the sea's face
  (`water::sea_wet`): the band follows her draft, heel and trim, but plating the sea leaves is
  dry at once (`wetness.rs`'s drying memory and its per-patch pictures are still to feed).
- A rent torn again frees its old meshes; `SinkingView::free` frees all it uploaded when
  another ship is dressed.

## Consequences

- The slot bookkeeping and the rewrite's in-place-or-grow choice (`Room::rewrite`) are plain
  data, unit-tested on the CPU.
- A per-frame mesh costs one or two `write_buffer`s and a bounding-sphere pass over its corners.
- Removing is O(1); a recording's `remove` scans what it has recorded (small).
- Without generations a stale handle is not caught once its slot is taken again; if that bites,
  a generation can be packed into the handle's high bits without changing its size.
