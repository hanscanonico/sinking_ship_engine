# 0026 — Riveted plate drawn over her paints, in the fragment stage

Status: accepted (2026-12-06); revised by 0038

Summary: Riveted plate drawn over her paints, in the fragment stage

Changes: revises 0009 (the shell's plate tile)

## Context

Her white houses and black shell read as flat blockout next to her interiors and people. Her
plated paints (ADR 0009) are `painted_plate` tiled 2.5 m: a near-white picture with two faint
straps a tile (strakes of 1.25 m), no butts and no rivets, the same 2.5 m everywhere. The black
shell shows none of it at all (0.03 of the light back), and Shoal has no detail maps for
Unity's slow blotches. Nothing marked her boot line but the change from black to red oxide.

## Decision

1. **Plate is worked out per fragment, not painted into a texture.** `MaterialDesc::plating:
   Option<Plating>` (shoal_render) rides in three more `vec4`s of the material's uniform;
   `plating.wgsl` (appended to pbr.wgsl, `pbr_source`) turns the fragment's place on its paint
   in metres (its `uv` before `uv_scale`) into a slope for its normal, a tone, grime, a change of
   roughness and occlusion; pbr.wgsl's fragment stage applies them in four lines. A material
   with none (every other one) returns at once on a uniform branch. No texture, no memory, no
   bake: rivets are crisp up close, and every line and rivet is filtered by the pixel's
   footprint so far off it fades to its average.
2. **What is drawn.**
   - **Seams** are the straps of `painted_plate`'s picture: `STRAP_ROW` and `STRAP_HALF`
     (paints.rs) say where they lie, checked against its normal map by a test. A rivet row runs
     either side of each.
   - **Butts**: plates `length` long, staggered half a plate and a random quarter from strake to
     strake; a fine groove and two rivet columns either side.
   - **Frames**: a rivet column every `frame` (0.9 m on her shell, 0.76 m on her houses), and each
     plate dished 4 mm between its frames and seams; each plate leans ±0.006 its own way. On the
     black shell, which has almost no albedo to vary, this is what shows: the sky's reflection
     breaks at her plates' edges and ripples over her frames in grazing light.
   - **Weathering**, faint (a well-kept ship on her maiden voyage): blotches of ±5 % tone and
     ±0.04 roughness a few metres across, each plate ±2.5 % its own, grime in the strap's top
     ledge and the butts' grooves, paint worn here and there on the straps' proud edges, and
     streaks a hand wide and 0.25–1.35 m long run down from each strap on upright faces.
   - **The boot line**: her shell's `v` is now her girth over her boot line (`hull_drawing`;
     her flat stern laid the same way), so `v = 0` is her boot line on every ship whatever her
     waterline; a scum band (`tide`, 0.6 m over it on her black, 0.5 m under on her red oxide)
     darkens and roughens either side.
3. **Her shell's tile is 3.6 m, not Unity's 2.5 m**: strakes of 1.8 m (a Titanic's plates were
   1.8 m by 9 m). Her houses and funnels keep 2.5 m (1.25 m strakes of lighter plate). This is
   the one place her paints leave their `.mat` (ADR 0009): `paints::tile`.
4. **Her white is left as Unity had it.** `painted_plate` under `PAINT_WHITE` averages 0.81 of
   the light back (luminance; 0.83, 0.81, 0.74 linear), roughness 0.28: a semi-gloss white enamel
   (white marine paint is 0.75–0.85), and the weathering brings it down a little further. Tested
   (`her_white_is_a_paints_white`).
5. **Which paints**: `Hull` and `HullBottom` (her shell), `House` (houses, walls, hatches),
   `Funnel` (rings of plate, soot streaks; no frames). Grime is soot-brown on white, rust-dust on
   black, darker on red oxide.

## Consequences

- Cost: one uniform branch on every PBR fragment; on a plated one about three value noises
  and, near enough to see rivets, three rivet evaluations (some 150–250 ALU operations).
  Uniform 64 → 112 bytes a material. No new bindings, textures or memory.
- Streaks hang from her seams, not from her portholes or scuppers: the fragment stage does not
  know where they are. A per-ship picture of streaks (her openings are in her layout) would need
  a second texture set over her paint, which Shoal's materials do not have.
- No boot-topping band of another colour: Unity's paints have none (black over red oxide, as a
  Titanic's), and none is added here.
- The baked asset cache is untouched (glTF materials have no plating).
- The looks' baseline (`tools/looks.py`) changes wherever her shell, houses or funnels are seen.
