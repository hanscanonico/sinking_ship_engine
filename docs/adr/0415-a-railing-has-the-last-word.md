# 0415 — A railing has the last word when a box presses a body

Status: accepted (2026-12-23)

Summary: When a loose box presses a body on its feet at a wall, the wall's push back ends at the railings that hold the body (`BodyHold::walled`), as it does when the body walks: it was put into the railing on its other side, and out of it again the next tick; ours only, the reference's rules keep theirs

Changes: extends 0329 (how far a body is put in a tick)

## Context

The soak's `shaken` (ADR 0409) found bodies on the tug's deck, standing with no key pressed, moved
6 to 10 cm to and fro every tick. They were between her outside stair and her bulwark's railing,
0.7 m apart, narrower than a body, with a loose box against them. When it walks a body is put out of
walls, then out of railings, so the railing decides. When a box presses it, only walls were asked:
the stair put it 10 cm into the railing, the next step's walk put it back, and so on for as long as
the box lay there.

## Decision

- After the walls have pushed a body a box presses, the railings that hold it push it back, whole.
- By `foot_round`, ours only. In the air and swimming as before.

## Consequences

- Both of the tug's matches, played the same up to the shake and with the rule from there: the body
  stands still from that tick on.
- Tried and taken back: half of any push that comes from two sides at once. It looked to cure 36 of
  44 fast shakes, but the matches had only gone another way long before them. A cure for a shake is
  judged with the rule put on a few ticks before it.
