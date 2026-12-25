# 0484 — A flood's front is foam to its edge

Status: accepted (2026-12-24); revised by 0487 (it heaps up behind its edge); revised by 0490 (whole in a wide room too); extended by 0503 (it trails its foam)

Summary: The mesh marks a tumbling front's columns by a stir past 1 (`flood_spray::front`), and there the foam near the eye is as thick as it gets, in its own picture, to within `ROLLS_FOOT` of the edge, which lies in its own shade (`ROLLS_*` in `clear.wgsl`); 32 of 32 blind, on two fast fronts

Changes: extends 0470 (a front brings its froth) and 0477 (it tumbles)

## Context

Behind the drops it throws, a fast front still ended in places in 10 cm of bare green water with a clean edge:
reviewers called it a sheet slid over the planks. The froth of 0470 comes with the water that fills a column and
by the ripples' own `front_at`, and both leave stretches of an edge bare.

## Decision

- A front is told apart by its columns, not by the pixel: a stir of 1 to 2 is how hard it tumbles. All that read
  stir hold it to 1, and the mesh holds what is not a front to 1.
- There foam's amount is at least `ROLLS_WHITE`, before the rafts and the veil are read, so that it has the same
  lumps, holes and relief as the foam behind it.
- White begins at the edge rather than 10 cm in (`LIP_BARE` stays for slower water), and the last 3.5 cm are
  darker, as the foot of what stands over a floor is.
- How far back the edge lies is worked out by a front's usual slope: a triangle's own leaps at its sides.

## Tried and lost

11 of 32, against main: a lip of cloud with white clots of noise, its edge in tongues. By the eye it was a flat
grey blur, and the tongues bit slots and a spike in thin water. Marked by the pixel's speed and slope, it showed
the mesh's triangles as tiles. Clots carried by speed times clock shear to grain within minutes.

## How it was judged

Blind, two new reviewers, 16 pairs each against main: 32 of 32 (16 and 16), each by about a point or less. Every
pair was a window on one of two fast fronts, where the builds differ most: it says nothing of other water.
Realism 5.9 against 4.9: they prefer it, and do not take it for real.

## Consequences

- The front has no body yet: it is still a sheet, whiter.
- Small dark holes in the foam show near the right edge in one corridor for a few frames, like a perforated sheet.
- A dark notch in the middle of the first corridor's front is as it was.
- No cost seen over the noise: the `clear` pass took 6.11, 6.88 and 5.78 ms with it, 5.72 and 6.40 without. What
  marking the columns adds on the processor was not timed.
