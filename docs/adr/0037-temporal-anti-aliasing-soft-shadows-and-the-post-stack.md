# 0037 — Temporal anti-aliasing, soft shadows and the post stack

Status: accepted (2026-12-06); revised by 0096, 0401 (the reactive mask, water's own motion), 0420, 0430, 0442 (the sun's bias, bounded), 0460 (froth near the eye taken as drawn), 0481, 0536, 0618 (it follows the sea that streams by her), 0661 (the dither, sized by the curve); extended by 0647 (the sea's face, seen from in it), 0654 (that face writes its own motion), 0655 (so does the sea from above), 0656 (how the sea is weighed)

Summary: Temporal anti-aliasing, soft shadows and the post stack

Changes: supersedes 0022's FXAA as the default; revises 0002's exposure meter

## Context

The look is held to Unity HDRP's (ADR 0022's FXAA was the stopgap). FXAA works on the tonemapped
picture alone: it softens edges a frame at a time, misses thin lines and the shimmer of
specular highlights and of the riveted plate (ADR 0026), and cannot supersample. The sun's
shadows were a 4x4 percentage-closer filter of fixed width: as hard a metre from the caster as
at its foot, with visible cascade seams, a normal offset of 2 cm times two per cascade and a
constant raster bias. The lamps' cube shadows were a 2x2 filter. The post stack had a metered
exposure (ADR 0002), an additive bloom over a threshold, AgX and a vignette; no grade, grain,
motion blur or depth of field.

A known fault: dark diagonal stripes on the first-person sleeves outdoors with the hands raised
(game/drawing/src/first_person_arms.rs, `arm_poses::SQUASH`).

## Decision

### Temporal anti-aliasing (taa.rs, taa_common.wgsl, taa.wgsl, taa_finish.wgsl, motion.wgsl)

1. **The jitter**: under `Antialias::Taa` (now the default; FXAA stays as `Antialias::Fxaa`)
   the projection the passes draw with is moved by a sub-pixel offset each frame, Halton (2, 3)
   from its first point, `TAA_SAMPLES` (8) offsets repeating: `taa::jittered`. The frame's place
   in the sequence is its index, so a run of frames is the same every run. Culling, the
   cascades, the light clusters and every motion use the unjittered projection
   (`Renderer::view_proj`, also what the screen-space history of ADR 0036 reprojects by); the
   globals carry the jittered one, so the screen-space passes, the air and the sky reconstruct
   from the depth as it was drawn.
2. **Each pixel's motion**: the depth prepass writes depth, the sea mask, the normals of ADR
   0036, and a third colour target, `Rg16Float` velocity in
   UV (where the point was minus where it is), from two clip positions the vertex stage carries
   (`@location(7) now`, `@location(8) was`): this frame's and last frame's unjittered
   view-projections (frame binding 30, `Motion`) times the point now and the point as last
   frame placed it. Last frame's place is its instance's last model (binding 31,
   `prev_models`, by instance index, written for the camera's instances and the skinned), and
   for a skinned figure last frame's palette too (palette group binding 1, `prev_palette`), so
   a figure's limbs and her moving pieces carry their own motion. An item is known again by its
   place in the frame's list when the list holds the same meshes and materials in the same order
   as last frame's (the hash the batch order's cache keeps); a skinned figure by its mesh,
   material and palette offset and the palette's length. Where the lists differ, last frame is
   taken to be this one: nothing moves for a frame. The velocity target is cleared to
   `NO_VELOCITY` (30000); where it holds it (the sky), or where the lit pass drew nearer than the
   prepass (the sea), the resolve works the camera's motion out from the depth through the
   jittered inverse (the sky's point at infinity moves by the camera's turn alone).
3. **The resolve** (`taa.wgsl`), into one of two `Rgba16Float` histories read and written in
   turn: the new frame at the pixel's middle filtered from its 3x3 neighbourhood (each sample's
   distance less the jitter, a Gaussian); the motion of the nearest depth in the cross round it
   (so an edge carries its foreground's motion); last frame's picture read there by a five-tap
   Catmull-Rom; clipped toward the middle of the neighbourhood's box, mean plus and minus
   `TAA_CLIP_SIGMA` (1.25) standard deviations, in YCoCg; blended with the new frame by keeping
   `TAA_KEEP` (0.9) of it. Colours are blended compressed (`c / (1 + max(c))`) so one bright
   pixel does not flicker its neighbours. The history keeps less where the pixel moves
   (toward `TAA_MOVING_KEEP` 0.8 at `TAA_MOTION_PX` 8 px a frame), on the sea (`TAA_SEA_KEEP`
   0.6, its box narrowed by a quarter: its waves move under the camera's reprojection), and
   under the reactive mask (`TAA_REACTIVE` 0.8 of it dropped where fully covered).
4. **Exposure**: the history's alpha holds the log2 of the pre-exposure (ADR 0002) it was
   taken at, rounded as its half float holds it; a history is brought to this frame's exposure
   by the difference, exactly 1 when the exposure is unchanged.
5. **What is drawn after the prepass**: see-through surfaces (ADR 0028) and sprites write how
   much of the pixel they cover into an `R8Unorm` reactive mask beside the colour
   (premultiplied, as the colour). Under TAA the transparent pass is drawn every frame (its
   first step clears the mask) and the sprites are always drawn there; with no see-through item
   seen it holds the sprites alone. A probe's face and the FXAA path draw the sprites in the lit
   pass as before (`fs_plain`).
6. **The finishing pass** (`taa_finish.wgsl`) reads the resolved picture into the HDR target:
   AMD's contrast-adaptive sharpening on the cross round the pixel (`SHARPEN` 0.35), then,
   when `PostFx` asks, depth of field (a 16-tap Vogel disc as wide as the pixel is out of focus
   about `focus`, at most `dof_blur_px`, each tap counted by how far it is blurred over this
   pixel) and camera motion blur (8 taps along the pixel's motion times the shutter,
   `motion_blur`). Both are off by default.
7. **The tail** under TAA is the resolve, the finishing pass, then the meter, bloom and the
   tonemap as before; no FXAA. `Renderer::reset_history` starts the history, the motion and the
   screen-space history of ADR 0036 afresh (a cut); a resize, a switch into TAA and every still
   do so too. The game calls it when what the eye is seen from changes: into or out of a match,
   to another seat's eyes, into or out of the free eye, a playtest's placing.
8. **A still** (`capture`, the looks, `--shot`, a playtest's `shot`): after the metering
   frame, the exposure is held (`ExposureGpu::hold`) and `SHOT_SAMPLES` (16) frames of the same
   instant are drawn, each jittered by the next offset, the resolve keeping their exact running
   average of unfiltered samples (a box-filtered 16x supersample); the last is read back. The
   grain, the dither and the shadows' noise take the sample's index, not the frame count, so a
   still is the same however many frames came before it.

### Soft shadows (shadows.wgsl, lights.wgsl, noise.rs)

9. **Percentage-closer soft shadows for the sun**: a blocker search of `SUN_BLOCKER_TAPS` (12)
   texels on a Vogel disc as wide as a blocker `SUN_BLOCKER_REACH` (12 m) up would throw its
   penumbra, then a filter of `SUN_FILTER_TAPS` (16) comparison taps on a Vogel disc as wide as
   the sun's disc (`sun_angular_radius` times `SUN_SOFTNESS`, 1.5) seen across the height between
   the blockers' mean and the point, held to `SUN_MIN_TEXELS` (1) .. `SUN_MAX_TEXELS` (14). A
   cascade's texel in metres and its depth range come from its matrix (its rows' lengths), so
   every bias is in texels whatever the cascade. Both discs are turned per pixel by a 64x64
   blue noise tile (noise.rs: Ulichney's void and cluster from a fixed hash, made at start; frame
   binding 32),
   stepped each frame by the golden ratio (`g.clock.y`, the frame's place in the TAA sequence),
   so TAA averages the few taps into a smooth penumbra.
10. **Bias**: the look-up is moved off the face along its own normal by `SUN_NORMAL_OFFSET`
    (1.5) texels times the sine of the sun's angle to it; its depth toward the sun by
    `SUN_CONSTANT_BIAS` (0.5) plus `SUN_SLOPE_BIAS` (1) times the slope (the tangent of that
    angle, at most `SUN_MOST_SLOPE` 4) texels, and by `SUN_FILTER_BIAS` (0.25) times the slope
    across the filter's radius (a wide filter on a slope reaches its own face). The rasterised
    bias of the shadow pipelines is as it was.
11. **Cascade blending**: the last `CASCADE_BLEND` (0.12) of each cascade's depth range is mixed
    into the next one's, and the last cascade's into no shadow.
12. **The lamps' cube shadows**: `POINT_PCF_TAPS` (8) bilinear comparison taps on a Vogel disc
    `POINT_PCF_TEXELS` (1.5) atlas texels across, turned by the same noise; the normal offset
    grows by half the disc. The fog's froxels (ADR 0035), with no pixel and no noise bound, take
    the disc unturned (`point_shadow_turned`).
13. **The terminator**: the sun and every lamp reach a face by its own normal's cosine to the
    light, faded over `TERMINATOR_SOFT` (0.08), whatever its normal map leans. That normal is
    the face's, on the eye's side (a back face's turned), and is what the shadows offset along.

**The sleeves' stripes.** The first-person arms (game/client/src/arms.rs) are drawn with
`casts_shadow` false, and the eye's own figure is hidden, so nothing in the shadow map lies on
them: their shadow look-up finds nothing and returns full sun, and no acne or bias is at work.
Their jacket and suit normal maps carry strong diagonal folds. With the hands raised the eye
sees the sleeves' underside, the side turned from a high sun; the lighting's `n · l` used the
mapped normal alone, so wherever a fold leaned toward the sun the turned-away face was sunlit
in a diagonal band, dark between: the stripes. A caster's own shadow hides this elsewhere. The
terminator (13) holds the mapped normal to its face: a face turned from the sun gets none of it.

### The post stack (post.rs, exposure.wgsl, bloom.wgsl, tonemap.wgsl)

14. **Metering**: the histogram meter (ADR 0002: log2 luminance in 254 bins, the 40th to 95th
    percentiles averaged, EV limits, separate speeds up and down) counts a pixel in the
    frame's middle `1 + EXPOSURE_CENTRE_WEIGHT` (3) times, falling to once at the corners over
    an ellipse the frame's shape: what the eye looks at sets the exposure, not a bright sky at
    the edge.
15. **Bloom conserves the picture's light**: all of it enters the chain (`BLOOM_THRESHOLD` 0;
    the soft threshold and `BLOOM_CEILING` stay); on the way up each level is blended with the
    wider one below it by `BLOOM_SCATTER` (0.7, the pipeline's blend constant) instead of added;
    the tonemap mixes the result in by the frame's `bloom_strength` (`mix`, not add). Bloom
    moves light, never adds it.
16. **A grade**: a 32³ `Rgb10a2Unorm` table read between AgX's curve and its display transform,
    where colours are display-encoded in [0, 1], made on the CPU from an ASC CDL (`Grade`:
    slope, offset, power per channel, then saturation about Rec. 709 luma). `Grade::NEUTRAL`
    (the default) skips the table: an ungraded frame is exactly the tonemap's. `Grade::NIGHT`
    (cool, a little less colour) and `Grade::INTERIOR` (warm, a little more) are there for the
    game to set or blend (`Grade::mix`); `Renderer::grade` is read each frame and the table
    remade when it changes.
17. **Grain and dither**: film grain scatters a pixel's display light by `PostFx::grain`
    (`GRAIN` 0.025), less toward white; the dither against banding stays. Both hash the pixel and
    the frame (a still's 0). The vignette (`Lighting::vignette`) and AgX are kept.

## Consequences

- Expected cost at 1080p on the RTX 5070 laptop GPU: the resolve about 25 fetches a pixel and
  the sharpening 5, together some 0.35 to 0.5 ms; PCSS about 28 fetches a sunlit pixel inside
  a cascade (twice in the blend bands), some 0.6 to 0.9 ms; the lamps' filter 8 taps for 4. The
  prepass writes 4 more bytes a pixel, every vertex stage one more matrix (a skinned one a second
  palette blend), the transparent pass a one-byte mask. A still costs 16 frames' GPU time.
- Not measured here: no GPU was run (the renderer was run on the software adapter, WARP, to
  validate its pipelines: the record, seascape, lamps and figures examples, serial against
  parallel recording equal to the byte under TAA). Every constant above is named for tuning.
- The looks' baseline changes in every shot: TAA's supersampled stills, the sharpening, the
  soft shadows, the conserving bloom, the centre-weighted meter and the grain. Most changed
  where an edge or a shadow is seen: `titanic-deck`, `steamer-deck`, `tug-deck`,
  `barque-deck`, `ferry-car-deck`, `freighter-deck`, `small-titanic-deck`, `titanic-dusk`
  (shadows of rails, davits and funnels softened by height; the sleeves' stripes gone where an
  arm is raised), `titanic-near-seat` (a figure's folds no longer sunlit on its shaded side),
  `titanic-engine-room`, `titanic-smoking`, `trawler-hold` (the lamps' softer cube shadows,
  bloom about the bulbs now a mix), `titanic-menu`, `titanic-outside-sinking`,
  `titanic-crowd`, `steamer-late` (thin rigging and rails antialiased, the sky's exposure set
  by her in the middle of the frame).
- A pixel's motion is right only for items the game hands in the same order frame to frame (it
  does: her body and fittings are drawn every frame) and for skinned figures whose palette
  offsets stay put; a frame whose list changes draws its items as if still for one frame,
  which the history's clip hides.
- The sea's velocity is the camera's: its waves' own motion is not followed, which the reduced
  history keeps from ghosting. Water drawn in the transparent pass and the sprites keep a short
  history under the reactive mask.
- `Antialias::Fxaa` remains a setting. The game's presets (`applied::antialias`) now ask for TAA.
- Deterministic: the jitter and the noise are functions of the frame's index or the still's
  sample, the blue noise of a fixed hash.
- Every shader is validated by naga (`tests/shaders.rs`: `motion` and `shadows` join `pbr`,
  `pbr skinned` and `clear`; `taa resolve` and `taa finish` are new modules).
