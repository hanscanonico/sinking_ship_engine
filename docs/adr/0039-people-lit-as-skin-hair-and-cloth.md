# 0039 — People lit as skin, hair and cloth

Status: accepted (2026-12-06); amended 2026-12-06; revised by 0158, 0163, 0270, 0400, 0407, 0421, 0447, 0570

Summary: People lit as skin, hair and cloth

Changes: its amendment revises 0036 item 7 (contact shadows' Bayer offset)

## Context

The people (MakeHuman figures, ADR 0003, 0012, 0023) were lit as everything else is: GGX
metallic-roughness, F0 0.04, Lambert's diffuse. Skin read as matte rubber (the first-person
hands most: `titanic-deck`), hair as a painted helmet, cloth as painted plastic. The Unity
HDRP version lit them with HDRP's subsurface-scattering skin (a diffusion profile, mask 0.6:
the figures' files still note it under `lost_in_gltf`), its hair and its fabric shaders.

The figures' files, checked: the skin is one slot (`Skin`, base colour only, no normal or
roughness map); the eyes a slot of the body (`Eyes`) with both eyes on one texture; the hair,
brows and moustache alpha-tested at 0.4 and double-sided, a shell over the scalp with a
projected strand texture, not cards (no strand direction in its uv); every piece of clothing a
tinted slot named for its set and part (`Jacket.Coat`, `Hand.Shirt`, `Collar`, `Tie`…), the
textured ones with roughness maps.

## Decision

A material model per material: `MaterialDesc::shading`, a `Shading` (`shoal_render::shading`):
`Standard` (the default), `Skin`, `Hair`, `Cloth(Cloth)` and `Eye(Eye)`, packed into two new
vec4s at the end of the material's uniform (`Material.shading`, `shading_more`; standard is
zeros). The models are `shaders/shading_models.wgsl`, appended wherever `lights.wgsl` is (the
lit pass and its skinned and see-through variants, the sprites, the fog), with small hooks at
the call sites: in pbr.wgsl's `fs`, `shade_begin` after the shading normal (a standard material
leaves at once, so the rest of the scene does not pay), `shade_roughness`, `shade_albedo`,
`shade_f0`, the sun's block (`shade_wraps`, `shade_shadow_from`, `shade_shadow_normal`,
`shade_terminator`, `shade_contact`, `shade_direct`, `shade_shadow`) and `shade_env` on the
ambient's gloss; in lights.wgsl's lamp loop, `shade_reach`, `shade_terminator`,
`shade_shadow_from`, `shade_shadow_normal` and `shade_direct`; in both prepass and lit pass,
`shade_cutoff`. A pass that begins no model keeps the standard one: its state starts zeroed.

With ADR 0037's soft shadows and its face terminator (a face turned from a light gets none of
it, whatever its normal map says): the sun is still its PCSS shadow times that terminator
times the cloud's, the least of that and the contact shadow, but for a model that lights a
turned face. Skin has no face terminator (its wrap and its light through are its own edge);
hair's and cloth's is moved out to where their wrap ends (`terminator(geo.l + wrap)`); their
gloss and sheen alone keep the plain one. A turned face's shadow is looked up through a thin
part of skin to its far face (its thickness and `SKIN_THROUGH_PUSH` 5 mm more, the far face's
normal for the offset and bias), or, for light wrapped round a thicker part, `SHADE_WRAP_LIFT`
2 cm toward the light, off the body's own shadow; its contact shadow is not taken.

1. **Skin.** Pre-integrated diffuse after Penner, fitted rather than looked up: each channel
   wraps `SKIN_WRAP` (red 0.42, green 0.18, blue 0.11; was 0.55, 0.22, 0.12) times the spread past the terminator,
   `((n.l + w) / (1 + w))^(1 + w)`: Lambert's at no spread, 1 facing the light, so the skin's
   tone stays its look's. The spread is the curvature (screen-space: the face normal's change
   over the position's) times `SKIN_SPREAD_RADIUS` (8 mm), or the mesh's thinness times
   `SKIN_THIN_SPREAD`, at least `SKIN_SPREAD_LEAST`. Penner's penumbra: the sun's shadow share
   to the powers `SKIN_PENUMBRA` (0.78, 0.93, 1.0; was 0.6, 0.9, 1.0), red bleeding into its edge. Light through
   thin parts from behind: the thinness `k` lets `k^SKIN_THROUGH_POWER` (1, 3, 5: Beer–Lambert
   at 100, 300, 500 per metre) through, wrapped `SKIN_THROUGH_WRAP`, times `SKIN_THROUGH`,
   shadowed as above. Two GGX lobes, `SKIN_SHARP_ROUGH` 0.4 (was 0.35) and `SKIN_BROAD_ROUGH`
   0.6, the sharp `SKIN_SHARP_SHARE` 0.2 (was 0.4) of them, over `SKIN_F0` 0.028, both widened by the
   geometric specular anti-aliasing. Pores: two octaves of value-noise bumps
   (`SKIN_PORE_CELLS` 2400 across the texture), the normal leant `SKIN_PORE_SLOPE` 0.12 along
   the texture's axes (a cotangent frame from derivatives, no tangent needed), faded out from a
   quarter of a cell a pixel to 0.6, so they show up close and never shimmer.
2. **Hair.** Kajiya–Kay, as Scheuermann shifted it: a white highlight off the strand's surface
   (`HAIR_PRIMARY` 0.18, exponent 140, the tangent leant `HAIR_PRIMARY_SHIFT` −0.08 along the
   normal) and a broader one through it in the hair's colour's square root (`HAIR_SECONDARY`
   0.25, exponent 30, shift 0.12), both fading into its shadow (`1.75 n.l + 0.25`); diffuse
   wrapped `HAIR_WRAP` 0.35; the sky's gloss at `HAIR_ENV_ROUGH` 0.55 over `HAIR_F0` 0.046; the
   roots darker by `HAIR_ROOT_DARK` 0.35 (times the root share squared); the alpha cut
   dithered `HAIR_DITHER` 0.2 about the cutoff by the shadows' blue-noise tile (binding 32),
   stepped by the golden ratio each frame of the TAA sequence (`g.clock.y`), so TAA averages it
   into a soft edge; alike in a frame's prepass and lit pass, and a function of the frame's place
   in the sequence only.
3. **Cloth** (`Cloth`: sheen, sheen roughness, sheen tint, wrap, specular): Charlie's sheen
   (Estevez and Kulla, as HDRP's fabric) with Neubelt's visibility, its colour white toward the
   cloth's hue by its tint; under it the diffuse wrapped and the GGX gloss (the material's own
   roughness: each slot keeps its map and factor) times `specular`, both scaled down by the
   sheen's albedo (a coarse fit, `sheen_albedo`); the ambient's gloss gains the sheen's albedo
   in its colour. Presets: `WOOL` (0.55, 0.8, 0.6, 0.3, 0), `COTTON` (0.4, 0.6, 0.35, 0.2,
   0.15), `LINEN` (0.25, 0.5, 0.2, 0.15, 0.5), `SILK` (0.8, 0.3, 0.9, 0.1, 1), `FELT` (0.45,
   1.0, 0.5, 0.3, 0).
4. **Eyes** (`Eye`: both irises' middles in the texture, their radius, the limbus): a wet
   cornea, GGX at `EYE_CORNEA_ROUGH` 0.08 (widened) over `EYE_F0` 0.025 times `EYE_WET`, and
   the sky and the room mirrored at that roughness; a dark limbal ring, a Gaussian band
   `EYE_LIMBUS_WIDTH` 0.12 of the radius wide at the iris's edge, `limbus` dark.
5. **The figures' slots** (`drawing::figure_look::matter_of`, by the word after the dot):
   `Skin` skin; `Eyes` eye; `Hair`, `HairUp`, `HairCrop`, `HairSlick`, `Brows`, `Moustache`
   hair; `Coat`, `Trousers`, `Skirt`, `Waistcoat`, `Cap` wool; `Shirt`, `Bodice`, `Braces`,
   `Stockings` cotton; `Collar` linen; `Tie`, `Ribbon`, `Hatband` silk; `Hat`, `Bowler` felt;
   `Leather`, `Buttons` and anything else standard. The client lights each by it
   (`figure_shading::shading_of`; the eyes' irises measured off `assets/textures/figure_eyes`:
   (0.706, 0.296) and (0.291, 0.708), radius 0.112, limbus 0.55) as it dresses each seat
   (`people::dress`); the first-person arms clone those materials, so they are lit the same.
6. **Skin and hair readied at load** (`figure_shading::ready`, after the braces, before
   upload): neither has a normal map, so their tangents are free. Each skin corner's tangent w
   is 2 + exp(−thickness / 1 cm): a ray from it straight into its part, the first face met from
   within 4 cm its thickness (2 where none is). Each hair corner's tangent is its strand,
   combed out over the surface from a root (a head of hair's crown, the middle of the brows,
   2 cm over a moustache), and its w 2 + how near that root it is. A tangent w under 1.5 reads
   as thick skin, uncombed hair (strands down the surface).

## Consequences

- Only figures' pixels pay: a standard material leaves `shade_begin` before its derivatives;
  the other hooks are a branch on a private. A figure's pixel pays a few derivatives, two
  noise lookups (skin up close), and per light one model instead of GGX.
- Every look with a person in it changes: the hands in first person (`titanic-deck`,
  `small-titanic-deck`, `steamer-deck`, `tug-deck`, `barque-deck`, `freighter-deck`,
  `ferry-car-deck`), the seats near and far (`titanic-near-seat`, `titanic-crowd`,
  `titanic-smoking`, `titanic-engine-room`, `trawler-hold`, `titanic-dusk`, `steamer-late`,
  `titanic-outside-sinking`), wherever a figure or its arms show. Skin warmer and softer at its
  terminator and its shadow's edge, ears and fingers red against a low sun, a gloss over it in
  two lobes; hair with a highlight ringing the head; wool with a pale haze at its edges, silk
  ties bright at their rims; eyes with a catch-light. Expect the baseline to be re-accepted
  after the lead's tuning: every strength is a named constant at the top of
  `shading_models.wgsl` (the shapes and strengths shared by every material of a model) or a
  preset in `shading.rs` (what differs between materials).
- The models are approximations: the pre-integrated diffuse is a fit, not Penner's table; the
  curvature is per triangle (screen-space), the thinness per corner; light through skin is
  for thin parts only (no thick-object transmission), and the lamps' sphere size does not widen
  the models' lobes. The sheen's albedo is a fit, not a table. Hair has no multiple
  scattering beyond the wrap, and its root is a distance from the comb's root, not a strand's.
- The prepass normal (GTAO, the screen's reflections) carries no pores, and its roughness is
  the material's, not the skin's lobes'.
- The dithered hair edge relies on TAA to soften it; without TAA (`g.clock.y` 0) it is a still
  stipple (set `HAIR_DITHER` to 0 for the plain cut). The lift that keeps wrapped light off the
  body's own shadow lets through a shadow cast from within 2 cm of the face.
- The material's uniform grows from 160 to 192 bytes; its layout is held by
  `a_materials_uniform_matches_the_wgsl_layout`. The asset cache is unchanged: the shading is
  the client's, the readying remade at load (0.1 s for the man's figure, measured; under a
  second for the seven, near and far meshes).
- Tests: the packing of each model (`shading::tests`), the kinds' numbers against the WGSL,
  every figure slot's matter (`figure_look::tests`), the thinness and the comb on made meshes
  and on the man's file, and the thinness's scale against the WGSL (`figure_shading::tests`);
  naga validates `shading_models` in every module it joins (`tests/shaders.rs`).

## Amendment (2026-12-06): the speckled hands, and the skin toned down

**Found.** The first-person hands in the looks (`titanic-dusk` most) showed lit dots inside
their own shadow and a stippled shadow edge on the fingers, in stills that average 16 TAA
samples. Of the three suspects:

- the skin's shadow look-ups (`shade_shadow_from`, the far face through a thin part,
  `SHADE_WRAP_LIFT`): not it. The first-person arms cast nothing into the shadow map
  (`casts_shadow` false, the eye's own figure hidden; ADR 0037), so no cascade shadow of the hand
  falls on the hand, and every PCSS look-up's disc is turned anew each sample;
- the arms' motion: not it for a still, which is the exact average of its unfiltered samples
  with no reprojection or clip (ADR 0037, 8). In play the arms' last transform and palette are
  kept (`skinned::upload_palette`); a frame whose figures change (one comes or goes) takes the
  arms as still for that frame, as every item;
- the hair's dithered cut: not it; `shade_cutoff` is taken for the hair kind alone.

The hand's self-shadow is the screen's **contact shadow** (ADR 0036, `contact.wgsl`), the only
shadow it casts on itself. Its march toward the sun samples 16 points over 35 cm (2.2 cm apart
at High), each a yes or no, set off per pixel by a fixed 4x4 Bayer offset, the same every frame.
A finger near the eye is about a step thick, so some pixels' offsets meet it and their
neighbours' miss it, and the same ones on every sample: a still stipple no average takes out
(lit dots where the march missed, a dithered edge where the hits thin out). Reproduced on WARP
(rods over a slab casting no map shadow, a low sun): the pattern at 16 samples, gone with the fix.

**Fixed.** The contact march's offset is the pixel's Bayer place moved on by one each frame of the
TAA sequence (`g.clock.y`, 0 without TAA): any 16 frames in a row see each pixel's march at
each of the 16 offsets once, so a still averages every pixel's alike (its fraction of the step
the occluder covers), and in play TAA does. Every contact shadow changes, not only the hands':
their edges soft where they were stippled at a step's width (rails, feet, small things on a
deck) and their dots gone. GTAO and the bounce keep their fixed Bayer offsets: they are
denoised.

**Toned down**, from the lead's look at dusk, toward HDRP's default skin diffusion profile:
`SKIN_WRAP` in its scattering distances' proportions and less red (0.42, 0.18, 0.11),
`SKIN_PENUMBRA` (0.78, 0.93, 1.0) a gentler red edge, and less of an oily film: the sharp lobe
`SKIN_SHARP_SHARE` 0.2 at `SKIN_SHARP_ROUGH` 0.4 (the sky's gloss, at their mix, a touch
rougher too).

Looks changed: every shot with a contact shadow in it (all the decks and interiors), most where a
hand or a small thing stands near the eye (`titanic-dusk`, `titanic-deck`, `small-titanic-deck`,
`steamer-deck`, `tug-deck`, `barque-deck`, `freighter-deck`, `ferry-car-deck`); every person's
skin a little less red at its terminator and less glossy (those and `titanic-near-seat`,
`titanic-crowd`, `titanic-smoking`, `titanic-engine-room`, `trawler-hold`, `steamer-late`,
`titanic-outside-sinking`).
