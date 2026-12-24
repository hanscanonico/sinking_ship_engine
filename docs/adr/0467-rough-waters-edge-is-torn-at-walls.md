# 0467 — Rough water's edge is torn at walls

Status: accepted (2026-12-24)

Summary: Where beaten water runs along a wall its drawn edge is torn by up to 9 cm of look before the wall, in two sizes of moving noise (`EDGE_TORN`, `EDGE_RUNS`, `EDGE_TORN_BY` in `clear.wgsl`), for the clean line it met it in; on flat faces alone (`EDGE_FLAT`), and never round a body; 29 of 32 blind, on windows along the walls

Changes: extends 0418 (walls slapped and wet)

## Context

Reviewers call the water's edge "a cut sheet laid against the panelling", and along an open door "cut in little
steps". Painted, the water is where it should be: a door's frame is built up in layers, and a clean waterline
jumps from one to the next. The "pale slit" there is water seen through the hinge's gap.

## Decision

- Slow water keeps its clean edge: torn beside a rail it read as nibbled.
- Looked for 16 pixels round, a face that strays from its plane by over some 2 to 5 cm is not torn: over a
  post's edge and a hinge's gap it left holes and loose white bits, which both reviewers named.

## How it was judged

Blind, two new reviewers, 16 pairs of windows at the film's own size, along the walls where running water meets
them: 29 of 32 (15 and 14), realism 5.9 to 5.0. Along plain walls it won all 20; at the door's edge 9 of 12.
The flat faces' test came after, for the faults they named, and was judged by eye.

## Consequences

- At the foot of an open door the edge still goes in steps, with a loose white dot in some frames.
- Four more looks at the scene's depth, for the few pixels within 9 cm of a wall.
- No cost seen: the `clear` pass took 5.43 and 5.48 ms with it, 5.89 without (one run only; runs of one build
  differ by up to 1 ms).
