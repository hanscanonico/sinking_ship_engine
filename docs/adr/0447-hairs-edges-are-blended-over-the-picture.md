# 0447 — Hair's edges are blended over the finished picture

Status: accepted (2026-12-24); revised by 0548, 0550

Summary: brows, lashes and hair in locks (`Hair::sheer`, `Hair::locks`) are drawn twice: what covers most of a pixel in the opaque passes, the rest blended over the finished picture at the start of the see-through pass (`fs_fringe`, `HAIR_CORE`), instead of cut out by a noise that changed each frame; roots on the skin as streaks, not dots

Changes: revises 0039 (hair cut out by a dither), extends 0400

## Context

Hair was cut out of each pixel by a noise that changes each frame, for TAA to make a mean of. Close
to the lens, where the film stands, that mean was never reached: brows and lashes were crumbs, loose
strands beside a cheek were dotted lines, and the depth under them came and went from frame to frame,
so the lens blurred a head's outline in and out.

## Decision

1. **A hair's middle is solid, its edge is blended.** The opaque passes draw only what covers at
   least `HAIR_CORE` (0.7) of a pixel, with no noise. `fs_fringe` lays the rest over the finished
   picture as the see-through pass begins, by how much of the pixel it covers, tested against the
   depth and writing none.
2. It tells its own motion where it covers more than `HAIR_MOVES`, so TAA follows a strand and not
   the wall behind it.
3. It is left out of the mirrors' pictures and the rooms' probes, where nobody can tell.
4. **Hair's roots on the skin are streaks along the hair**, uneven, not a grid of dots.

## Consequences

- It is so in a match too, for everyone's brows and lashes; short hair and beards are as they were.
- One more pipeline and one more draw a head near the eye; its cost is the step `clear: hair` of
  the GPU's profile.
