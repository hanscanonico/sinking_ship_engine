# 0308 — Hand over hand clear of her walls, and the eye ducked under less than a crawl's room

Status: accepted (2026-12-21)

Summary: A seat hand over hand on her deck takes no step that leaves its body in her wall (only its middle was held: it went in a radius and was thrown out letting go), and the eye ducks on under less than a crawl's room, to `SQUEEZED_EYE` 0.25 m; eyes in a solid 78 to 16 over 1,920 matches

## Context

The soak checks every seat's eye against her solids each tick (ADR 0054, 0079). Over 1,920
matches it found 78 eyes in a solid. They came down to two causes.

- **A seat hand over hand went into her walls.** Holding on to a rail on her steep deck
  (ADR 0106), a seat moves along the hold at `hang_speed`. That step was stopped only by a
  line from where its middle stood to where it would stand: a wall held it once its middle
  reached the wall's face, a whole body's radius in. Letting go, her contacts threw it 0.4 m
  out. This is the steep end of a match, where every seat left is holding on.
- **The eye stopped ducking at a crawler's height.** `CRAWL_EYE` (0.5 m) was the floor of
  every duck, as the lowest space the sim lets a body into is 0.8 m. It lets one into less
  in two places: on a stair's low side under a floor's edge (the steamer's stairs out of her
  double bottom, which ADR 0079 named and left), and under the low end of a stair.

## Decision

- **Hand over hand, a step that would leave the body in her is not taken.** The seat is
  tried where the step would stand it; a contact of hers deeper than 0.05 m (what a body at
  rest by a wall has) that the step goes into holds it where it is. Along a wall it goes
  on. Props are not asked: they give way.
- **The eye ducks on under less than a crawl's room**, to `SQUEEZED_EYE` (0.25 m): what is
  a step up or less is stood on, not ducked under, so no duck asks for less. A crawler's
  eye still stands at `CRAWL_EYE` where it has the room.

## Consequences

- Eyes in a solid over 1,920 matches: 78 to 44 by the duck alone (the sim untouched, the
  same matches), to 16 with the step held. What is left is one or two each of a dozen
  places.
- Seats thrown (the soak's count) 12,855 to 12,792. Bots stuck 31 as before; seats out
  14,588 as before.
- The contact probe finds what it found, 476: it walks, it does not hold on.
- Two tests: hand over hand on her deck a seat stops a body's radius from her wall and
  letting go throws it nowhere; under 0.7, 0.6 and 0.56 m the eye ducks under a crawler's
  and is clear.
- Not seen in the game.
