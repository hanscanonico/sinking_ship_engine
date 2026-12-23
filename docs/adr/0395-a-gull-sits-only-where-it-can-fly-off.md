# 0395 — A gull sits only where it can fly off

Status: accepted (2026-12-23)

Summary: A gull is set on a rail of hers only if no higher deck of hers lies over the first 10 metres outward of it (`gulls::open_out`): the rails of stairs' wells inside the Titanic and the steamer passed for rails at her side, so gulls sat below decks and flew up through flooded rooms when the water reached them; drawn only

Changes: 0162

## Context

Gulls sit on the rails `end_deck::side_rail` takes for her side: deck within, none just below
without. A stair's well through every deck passes that too. The Titanic's six gulls were set on such
rails, some 17 m under her waterline; a rail going under puts its gull up, so one rose out
of the water in the reception room, lit by the sun, and left through the ceiling.

## Decision

- **A perch has open air outward**: at 0.3, 1, 2.5, 5 and 10 m out from the rail no deck of
  hers higher than the rail's lies over the place.
- `side_rail` itself is as it was: what lies along her rails and her fenders use it as well.

## Consequences

- Each ship with gulls on her rails keeps as many as she had, on her open decks.
- Held by `a_gull_sits_and_flies_off_outside_her_rooms`, against her rooms and not her decks.
- The sim, digests, goldens and replays are unchanged.
