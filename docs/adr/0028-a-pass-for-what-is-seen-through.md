# 0028 — A pass for what is seen through; her water as a refractive volume

Status: accepted (2026-12-06); revised by 0055, 0077, 0171, 0223, 0401 (simulated water's depth), 0458 (sprites tested against her water's depth)

Summary: A pass for what is seen through; her water as a refractive volume

Changes: replaces 0016's opaque inner water; revises 0011 item 1 (sprites' place)

## Context

Shoal drew nothing see-through but its sprites (cards, ADR 0011). Her water inside (ADR 0016)
was opaque PBR in Unity's paints, dark and glossy: a flooded corridor read as a floor of blue
paint at the water's height, and the floor, her furniture and the legs standing in it were
hidden. Unity's water was a transparent HDRP surface. Whatever is added must keep the room
probes, FXAA after the tonemap and the overlay where they are, stay deterministic (the looks
are compared pixel by pixel), and cost Crowd mode (frame p99 17 ms against 16.7) nothing on a
frame with no water in view.

## Decision

1. **See-through is a material's.** `MaterialDesc::surface: Surface` — `Opaque` (the default),
   `Glass` (thin: its body covers `base_color.a` of what is behind, what it mirrors is added
   over that unscaled), or `Water(Water)`. It rides in three more `vec4`s of the material's
   uniform (`see_absorb`, `see_scatter`, `see_shape`; 112 → 160 bytes), zeros when opaque.
   `DrawItem` is unchanged: an item is see-through because its material is.
2. **Routing.** `prepare_instances` keeps a see-through item out of the depth prepass, the lit
   pass, the sun's cascades and the lamps' cube faces (it casts no shadow and does not hold the
   sea off), and lists the ones the eye sees **back to front** by their bounding spheres'
   middles, a tie to the batch order (`back_to_front`), so the order is the same every run.
   Their instances follow the cascades' in the instance buffer.
3. **The transparent pass** (`Pass::Clear`, `record_clear`), only when a see-through item is
   seen, after the lit pass (opaque, skinned, the sea, the sky) and before the frame's tail:
   - **the copies**: the prepass depth is copied in the SSAO step, as it was for the sea, now
     also when water is seen without a sea (`Targets::copy_depth`; the copy moved from
     `OceanGpu` into `Targets`, the sea reads it from there); the lit pass's HDR colour is
     copied at the head of the pass (`Targets::copy_color`, Rgba16Float, screen-sized), **only
     when water is seen** — glass reads nothing behind it.
   - **the draws**: `clear.wgsl`, appended to pbr.wgsl (`clear_source`): its vertex stage, its
     material, its sun, sky, room probe and clustered lamps. Premultiplied alpha (One,
     OneMinusSrcAlpha) over the HDR target, depth tested (`GreaterEqual`, against the prepass
     and the sea's writes) and never written, both faces drawn (water leaves out its back
     faces itself).
   - **the sprites** move to the end of this pass when it is drawn, so spray over her water is
     not drawn under it; with no see-through item seen they stay in the lit pass and the frame
     records exactly as before.
4. **Water** (`fs_clear` → `water_out`), seen from above:
   - **Ripples** on the match's clock: five capillary-gravity waves, the longest
     `ripple_length` (0.6 m), each 0.62 as long and 0.85 as steep as the last, turned by the
     golden angle, their slopes summing to about `ripple`. A wave a tenth to a quarter of its
     length a pixel fades into the roughness (as the sea's, ADR 0021). Phases are counted in
     turns and kept to the last one. The clock is `Renderer::clock`, seconds of the match
     shown (`Globals.clock.x`), not the wall's `time`: the client sets it from the ticks drawn.
   - **Refraction**: the view bent at the rippled face (IOR 1.333, times `refraction`) and
     followed as far as the water crosses straight on (at most 4 m), found again on the screen;
     where what lies there stands in front of the water (a leg out of it), the straight view.
   - **Absorption** (Beer–Lambert): `exp(-absorb × d)`, `d` the metres from the face to the
     scene behind along the bent view (the prepass depth's copy, unprojected; at most 30 m, the
     sky counts as 30 m). What comes through is blurred by `murk` metres per metre crossed
     (five taps, at most 8 px).
   - **Body and Fresnel**: its body sends back `scatter × (1 − T)` of the sky's irradiance, the
     sun (past her shadows and the clouds) and the lamps (`local_light_radiance`, whose glints
     on its face come with it); it mirrors the sky (dimmed inside her) and the room probe by
     Lagarde's rough Schlick (F0 0.02); the sun glints by GGX.
   - **Its edge**: where the scene straight behind lies within `contact` (5 cm) under the face —
     a wall, a leg, a floor coming out of it — a broken line of pale scum.
   - It writes its whole pixel (alpha 1): the scene behind is already in its colour.
   - The fog over the eye's way to the water lies over its own light; what comes through from
     behind already carries its fog (`fog_lit`, `apply_fog_lit`'s fog worked out apart).
5. **Her water inside** (`game/client/src/sinking/water.rs`): her shallow and deep sheets and
   the sheet under a pocket (glowing as before) are `Surface::Water(INNER_WATER)`, roughness
   0.04; `INNER_WATER` is `Water::MURKY`:

   | | |
   |---|---|
   | absorb (per metre, linear rgb) | 0.60, 0.24, 0.32 — red gone in a few metres, blue before green |
   | scatter (linear rgb) | 0.020, 0.070, 0.060 — dark green-teal over a dark floor |
   | refraction | 1.0 |
   | ripple, ripple_length | 0.06, 0.6 m |
   | contact | 0.05 m |
   | murk | 0.04 m of blur a metre |

   A floor under half a metre of it shows tinted (T ≈ 0.74, 0.89, 0.85), under a metre green
   (0.55, 0.79, 0.73), under three nearly lost in the body. A front's lip (white water) and her
   pours stay opaque.
6. **Her glass is left as it was.** Her portholes and windows (`port_fittings`, `lit_panes`)
   are fittings on a wall with no hole cut: seen-through glass would show the plating behind
   it, and a lit pane is a glow laid a hair proud of a dark pane. `Surface::Glass` is there for
   glass with something behind it.

## Consequences

- Cost, only on a frame with water in view: one copy of the HDR target (8 bytes a pixel:
  16.6 MB at 1080p), one more render pass begun, and the water's fragments (two depth loads,
  five colour taps, the shadow's 16 taps, the lamps' cluster, the probe). The depth copy was
  already made on every frame with a sea. Without one: no copy, no pass, the same commands as
  before. Memory: one more screen-sized Rgba16Float target (the colour copy).
- A room probe's capture draws no see-through item: her water is not mirrored in the probe,
  and the probe's capture is the same as before.
- One layer deep: water reads the opaque scene, so water seen through glass or through other
  water shows the opaque scene behind both; glass over water blends over it correctly (back to
  front). Sprites under the water's face are drawn over it.
- Sorting by spheres' middles is coarse: her water is one mesh a paint for each piece, so two
  pieces' water crossing in view may draw in the wrong order (rare; they seldom overlap).
- The eye under her water sees no face from below (as before: its back faces are left out).
- A see-through material on a skinned mesh is drawn opaque.
- Everything is a function of the frame's inputs and the match's clock: a shot is the same
  every run. The looks' baseline changes wherever her water inside is seen.
- Every shader is validated by naga on the CPU (`tests/shaders.rs`: `clear` = common, pbr,
  lights, plating, clear); the material's and the globals' uniforms are tested against naga's
  layout of `Material` and `Globals`.
