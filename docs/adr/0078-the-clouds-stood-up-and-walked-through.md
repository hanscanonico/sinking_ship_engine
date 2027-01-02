# 0078 — The clouds stood up and walked through

Status: accepted (2026-12-10); revised by 0158, 0658 (how a low sun lights them)

Summary: The clouds stood up and walked through: the layer's cover as cumulus in a 900 m slab (`cloud_volume`), walked in an 800×450 view of their own by the air step and read by the sky; the mirrors keep the flat layer

Changes: revises 0035 (item 4: the sky's clouds no longer the 2.5D layer)

## Context

The clouds were a flat layer (`common.wgsl: cloud_layer`, ADR 0035): the eye's ray met a plane
at `Lighting::cloud_height`, a noise there said how thick the cloud was, and one closed form
lit it. From her deck that reads as a painted ceiling. A cloud had no side: none was lit on
the face turned to the sun and dark on the other, none stood in front of another, and toward
the horizon they thinned to streaks, where real cumulus pile up into a wall. The sky is half
of what a player on deck sees, and all of what the outside view shows over her.

## Decision

1. **The layer's cover stood up** (`cloud_inside`). The same noise (`cloud_mass`, the layer's
   before its smoothstep) says how far up a column of cloud stands in a slab `CLOUD_TALL`
   (900 m) deep over `cloud_height`: flat under, domed over (`mass − (h / 0.75 CLOUD_TALL)²`),
   leaning downwind as it rises. The sea's mirror, her panes and the clouds' shadow on the sea
   still read the flat layer, which is the same clouds seen from under.
2. **Their faces worn** (`cloud_worn`): three octaves of a creased noise, moving with the
   wind, carve the faces within `CLOUD_WORN` of the surface, more at the top than at the flat
   base. Inside, a cloud is as thick as the layer says (`CLOUD_FIRM`).
3. **The eye's ray walked through the slab** (`cloud_volume`): strides of at most 400 m in
   clear air (three octaves say when a face may be near), then steps a quarter as long; the
   first face met is found by three halvings, so a silhouette is not combed by the steps.
   Each ray starts a share of a step in, by a 4×4 Bayer pattern turned each TAA frame, which
   TAA sums. At most 112 steps, and the walk ends once 3% shows through.
4. **Lit as the layer was, with their own shade**: the sun at the slab's middle
   (`air_sun_at`), through the cloud toward it (two taps, 120 m and 400 m sunward), by the
   same octaves of scattering (`cloud_scattered`); the sky's SH, less at their bases and
   inside; a lit ship's glow under them at night (ADR 0042), once a ray.
5. **Walked in a view of their own** (`atmosphere.wgsl: clouds`, the air step's "air: clouds"):
   a compute pass over an 800×450 target (`CLOUD_VIEW_SIZE`) whatever the screen's size, their
   light over the sun's as the sky tables hold theirs, and how much shows through. A texel
   none of whose screen pixels see the sky (the prepass's depth) is not walked. The sky
   (`sky.wgsl`) reads the view filtered (`cloud_seen`, frame binding 37). A room probe's faces,
   which the view is not of, still see the flat layer; with no cloud cover the pass is not run.

## Consequences

- Measured on the Titanic's boat deck at 1600×900 (RTX 5070 Laptop, `SHOAL_PROFILE=gpu`):
  walked in the sky's own fragments the clouds cost 3.3 ms a frame against the flat layer's
  0.11 ms; in their view 1.05 ms ("air: clouds"), the sky itself 0.03 ms. The cost no longer
  grows with the screen's size, and falls as she fills the view.
- The view is coarser than the screen: at 1600×900 a texel is two pixels, at 4K nearly five.
  Clouds are soft and far, and their faces move slowly; an eye turning fast sees a cloud's
  edge stepped for the frames TAA takes to settle.
- The mirrors (the sea, her panes) show the flat layer, so a cloud's reflection has its
  footprint but not its sides. On a rough sea this does not show.
- Every look with sky in it moved; the baseline is retaken with this change.
- A sampled texture more in the frame group: a lit fragment holds 18, the transparent pass 20
  (`gpu::SAMPLED_TEXTURES_PER_STAGE` is 32).
- `bayer4` moved from `screen.wgsl` to `common.wgsl`.
