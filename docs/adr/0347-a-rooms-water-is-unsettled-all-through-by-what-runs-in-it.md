# 0347 — A room's water is unsettled all through by what runs in it

Status: accepted (2026-12-22); extends 0312

Summary: A room's water is unsettled all through by what runs in it: columns open to one another share the root mean square of their flow and stir (`unsettle`), so calm water near a pour ripples and a shut cabin's lies still; a wave breaks white from a slope of 0.45; 51 of 64 blind; foam's relief, the whole mirror and water parted by a swimmer tried and taken back

Changes: extends 0312

## Context

Reviewers named, in both versions of every round since ADR 0331, water that reads as a wet or
varnished floor: the tug's engine room and the Titanic's court. It is not thin there: drawn by its
depth, it stands 15 to 50 cm in the one and 4 to 15 cm in the other. Its face was all but flat. The
GPU's ripples (ADR 0312) are raised by a column's own stir, squared, so a corner a few metres from a
door water poured in at lay as a mirror.

## Decision

1. **A room's columns share its unrest** (`unsettle` in `flood_ripples`): over the columns open to
   one another, the root mean square of flow and stir, from still at 0.1 to whole at 1.0 (the engine
   room as it floods stands at 1.0), gives each at least 0.7 of a stir. Walls part it, an open
   doorway the water stands over does not: a flooded corridor leaves a shut cabin's water still.
2. **A wave breaks white from a slope of 0.45, not 0.32** (`BREAKS`): the ripples this raises left
   scraps of foam in open water.

Only what the GPU's ripples run on changes; the field, and what it draws, do not.

Held to main by blind reviews as ADR 0253 asks, over the court, the corridor and the tug. Reviewers
were told, the same for both, that she is pitched, the depths, and how fast the water runs, and saw
six frames a thirtieth of a second apart. The first two gave 23 of 32, one short of the bar of 24.
Before any more was seen, two more were asked over other frames of the same films, all 64 choices to
count and 48 to pass:

| Reviews | Chosen over main | Where they saw a difference |
|---|---|---|
| first two | 23 of 32 | 16 of 18 |
| second two | 28 of 32 | 20 of 20 |
| **all** | **51 of 64** | 36 of 38 |

By scene: the tug 15 of 16, the court 12 of 12, wading in the corridor 13 of 20, the corridor by a
swimmer's eyes 11 of 16. Realism of ten, new and main: 5.6 and 5.1.

## Tried and taken back

- The mirror whole looked down on (`POLARISED` 1.0 for ADR 0223's 0.4): no pixel of the tug moved
  by over 24. Water looked down on mirrors 2 to 3 %, and little over it is bright.
- `NEVER_STILL` raised for all water: 0.08 showed nothing, 0.4 what is wanted, but in every room.
- Foam's relief deeper (12 of 32) and softer (15 of 32): main's is about right.
- Water parted by a swimmer, by its speed through the water and where it lies: 7 of 32 with too much
  foam, 15 of 32 with little. The faults it mends are true (stirs go by speed over the floor, and
  strokes land the way a body drifts, not the way it faces), but nobody saw it as better.

## Consequences

- `unsettle` takes 0.21 ms a level with every column of the window wet, three levels at most, where the
  water is built, off the frame's own thread. The shader changes by one constant. No frame was timed:
  the GPU was never free of other sessions' runs.
- All 19 looks are the same, pixel for pixel.
- No reviewer took any of it for footage. Named in both versions, and next: foam as a flat print with
  holes of one size, the smooth draped lip at the stair door, a wading man who leaves no wake, water
  too clear for a flooding engine room.
- Two faults named every time are mostly true water: the corridor's "steep hill" is level water in a
  corridor pitched 5.5 degrees, but for a wave of 30 to 60 cm at its end, and the foam that "jumps"
  passes a swimmer who goes against it.
