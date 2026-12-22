# 0009 — Her paints as Unity's materials, baked from their pictures

Status: accepted (2026-12-06); revised by 0026, 0038

Summary: Her paints as Unity's materials, baked from their pictures

## Context

Her body (`body.rs`: hull, decks, houses, rooms, stairs, trim) was drawn in flat colours, one
per `ShipPaint`. In Unity each paint was an HDRP Lit material (`Assets/Art/Materials/<Paint>.mat`,
made by `SceneAuthoring.Surface`): a scanned set's base colour, normal and mask, a tint, so many
metres a tile, a normal strength, and slow blotches from a detail map. The sets are converted
under `assets/textures` (mask → ORM), but no glTF references most of them, so the baked cache
(ADR 0003) never baked them.

## Decision

1. **Pictures bake by themselves.** `shoal_asset::bake::load_or_bake_images` bakes a list of
   picture files (`ImageSource`: path, role, optional per-channel remap) into the same texture
   files as the models, keyed as a glTF's texture of the same file and role would be (so they
   are shared), with the remap in the key. Each picture's size, mtime and hash are stamped
   under `img/`, so an unchanged picture is never read again: 40 textures load in ~15 ms,
   after a first bake of ~16 s.
2. **HDRP's remap ranges are baked into the ORM.** With a mask map HDRP takes metal, smoothness
   and occlusion from the mask through `_*RemapMin..Max` and ignores `_Metallic`/`_Smoothness`;
   Shoal only multiplies. So the factors are 1 and a range other than 0..1 becomes a paint's
   own ORM (only the ceiling's, smoothness ≤ 0.35: roughness `0.65 + 0.35 g`).
3. **Tiling in metres, the picture's rows turned.** Her faces are laid out in metres with `v`
   up a wall (as Unity's ShipDrawing), and Unity reads a picture's rows from its foot; Shoal
   from its head. A paint's `uv_scale` is `(1/m, −1/m)`, so a plank stands as in Unity and the
   OpenGL normal map's green leans along her bitangent (+v).
4. `game/client/src/paints.rs` holds the table (checked against every `.mat` when the Unity
   repo is beside this one) and the upload.

## Consequences

- The detail map (`macro`, 13.7 m a tile, `_DetailAlbedoScale`) is not drawn: Shoal has no
  detail maps. Large surfaces show their tiling more than Unity's did. Kept as
  `PaintLook::blotches`.
- ~40 textures at up to 2048² (BC7/BC5) are on the GPU for her body.
