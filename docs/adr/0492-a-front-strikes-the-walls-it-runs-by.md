# 0492 — A front strikes the walls it runs by, and runs on over what it meets

Status: accepted (2026-12-24)

Summary: A flood's front slaps the walls it runs by as hard as it tumbles, however shallow (`FRONT_SLAPS`, `FRONT_PILES` in `flood_spray.rs`), a film under 1.5 cm has no bright line where it touches them (`TOUCH_DEEP` in `clear.wgsl`), and a front runs on over thin water that does not run with it (`FRONT_OVER`); the first two 30 of 32 blind, the last a repair

Changes: extends 0418 (walls slapped and wet) and 0490 (a front's foam is whole)

## Context

Where a front met a corridor's wall it ended in a clean slanting cut, with a pale wire down the skirting ahead of
it. A wall's splash was scaled by depth, and a front is 1 to 5 cm deep there, so it threw next to nothing; the wire
was the bright line all water has against what it meets, on a film of millimetres.

Both reviewers of this change found a worse fault, in main as well: from one frame to the next the right half of a
front's foam vanished. Printed, the water there was two sheets that met, the one 10 cm deep, the other 2 cm and
running against it. A front was one only over a dry floor, so it ended as they touched.

## Decision

- A front's column beside a wall throws as hard as it tumbles, at the pace of its edge: softer, a clump comes in one
  column of several, and by then the front has gone by.
- The touch line comes in over 1.5 to 6 cm of water.
- What lies before a front counts by its depth against the front's bank: up to a quarter, as dry; from two thirds, no
  front. Water that runs with it is its own, and is none of that.

## How it was judged

Blind, two new reviewers, 16 pairs each against main: 30 of 32 (15 and 15), realism 5.8 against 4.8. Half the pairs
were of a view not used to tune it, and it won 14 of 16 there. Both lost pairs are the frames of the vanishing foam,
where the wall's drops were left hanging by themselves. Every pair is of one flood, in one corridor: in the
freighter's hold the splash changes nothing, as crates are no wall to the water.

The vanishing foam was mended after that review, as a plain fault, and judged by eye: it holds there, and the hold,
the court and the deep water of the corridor were looked at for harm.

## Consequences

- The splash can look placed: about as strong at both walls at once, in flakes much of a size.
