# 0632 — The water between the foam has fine ripples and mirrors by them

Status: accepted (2026-12-31); revised by 0633 (no mirrored ray is thrown, and the speckle at dusk is mended); extended by 0643 (from below too); revised by 0657 (how far off the near ripples go on)

Summary: in a match, where a pixel is under 1.2 to 4 mm of sea, a third sheet of ripples is laid 24 times smaller than the finest cascade and the second leans more (`fine_ripples` in `ocean.wgsl`), so the sun breaks into linked glints; the pale of water full of air falls to 0.55 there (`AIRED_NEAR`), for what is mirrored to show over it; a mirrored ray is thrown less by chance (`MIRROR_ROUGH`); what lies under the face is not bent by the new ripples (`finest`)

Changes: extends 0615 (its near ripples); revises 0625 (how pale its water is near the eye) and 0613 (what throws a mirrored hull, near the eye)

## Context

- **"Tinted gel", "dead".** By day the water between the foam was one matte teal, a fault named by the reviewers of 0630
  and 0631.
- **Painted by its parts first**, on the trawler's swimmer: its own colour was even and bright (a mean of 84 to 107 levels
  of 255 in its green and blue), what it mirrored dim (22 to 35), and its slopes near the eye soft blobs with no ripple a
  few centimetres wide.

## Decision

1. **A third sheet, near the eye only**, turned from the others, and the second made steeper with it. Farther off a pixel is
   wider than these ripples, and they fade.
2. **The pale is darker there.** At its full it drowned what the ripples mirror.
3. **The ripples that are drawn do what chance did**: a ray thrown by a random slope as well was grain.
4. **They shape what is mirrored, not what is seen through.** Bent by them, a swimmer's sleeve was in rags.

## Consequences

- Two reviewers, 16 moments on six ships by day and at dusk, picked by a script: **32 of 32**, realism 5.0 of 10 for 4.1.
  The bar was 24. Neither was shown a commit's title or a note. One said that its picks share a look, so these are not 32
  votes apart; both called the gain at dusk small.
- **It moves more**: from frame to frame the lower half of the picture jumps 3 to 8% more with the eye near the water, and
  no more than before farther off. The reviewers saw stills.
- **The speckle at dusk is not mended.** Where the barque is mirrored its grain is as it was in one place and 6% more in
  another. Four rays a pixel took off a tenth of it for 2 ms or more a frame; a third of the throw, 2% or less.
- Timed alone, 1920x1080, twice each: with a swimmer's eye the sea's pass is 5.61 ms for 5.42 and the GPU's frame 11.09 for
  10.91; at the tug's bow the frame is 7.65 for 7.63.
- The 25 looks did not change, and the film's eight sea shots equal those of the build of 0630 to the pixel, each in some
  pair of three runs.
- Left, by both: foam is cotton wool of one thickness; reflections at dusk are crumbs of orange and black; thrown water is
  a fence of spikes; the ripples lie on swells too smooth and round, in a mottle of teal and navy that does not follow them.
