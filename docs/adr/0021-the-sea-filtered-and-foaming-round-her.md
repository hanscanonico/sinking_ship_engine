# 0021 — The sea filtered as a rough surface, and foaming where it meets her

Status: accepted (2026-12-06); superseded in part by 0033; revised by 0048; revised by 0665 (the sea's Fresnel, edge on or turned away)

Summary: The sea filtered as a rough surface, and foaming where it meets her

## Context

From outside and above, the sea's middle and far distance showed long bright streaks running
towards the horizon: the sun's and the sky's glitter drawn out along the crests of waves too
fine for their pixels, and a reflection whose clamp and Fresnel were guesses. Its foam was a
product of sines over a per-vertex fold, and where her hull met the sea there was nothing: she
looked pasted onto it.

## Decision

- **Filtered as a rough surface (after LEADR).** The fragment takes the waves at the water's
  rest position (the grid before the waves move it; the foam rides on it too) and weighs each
  by how many of its wavelengths a pixel spans, its longest way (screen derivatives of the rest
  position). A wave fading out (from a tenth to a quarter of its wavelength a pixel) gives the
  variance of its slopes, `(k a)² / 2`, to the roughness: GGX alpha² is the base roughness² plus
  every slope too fine to draw, the capillary ripples' included. Far off, every wave is in it.
- **The same alpha everywhere light leaves the sea.** The sun's lobe is GGX with Smith's
  height-correlated masking. The sky's reflection is one `sky_radiance` lookup, the reflected
  ray mirrored over the horizon and leaned off it by alpha/2 (the part of the lobe under it is
  shadowed by the waves). Fresnel is Lagarde's rough Schlick (F0 0.02, topping out at 1 − alpha)
  over n·v leaned the same way.
- **Body colour.** The deep colour, turning towards the scatter colour as the view grazes and
  over anything a metre or two behind the sea; a crest above the swell's height glows in the
  scatter colour when the eye looks towards the sun (forward scattering), through the share of
  the surface the reflection does not take.
- **Foam per pixel.** Cover (0…1) from the waves' fold, the lying patches and what stands in the
  sea is a threshold over value noise drifting with the wind and churned by a slow warp, with
  holes of burst bubbles near the eye (in two sizes, their rims pushed about by noise so none
  is a disc: as punched circles they showed from a swimmer's eye): fresh foam is a sheet, older
  thins into lace. Detail finer than a pixel gives way to its mean. Foam is lit as a matte white surface (albedo 0.85),
  as the PBR pass lights paint.
- **Where the sea meets her.** The depth prepass's depth is copied (`OceanGpu::copy_depth`,
  in the SSAO step) to a texture the sea reads: the lit pass has the depth as the attachment
  the sea writes. Where the opaque surface behind the sea lies within about 0.35–1.5 m of water
  along the view (the reach breathing with the swell) there is a band of foam; within 5 m the
  ripples are choppier.

## Consequences

- One depth copy a frame (screen-sized, Depth32Float) while a sea is drawn; the depth target is
  `COPY_SRC`. A probe's capture reads no depth: its sea has no contact foam.
- A deck a metre under the sea foams over too, seen from above: read as the sea washing over it.
- The ripples are skipped where a pixel holds them all (beyond some tens of metres), which pays
  for the depth read and the foam, drawn only where some lies.
- Every shader in `shaders/` is validated by naga on the CPU (`tests/shaders.rs`), new ones
  too, on its own or after `common.wgsl`.
