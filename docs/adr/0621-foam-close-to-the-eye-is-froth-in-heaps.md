# 0621 — Foam close to the eye is froth in heaps

Status: accepted (2026-12-31); revised by 0622 (the hem ends under the sea), 0624 (it has height and holes), 0628 (its bubbles are piled, no cells)

Summary: a swimmer sees the sea's foam as froth in heaps a thumb wide and less (`whipped` in `ocean.wgsl`), its small bubbles' domes a third as high and its wide bubbles only on the thin rims and two thirds as wide; the foam that clings to her plates is bent, each size of its noise turned from the last, and drains in crooked runs, where the noise's squares were seen; in a match only

Changes: revises 0616 (the bubbles, wall to wall, were scales), 0617 (the hem that clings to her)

## Context

Two faults were named in every review of the open sea, and both are worst where a swimmer's eye is, a hand from the foam:

- "A skin of cells", "lizard's skin", "bubble wrap". 0616 packs bubbles of nearly one size wall to wall, each a dome lit
  from one side: that is how scales are drawn. Between a bubble of 3 mm and a raft of a stride the foam had no shape.
- "Hard-edged white chips" along her plates. `clings` summed four noises whose lattices all stood upright on her, and
  enlarged their squares were plain to see: a picture of too few pixels.

## Decision

1. **Heaps between the bubble and the raft**: three sizes of noise, 23, 67 and 163 to the metre, bent and each turned from
   the last, 6 mm high. Only the widest creases: creased at every size, the foam was a maze. Creases are darker by 0.22.
2. **The small bubbles' domes are 0.35 of the wide ones'**, so that they are grain.
3. **Wide bubbles lie where foam is thin** and nowhere else, and are 6 cm of picture for 9: over thick foam they were
   plates.
4. **The hem on her plates** is bent by two sizes of sway, each size of its noise is turned, and there is one finer, seen
   within a pixel of 0.8 to 2.5 mm. Its runs bend with it.
5. **The slope of the heaps comes with their height** from one reading (`noise_climbs`), not from three.
6. **None of it in a film**, which has neither the near foam nor the hem.

## Consequences

- Judged against the build before, two reviewers, 16 moments picked beforehand as those where the two builds differ by
  0.4% of the picture or more, seven of them from views it was not tuned on: 27 of 32, realism 5.1 of 10 for 4.5. The bar
  was 24. One reviewer chose it all sixteen times and the other eleven.
- The build judged took the slope by three readings. The one kept takes one, and looked the same in five moments laid side
  by side; it was not judged again.
- They were not wholly blind. Both had seen among the last commits that sheets of thrown water were new, and took the foam
  on her plates for thrown water: that may have leaned them to it. Neither could say which row was which build.
- Timed at a swimmer's eye over foam, 1920x1080, alone, twice each: the sea's pass 5.01 ms for 4.87, the GPU's frame 10.51
  for 10.28. By three readings it was 5.28.
- Far off nothing of the sea changes; the hem along her waterline is a little finer.
- Tried and left on `attempt/splash-marks`: a sheet that falls strikes the sea and whitens it. It falls on wash already
  white, 0.0 to 1.3% of the picture changed, and there was nothing to see.
- The film: each of eight sea shots equals the build before, filmed beside it, to within 91 pixels (over 8 of 255).
- Left: foam is still thin film to both reviewers, with no thickness at its rims; what clings to her is one flat white; the
  swell at her side is one smooth dome. The clear turquoise windows they saw by the wash are the hem's fault: it has no
  lower end, and paints her white under the sea, down to her keel.
