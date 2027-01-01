# 0643 — The sky from in the water breaks on ripples

Status: accepted (2027-01-01); revised by 0644 (by what the drawn is seen through the face)

Summary: seen from in the sea, its face leans by her wash and, near the eye, by the ripples finer than its cascades (`fine_leans` in `under_sea.wgsl`), as it does from above, where it had the cascades alone and lay bare; the edge of the sky's window, past which the face mirrors the water, is the whole mean over its width (`thrown_back_over`), no longer six looks that stood as six bands, and a third as wide where the ripples are drawn, so the sky breaks into glints there

Changes: revises 0615 (how the window ends, what the face leans by); extends 0632 (from below too)

## Context

- Two blind reviewers of ADR 0642 named the same fault first or near it: the sky from in the water stood in flat khaki or
  grey bands, each with a contour, like a map, and the water beside it was bare.
- **The bands were six looks.** How much the face throws back jumps at the critical angle. Its mean over the ripples too
  fine to draw was taken from six cosines, and each of the six had its own edge.
- **It was bare because it was not told.** From above the face leans by the cascades, her wash and two finer sheets of
  ripples near the eye. From below it leant by the cascades alone, blurred to 3 cm.

## Decision

1. **The mean is worked out, not sampled.** Past the critical angle what gets out grows as the root of the cosine's way
   past it, times something smooth; the root's mean over a width is exact. It is within 0.02 of 2,000 samples.
2. **The face leans from below by what it leans by from above**: her wash's slopes, and the two sheets, whose numbers
   are told once (`CROSSED`, `FINE_SMALL`, `FINE_LEANS` in `sea_wash.wgsl`).
3. **The window's edge is as wide as what is not drawn**: 0.09 of a cosine far off, 0.03 where the ripples are.

## Consequences

- Blind, two reviewers against the last build merged, 16 unseen pairs, the bar of 24 of 32 set beforehand: 32 of 32,
  realism 5.80 for 3.14.
- With the eye under the sea the upper half of the frame changes by 19% more from frame to frame, 89% in the scene most
  changed: ripples and glints that go by, where the water was bare. Looked at frame by frame there, none blinks.
- It costs about 0.2 ms of the GPU with the eye under the sea: the pass takes 6.27, 6.27 and 6.23 ms for 6.01, 6.05 and
  6.04, alone at 1920x1080. With the eye over the water none was found.
- The 25 looks are the same, and the film but for rounding.
- Named by both reviewers now, and not mended here: foam from below is lit as if from above; each glint is of one tone
  with a thin outline; her side seen through the face falls into crumbs, where it should bend in bands.
