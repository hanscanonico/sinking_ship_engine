# 0358 — Murky water is whole up to the wall

Status: accepted (2026-12-22); extends 0353

Summary: Murky water is whole up to the wall: looked through 25 cm further than it is there (`SILT_AT_WALLS`), a little shaded and its line better lit, so that it ends on an edge and not in a blur of the paint; a wall is told by `water_touch` at any depth, never by `lies`, which is nought in deep water; 30 of 32 blind

Changes: extends 0353

## Context

Every reviewer of the fouled water (ADR 0350 to 0357) named its line on the walls: a soft blur, no edge.
The edge was sharp; what lay beside it was not. Water is coloured by how far it is looked through, and at a
wall that is nothing, so the brown came up over some 30 cm from the green of the paint. Silt does
that too, but no reviewer took it for water: they saw the wall run on under a line drawn on it.

## Decision

**Before a wall, murky water is looked through 25 cm further than it is** (`SILT_AT_WALLS` in
`clear.wgsl`), so it is brown at the line itself. It is a painter's lie, for water as opaque as the
fouled only (by `STAINS`, ADR 0355).

- Shaded by up to 0.4 within some 5 cm of the wall (`SHADE_AT_WALLS`).
- Its bright line (`water_touch`) is lit 1.4 for 0.9 (`TOUCH_MURKY`).
- **A wall is told by `water_touch`'s way out of it, at any depth.** `lies`, the floor's, is worked out in
  shallow water alone and is nought in deeper: taken for "no floor, so a wall", it drew the contour of
  that depth as dark, hard-edged patches over open water. That version lost, 20 of 32: 2 of 10 seen
  from above, 13 of 16 through a wader's eyes.

Held to main by a blind review as ADR 0253 asks, in the tug, sixteen pairs to each of two new reviewers:
**30 of 32** (15 and 15), the bar being 24. Both saw no difference in the same five pairs, so ten of the 32
are coin tosses, eight of them won; every pair in which either saw one went to the new water. Realism
of ten, new and main: 5.4 and 4.8. Both called the line by the door too bright and even for a dark
room; its added light was then cut from 1.4 to 0.5, which was looked at, not reviewed.

## Consequences

- Named by the reviewers, and next: foam as a flat picture; the brown as soft cloth where it should
  mirror the walls and stairs, broken by its waves; the damp band over the line with drips that repeat
  and do not follow the water.
- `water_touch` takes no neighbour off the frame: there it read a wall out of the floor, and main drew a
  bright line on the frame's last row in the freighter's engine room. That row is all that changed over the
  tolerance in the 19 looks (`freighter-flooding`, 30 px, accepted). A fainter one is left, of `lies`.
- No frame was timed; no texture is read more than before.
