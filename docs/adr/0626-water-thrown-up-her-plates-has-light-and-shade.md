# 0626 — Water thrown up her plates has light and shade

Status: accepted (2026-12-31); revised by 0627 (its runs farther off, and the line at the sea), 0629 (what clings is a picture, its runs are gone), 0630 (its colour)

Summary: the foam on her plating is white on its tops and a shaded blue in its dips (`foam_clung_stands` in `sea_wash.wgsl`, `CLUNG_DIPS` in `pbr.wgsl`) and stands off her by 2 to 10 mm, it thins to a see-through film toward its top, and close to the eye the water running down over it is in threads a few millimetres wide; in a match only

Changes: revises 0617 (the foam that clings to her) and 0622 (how far it stands off her)

## Context

Both reviewers of 0624 and both of 0625 named it second among the worst faults: "a flat, cut-out white or beige patch stuck
to the plate, streaked like fur or flame", "with blurred vertical bars for run-off".

Its white was one number, how much foam there is, and close to the sea that is nearly all there can be: little but a
fine grain differed from one point to the next, in its white or its height, so the sun and the sky had next to nothing to
shade. Its top
was cut by the same hard step as its foot. A run was 3 cm wide with soft edges, which is a blurred beam to a swimmer whose
eye is by the plate.

## Decision

1. **What it is torn by shades it**, kept apart from how much there is: a dip is half as white as a top and bluer, and the
   height by which it is lit goes by the same.
2. **Its edge softens and its white halves toward its top**, so the plate shows through it.
3. **A run is parted into threads** on two sizes, 4 and 2 mm, where a pixel is under 2.4 mm; past that it is what it was.

Tried and dropped: drops that stand on the plate past its top. They were lumps of dough.

## Consequences

- Two reviewers, 16 moments, picked by a script as those of the 16 scenes that differ most, on four ships by day and dusk:
  **31 of 32**, realism 5.3 of 10 for 4.7. They saw the branch's name, notes on earlier rounds and titles of commits, and
  said nothing told them which row was newer. From a deck the difference is small: six pairs each were near draws.
- Timed alone, 1920x1080, twice each, the GPU's frame is 11.34 ms for 11.29 with a swimmer's eye, and 7.81 for 7.81 at the
  tug's bow.
- From frame to frame its pixels jump up to 4% more, by the trawler's bow from a swimmer's eye.
- No look changed. Of the film's eight sea shots five equal the build before to the pixel, and three differ in 666 pixels at
  most, less than two runs of one build do.
- Left, named by both: it is still a sheet in the plane of her plates, combed one way "like fur" close to, where a real
  splash leaves her in ropes and drops; and it meets the sea along a clean line.
