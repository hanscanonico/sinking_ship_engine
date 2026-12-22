# 0230 — A falling seat hangs only where nothing stands under its hands

Status: accepted (2026-12-18)

Summary: A falling seat hangs only where nothing stands under its hands: a Grab press catches a railing or deck edge only where no stair or floor lies beside it between the hands and where the feet would hang (`HangHolds::clear`), and hand over hand stops where the next spot is not clear; a seat no longer hangs through a stair and comes down sealed in the pocket behind it

## Context

A Grab press falling catches a railing or an open deck edge in reach and hangs by it, feet a
body's height under its hands (ADR 0106). An edge counted as open with no surface within a
step of the hands just past it. A stair or a floor further down than a step but nearer than a
body's height passed: the seat hung with its legs through it.

On the trawler a bot shoved off the working deck into a stairwell caught the deck's edge, hung
through the stair, went hand over hand along the edge to where another deck lies over it, and
came down in the pocket behind the stair's head, a body wide and walled all round. It stood
there until the sea took it (trawler, seed 49, seat 7, tick 4607). A player's Grab does the same.

## Decision

1. A falling seat catches a hold only where nothing it could stand on lies beside the hold
   between its hands and where its feet would hang (`HangHolds::clear`): elsewhere it falls on
   and lands.
2. Hand over hand, a hanging seat stops where the next spot is not clear.
3. A seat on its feet holding a railing is as before: it stands where it is.
4. The trawler's pocket stays: nothing walks or hangs into it now.

## Consequences

- Distinct bots stuck over 960 matches (the five small ships, 8 seats, seeds 1 to 192): 77
  before, 67 now; on the trawler 27 to 16. No panic, no hard finding.
- In the match that showed it the bot catches the stairwell's railing, pulls up and plays on.
- The reference's goldens are untouched (it has no hang). Of the bots' own, the survival
  transcript and the soak's digests are rewritten: bots catch fewer edges.
- A seat may still be put under a stair's low end by a shove along the floor: the soak's
  eye-in-solid findings there are as they were (124 before, 130 now).
