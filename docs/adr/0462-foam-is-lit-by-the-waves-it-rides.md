# 0462 — Foam is lit by the waves it rides

Status: accepted (2026-12-24); extended by 0494 (foam shines)

Summary: Her indoor water's foam was lit by the mesh's face alone, so a torrent's white lay as one even sheet over waves that are only in the ripples' field; its white is now shaded by the normal of those waves (`Face.wave`, no wrinkles in it) against a light ahead of the eye, aside and overhead (`FORM_AHEAD`, `FORM_ASIDE`), from half to one and a half (`FORM_LIT`), raised by `FORM_GAIN` to stay as bright on the whole; 24 of 32 blind

Changes: extends 0460 (froth near the eye drawn anew)

## Context

Drawn as grey clay, by its full normal, the flood in the corridor is sharp broken chop; by its mesh alone it is a
smooth ramp. Foam took its light from the second, and reviewers call it "a picture laid on the surface".

## Decision

- The light is not a lamp's own: it falls from ahead of the eye, as a corridor's lamps down its length do. It is
  the same for every room, and follows the eye as it moves about.
- Wrinkles are left out. With them foam's dark lines are pen marks, and it is greyer on the whole.
- Bubbles keep their own relief, and only foam on the field is lit so: thrown water and falls are as they were.

## How it was judged

Blind, two new reviewers a round, 16 pairs of whole frames each, against ADR 0460's build:

| | Won |
|---|---|
| By the full normal, from 0.3 to 1.4 | 17 of 32 (10 and 7): dirty grey foam, dark squiggles |
| By the waves alone, as bright as before (this) | 24 of 32 (13 and 11), realism 5.6 to 5.25 |

This is the bar and no more, and both reviewers called half their pairs or more too close to trust.
Three earlier shadings of foam lost or drew: none took its form from the ripples' waves.

## Consequences

- Foam past the ripples' field, which has no waves of its own, is up to 15% whiter by `FORM_GAIN`.
- Foamy water changes 1 to 5% more from frame to frame (tug, court, swimmer); calm water as it did.
- No cost was measured, over the corridor's wave (1600x900, two runs each, alone, the order swapped): the `clear`
  pass took 5.75 and 5.78 ms with it, 5.99 and 5.73 without.
