# 0167 — The sea seen into, mirroring, and stirred by what moves in it

Status: accepted (2026-12-17); revised by 0168, 0171, 0420, 0613 (the foam's picture, what is mirrored); extended by 0540 (white heaps fall in), 0614 (the glitter is sparks), 0615 (seen from in it); extended by 0640 (what breaks falls)

Summary: The sea seen into, mirroring, and stirred by what moves in it: a pass of its own after a copy of the frame (refraction, light lost by the metre, the screen and her side mirrored); waves solved on the GPU round the eye from bodies, wreckage and splashes (`SeaStir`, `wakes.wgsl`); one foam picture for the sea and her water inside; her glow in a streak a port

Changes: revises 0030 (wakes' rings), 0033 (the sea's shading), 0042 (her glow's glint), 0048 (the contact foam), 0049 (ice under the sea), 0159 (its foam and its bend), 0161 (the lens's drops, the face from below)

## Context

The sea was an opaque face with a white outline round whatever stood in it. It showed nothing
under it and mirrored only the sky; a swimmer left painted rings. Inside her, the refracted view
broke into copied rails and hard seams, the foam was a milky swirl, and the drops on the lens
looked like coins. At night, close to her side, her glow (ADR 0042) washed the water to one pale
sheet, for it treats all her ports as one tube of light.

## Decision

1. **The sea has a pass of its own, after a copy of the frame's colour.** It sees through its
   face (refracted, the light lost by the metre down and back, caustics) and mirrors what stands
   over it: the screen traced first, else her side worked out from her lines.
2. **What moves in the sea makes waves in it** (`wakes.wgsl`): a height field solved on the GPU,
   640 texels of 10 cm square round the eye, 60 steps a second, its waves running at their true
   speeds by a 13 by 13 kernel (Tessendorf's iWave). Bodies, strokes, wreckage, splashes and boils
   are `SeaStir`s, 48 at most; her side throws the chop back. It makes and carries its own foam.
   It is presentation only: the sim and the CPU's height of the sea know nothing of it.
3. **One foam picture** (`sea_foam.rs`, 512 texels, built at load) says how late each spot of foam
   thins away, so cover is a threshold: a sheet when fresh, lace as it goes. The sea and her water
   inside both read it.
4. **The contact outline is gone**: a thin broken line stays where the face meets something.
5. **Her water inside bends the view only by its ripples**, not by the steady shift of a level
   face, which threw the view off the screen. The lens's drops never fold the picture.
6. **Her glow's glint breaks into a streak under each port** near her, and runs together with
   distance into what ADR 0042 drew. The streaks are evenly spaced, not at her ports' own places.
7. Ice under the sea needs no case of its own any more: it is seen through the face like the rest.

## Consequences

- The kernel must be fitted over the whole square of the grid's waves. Fitted along three
  directions it answered below 0 at the corners, and the field blew up into a lattice of foam;
  `a_step_is_stable_at_every_length` now holds every pair of wave numbers.
- The wakes end 32 m from the eye; past that, the skirt of ADR 0048 stands for them.
- What is off the screen or hidden is neither seen through the sea nor mirrored in it, but for
  her side.
