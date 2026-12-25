# 0153 — Two rooms' light runs together across a seam

Status: accepted (2026-12-15); revised by 0442 (which faces a seam lights), 0451 (how far its blend reaches); extended by 0518 (a doorway, for water)

Summary: Two rooms' light runs together across a seam: a seam carries a blend (its length, 1 to 3 m); within it a face takes the mean of the two rooms' bounce by its nearness to the seam and the far room's openings onto the open air, so no line crosses floor, deckhead and walls where a lit part of a room meets a dark one; `pbr` validated in a test

Changes: revises 0045 (a face lit by one box alone), 0152 (the line left across the reception room's deckhead)

## Context

Each face indoors takes its daylight from the one room box holding it (ADR 0045): that box's
bounce, the same all over it, and its own openings. ADR 0152 opened boxes onto each other
where no wall stands between them, so a dark part of a room got a share of the lit part's
light. The share is one bounce through the seam, about a fifth of the lit part's own, so the
light still stepped at the seam: a straight line across floor, deckhead and walls.

It showed most with her lamps low. In the owner's Titanic match of 2026-12-15, once her power
began to fail (08:17 on), her galley and pantries stood half white with day and half lamp
red, cut along the lines where their rectangles meet (09:15, 11:18, 11:54); with her lamps
out (09:03) a lit square stood in a dark saloon. By day the same line crossed the reception
room's deckhead (left as it was by ADR 0152) and a deckhead on the steamer.

## Decision

1. **A seam carries a blend** (`Aperture::blend`, `room_daylight::Opening::blend`): the metres
   either side of it over which its two rooms' light runs together. A seam's is its length,
   held to 1 to 3 m. A doorway, a pane and a deck's opening have none: a wall stands round
   them.
2. **Near a seam a face is lit by both rooms** (`rooms.wgsl`). Its weight for the room past
   the seam is 1 on the seam and falls to 0 at the blend from it; past the seam's ends a
   metre counts three, so a wall standing in its line keeps its own room's light.
   - The bounce is the two rooms' mean by that weight: on the seam, half of each from either
     side, so it no longer steps.
   - The room past the seam's openings onto the open air light the face by the same weight;
     the seam's own light, which stood for them, fades as the weight rises.
   - A room met across several stretches of one seam counts once.
3. The uniform keeps its size: the blend, the room past the opening and whether it gives onto
   the open air ride in the spare fourth floats of the opening's three vectors.
4. `pbr`, the lit pass's shader, is parsed and validated in a test: a reserved word in
   `rooms.wgsl` first showed as a crash at start.

## Consequences

- The lines are gone at the six moments above and on the reception room's deckhead: light
  falls off over 3 m either side of a seam.
- Where three rectangles meet, each pair blends by its own seam, so a small step can stay at
  the corner. A doorway's threshold still steps, behind its frame.
- Frame time at three indoor moments of the replay, RTX 5070 Laptop, 1600×900: 10.6 → 11.2 ms,
  15.5 → 15.8 ms, 13.3 → 13.6 ms.
- Two looks shots change: a line across a deckhead on the steamer becomes a gradient, and
  the room past the Titanic's smoking room door is lit a little otherwise.
