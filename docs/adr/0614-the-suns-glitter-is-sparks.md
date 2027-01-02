# 0614 — The sun's glitter is sparks

Status: accepted (2026-12-31); revised by 0615 (none near the eye), 0656 (the sparks' shape, strength and share)

Summary: near the eye the sun on the sea is bright points with dark water between them (`sparks` in `ocean.wgsl`), not a sheet of crumpled foil: a face that mirrors the sun is split into round bits, each lit for its share of the time, that share by how the face shines; the mean is kept where it shines, and far off they run together into the smooth glitter as before

Changes: extends 0167 (the sun's glitter), 0613 (what it left)

## Context

Each ripple the cascades draw is smooth to the pixel near the eye, and the sun is so bright that any
face turned near it is white: the faces joined into one creased metal sheet. In both builds of
ADR 0613's last review, both reviewers named this flaw first. A real face carries ripples of a few
millimetres, so at any moment only bits of it turn the sun to the eye.

## Decision

- The glitter is multiplied by `sparks`: a cell of 1.2 cm or 2.4 pixels, whichever is larger, blended
  between two sizes, holds one round bit that turns to the sun and away 0.5 to 1.6 times a second.
- It is lit for a share of the time that grows with the face's shine (0.6 at most) and is brighter by as much, so the
  mean stays: measured within 1% for shares of 0.04 to 0.45.
- Under a share of 0.04 it is not brightened further (`SPARK_DIMS`): at full strength the rare ones lay
  as dust on dark water. What light that drops is too faint to see.
- From 3 to 35 cm a pixel it gives way to the smooth glitter. A film keeps the smooth one.

## Consequences

- Judged blind against ADR 0613's build: 25 of 28, and 20 of 20 where the sun's path is in view (two of
  those ten views were the same picture). Realism 5.7 of 10 for 4.7.
- 0.06 ms of the sea's pass (2.25 ms for 2.19, 1920x1080, alone).
- Left, named again: the path has a gap between the near sparks and the far glare, and the ripples run too
  much one way.
