# 0049 — Ice lit through, glazed, sparkling, and seen under the sea

Status: accepted (2026-12-07); amended 2026-12-07; revised by 0167, 0407, 0433, 0464

Summary: Ice lit through, glazed, sparkling, and seen under the sea

Changes: supersedes 0031's ice shading

## Context

ADR 0031 carved the berg and its growlers and gave their ice a paint of its own, but in
`titanic-outside-sinking` (`--ship titanic --ticks 9000 --outside`) the growlers still read as
soft white plastic: uniformly bright, rounded, ringed by a hard white band of foam, with nothing
of them under the sea. The Unity HDRP version, from the same models, lit its ice with HDRP's
translucency and a glossy lit surface, and showed the body under the water. What was wrong:

- **Every growler was wet all over.** One material served the berg (30 m out of the sea) and its
  growlers (a fifth out of the sea, 1–2 m): its 1 m wet band covered a growler from the sea to
  its top, so the whole of it was darkened and smoothed alike, and none of its snow, bare ice or
  creases showed.
- **Its albedo was white everywhere but the creases**: bare ice was white with a 0.2 mix toward
  `deep`; nothing in it was the pale blue-cyan of glacial ice. Its shaded sides were grey-blue
  sky light on white.
- **Light through it was a guess**: wrapped and toward-the-sun terms in one blue-green, scaled by
  the mesh's curve, the same whether the ice there was a sliver or ten metres thick.
- **No sparkle**, no glints off its snow or its facets.
- **Nothing under the sea**: the sea is opaque (ocean.wgsl draws over what lies under it, only
  paling its water within a few metres of it), so 80 % of every growler was not there; and the
  foam that hugs whatever stands in the sea (ADR 0033) ringed each growler in a uniform band
  a metre and a half wide, an outline.
- At night (ADR 0042) the growlers were dark, as they should be: whatever changed had to keep
  ice from glowing.

## Decision

The ice's fragment stage (`ice.wgsl`, ADR 0031's `ice_at`) is rewritten as a set of cheap,
physically motivated terms, every one of them the sun's or the sky's light; the sea shows the
ice under it; growlers get a paint of their own.

1. **Albedo by kind** (`o.paint`, replacing the material's base colour): snow on what faces up
   (`snow` × smoothstep of n.y, less down a crease), speckled, the material's white; bare ice
   `ICE_BARE` (0.3, 0.55, 0.68 linear) by `glaze` (`ICE_GLAZE`, now 0.8), streaked in layers; wet ice `ICE_WET_TINT`
   (0.22, 0.44, 0.55) by `wet` up to `band` over the sea, its top ragged; creases toward `deep`
   by `blue` (as before), shaded (`ao` 1 − 0.55 crease).
2. **Roughness by kind** (`o.finish`, replacing the material's): snow `ICE_SNOW_ROUGH` 0.82
   (rougher where its grain is too fine to draw), bare ice `ICE_BARE_ROUGH` 0.32 ±25 % by its
   streaks, creases 0.45, wet `ICE_WET_ROUGH` 0.06: a glazed, wet band at the sea that mirrors
   the sky at a grazing view (the standard GGX, its Fresnel and the sky's split sum; geometric
   specular AA keeps it from shimmering).
3. **Thickness-aware translucency** (`o.glow`, after Barré-Brisebois and Bouchard's fast
   translucency): the sun's light comes out of the faces turned from it, wrapped `ICE_WRAP`
   (0.4) past the terminator (`ICE_WRAP_SHARE` 0.5 of the wrap let through), spread over the
   back (`ICE_BACK` 0.35 × −n·l) and gathered toward an eye that looks at the sun through it
   (`ICE_FORWARD` 1 × (v·−(l + 0.4 n))^6, on faces turned from the sun), each channel
   dimmed by Beer–Lambert, exp(−`ICE_EXTINCTION` × path), `ICE_EXTINCTION` (1.6, 0.42, 0.22) a
   metre: cyan through 0.3 m, blue through 2 m, nothing through 6 m. **The path is read off the
   sun's shadow map** (`ice_sun_path`): the point's depth toward the sun less the nearest
   surface's in its cascade, four texels blended. Thin edges, spires and the sunward rim of a
   growler glow; its thick middle does not; anything else in the sun's way (her hull, the berg
   over a growler) puts it out, so it needs no shadow of its own. Past the cascades (160 m), and
   in a room probe's capture, the path is guessed from the mesh's curve (`ICE_THICK` 2 m,
   `ICE_THIN` 0.25 m, twice in a crease). The sky's light comes through from the face's far
   side over the guessed path (`ICE_SKY_THROUGH` 0.4). All times `through`, less through snow
   (× 1 − 0.6 snow) and where wet (× 1 − 0.5 wet).
4. **Sparkle** (`o.glint`, a new field of `Plated`, added by pbr.wgsl inside the sun's term
   times the sun's light past her shadows: one line): flakes in `ICE_GLINT_SHARE` (0.3) of the
   cells, each a disc at a random place in its cell with a mirror leant up to `ICE_GLINT_TILT`
   (0.35) off the face, that
   catch the sun as the half vector comes within `ICE_GLINT_FROM`…`ICE_GLINT_FULL` (cos 0.994 …
   0.9992) of it, as bright as `ICE_GLINT_GAIN` (2.5, a flake's Fresnel over its lobe's solid
   angle) times the sun: some ten times the snow's own light where one is caught, about 1 % of
   the sun's light on average. Two sizes, `ICE_GLINT_CELL` 2 cm and `ICE_GLINT_CELL_WIDE` 9 cm, each
   faded out between a pixel 0.3 and 1 cell wide: up close the snow and bare ice twinkle as the
   eye moves, far off nothing aliases (TAA averages what is left within a pixel). On snow and
   bare ice over the wet band, none down creases; `sparkle` (the material's, `grime.w`, which
   ice left unused) scales it.
5. **The ice under the sea** (ocean.wgsl): the depth prepass writes `SEA_MASK_ICE` (0.25) into
   the sea mask (R8, its 1 still "her inside holds the sea off") where the nearest surface is
   ice. Where the sea lies over ice, its body is the ice's light seen through the water: the
   ice's albedo under the sea (`SEA_ICE_ALBEDO` 0.6, 0.8, 0.85) lit by the sun (× 0.9 through
   the surface) and the sky, both dimmed on the way down to it by `SEA_ICE_DOWN` (0.45, 0.09,
   0.07 a metre), seen back up the view's path through the water dimmed by `SEA_ICE_SEEN`
   (0.5, 0.14, 0.11), the sea's own light filling in what the water hides — a pale turquoise
   body under a growler, fading to the sea's blue a few metres down. The sun's share is the
   body's sun term, so a cloud's shadow dims it. The foam hugs ice `SEA_ICE_HUG` (0.45) as near
   as it hugs her hull: a growler is washed, not outlined.
6. **A growler's own paint** (`sinking::ice_look(growler)`, the client; `drawing::ice_carving`'s
   `GROWLER_BAND` 0.35 m and `GROWLER_SNOW` 0.3): its wet band in proportion to it, and little
   snow (it is wave-washed glacial ice). The berg keeps `ICE_BAND` 1 m and `ICE_SNOW` 1.
   `ice_look` moved out of `sinking::gpu` into a module of its own so
   `examples/ice_shots.rs` paints its ice as the game does.
7. **More fracture planes on a growler** (`ice_carving::GROWLER_CUTS` 7 → 14): more flat facets
   and straight ridges on the little of it over the sea, so its outline is less a pebble's. Its
   carving's tests (budget, no folds or slivers past their bounds, the same match the same ice)
   hold. Presentation only: where a growler floats is the planner's, unchanged.
8. **Night**: nothing in the ice gives light of its own; at night the sun's colour and the sky's
   SH are starlight, so the ice is as dark as the night (`growler_night` below).

`Ice` gains `sparkle`; the material uniform is unchanged in size (it rides in `grime.w`).
`Plated` gains `glint` (0 for plating and liveries).

## Evidence

`examples/ice_shots.rs` (game/client) carves the berg and two growlers as a match does at a
Titanic's scale and draws them over the sea from fixed eyes: `growler_near`, `growler_deck`
(from about her boat deck's height and distance, as `titanic-outside-sinking` sees them),
`berg`, `berg_against_sun`, `growler_night`, and `terms` (one growler in five paints: as
drawn, without its light through, without its sparkle, without either, plain white).

Not judged on a GPU here. On the software adapter (WARP, whose pipelines go through FXC) an
early version of these shaders drew `growler_near`, `growler_deck` and `berg` at 320 × 180: the
growler's body under the sea showed pale turquoise through the water, the foam no longer
outlined it, and FXC compiled every pipeline (pbr, pbr skinned, clear, the sea). Its ice over
the sea was over-bright (blown white at EV100 14.5 where the old berg, in `titanic-crowd`, reads
about 0.8 of white), so the wrap was halved, the forward lobe lowered to 1, bare ice made bluer
and darker (`ICE_BARE`, `ICE_GLAZE` 0.8) and the flakes thinned to 30 % of the cells; the final
constants were not seen drawn (WARP runs of the example then stalled at random shots). The
final shaders compile under FXC (`fxc.py` on naga's HLSL of the pbr, pbr skinned and clear
modules) and validate under naga (`tests/shaders.rs`).

## Consequences

- Cost, on the berg's and growlers' pixels only (one uniform branch elsewhere, as before): four
  `textureLoad`s of the shadow map, three value noises with gradients and two plain ones, a
  `pow`, the SH once more, and for sparkle two cells of four hashes each (skipped once a pixel
  outgrows both). On the sea: one more branch per pixel and, over ice, two `exp`s.
- The looks' baseline changes wherever ice is seen: `titanic-outside-sinking`, `titanic-crowd`,
  `titanic-night` (should be all but unchanged: dark), `steamer-late` if a growler is in view.
- The translucency reads the shadow map: where the sun's shadow is off (a room probe's capture,
  `g.sun_color.w` 0) or the ice past the cascades, it falls back on the curve's guess, which is
  softer.
- The sea is still opaque: the ice under it is not refracted or rippled, only seen through the
  water's colour where the sea lies over it.

## Amendment (2026-12-07, seen on the GPU)

The growlers' foot under the sea read as a glowing cyan pebble with a hard edge: the water's
extinction was a clear tropical sea's. It is the North Atlantic's now, murkier
(`SEA_ICE_DOWN` 0.6, 0.16, 0.12; `SEA_ICE_SEEN` 0.9, 0.3, 0.24 a metre) and the ice under it
duller (`SEA_ICE_ALBEDO` 0.45, 0.62, 0.66): a turquoise body fading into the water.
