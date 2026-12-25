# 0011 — Sprites: lit transparent cards after the sky and the sea

Status: accepted (2026-12-06); revised by 0028, 0401, 0481

Summary: Sprites: lit transparent cards after the sky and the sea

## Context

GashFx (her gash's white water, mist, the funnels' soot, steam, dust, splinters, runnels) is
ported as data: each frame a list of `drawing::gash_fx::Sprite`. Unity drew every look as
HDRP/Lit transparent: premultiplied alpha, no depth write, lit by the sun, the sky and her
lamps, fogged, with an emissive glow that ignores exposure, unsorted. Shoal had no
transparent pass.

## Decision

1. **Engine:** `shoal_render::Sprite` (a card at a point, `size` across, facing the eye,
   stretched along a world vector, or lying in a plane; any renderer texture, a uv `tile` of
   it; linear colour with straight alpha; `glow`; rendering `layers`). `Renderer::set_sprites`
   keeps them until replaced. They are sorted back to front each frame (ties in the order
   given) and drawn at the end of the lit pass, after the sky, in runs sharing a picture, from
   one storage buffer: six vertices an instance, no vertex buffer. Not drawn into room probes.
2. **Light:** the opaque pass's light, matte: the sun through the cascades (one tap), her
   lamps from both faces of the card, the sky's SH (dimmed when the card is inside her and
   not in the open air), height fog. A card lit from behind passes on 0.6 of the sun, as thin
   spray and dust do: Unity's facing quads went dark against the sun, which reads wrong.
   `glow` is added after pre-exposure, times coverage.
3. **Game:** `game/client/src/spray.rs` loads each look's picture once and makes a grain a
   card: the sheet's frame, colour alpha times fade, the look's glow (none inside her), the
   layers `OPEN_AIR | INSIDE` or `INSIDE` alone. `--shot … --spray` puts a row of every look
   before the eye.
4. `shoal_render`'s tests parse and validate the lit shaders with naga, so a shader error
   fails `cargo test` without a GPU. The GGX helpers moved to `lights.wgsl`, which uses them.

## Consequences

- No soft particles (Unity had none): cards cut sharply into what they cross.
- Sorting is per sprite, not per pixel: crossing cards can pop. Thousands of grains sort in
  well under a millisecond.
- `FoamPatch` (foam lying on the sea) is still to draw: the ocean shader needs a list of
  patches.
