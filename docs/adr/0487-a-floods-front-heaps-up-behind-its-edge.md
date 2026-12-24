# 0487 — A flood's front heaps up behind its edge

Status: accepted (2026-12-24); extended by 0498 (it runs on in tongues)

Summary: Near the eye a tumbling front's mesh stands up to 16 cm over its own slope in lumps, highest a column behind its edge (`NOSE_*`, `nose_at` in `clear.wgsl`), and its foam runs on up to a wall instead of fraying before it; 25 of 32 blind, on two fast fronts

Changes: extends 0484 (a front is foam to its edge)

## Context

White to its edge, a fast front was still a straight ramp down to the floor: the field's columns slope to nothing
over a quarter of a metre, and every review called it a sheet or a rug slid over the planks.

## Decision

- The vertex shader lifts the fine mesh by how much of a front a corner is (0484's mark) and by two sizes of
  noise that move on. The mark is a mean of the columns round a corner, so it is nothing at the edge itself and
  whole a column behind it: a bank with a low toe, and the edge stays where the water's own depth puts it.
- It is not held to a share of the water's depth, as waves are.
- By a wall a front keeps its foam and has no clear bright line of touch: with height, the strip of clear water
  that `WALL_FRAYED` leaves looked like the side of a sliced loaf.

## Tried and lost

The dry column ahead marked too, to lift the edge itself: the edge came on as a flat ledge, in steps of a column.

## How it was judged

Blind, two new reviewers, 16 pairs each against main: 25 of 32 (13 and 12), realism 5.7 to 5.0. Before the foam ran
on to the wall it had the same 25 of 32 from two others, both of whom named the sliced side. Every pair was a
window on one of two fast fronts: it says nothing of other water.

## Consequences

- Only within 3.5 to 5.5 m of the eye, where the mesh is fine: farther off the front is as flat as it was.
- By the right wall the heap can still end as a rolled carpet does, with small dark holes in its foam.
- A dark spike in the middle of one corridor's front is as it was.
- An orange line, a door's trim mirrored, shows a little plainer on the water behind the front.
- The front does not roll: nothing curls over or falls.
- No cost seen over the noise: the `clear` pass took 6.22 and 5.79 ms with it, 5.77 and 6.08 without.
