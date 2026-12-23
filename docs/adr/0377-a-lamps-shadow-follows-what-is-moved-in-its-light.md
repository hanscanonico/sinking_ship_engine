# 0377 — A lamp's shadow follows what is moved in its light

Status: accepted (2026-12-23)

Summary: A lamp's kept shadow is drawn again when a loose thing moves within its range and once as it comes to rest (`her_lights::stirred`, two lamps a frame, the longest waiting first); a chair pushed away left its shadow on the carpet where it had stood, and had none under it

Changes: extends 0255

## Context

A lamp's shadow is kept from frame to frame and drawn again only as its version is raised: as it
gains a shadow, as she turns, as it swings 2 cm. Nothing raised it for her loose furniture, wares
or crates, drawn into it since they became loose. Run through a row of armchairs in the Titanic's
lounge and their shadows stayed behind on bare carpet.

## Decision

- **`Stirred` reads the frame's two snapshots** and gives the places of the props moving, or
  drawn going over, and of those that stand otherwise than last shown, which is once as one
  comes to rest and once after a seek.
- **A lamp with such a place in its range waits to be drawn again**; `Lamps::sway` serves two a
  frame, beside the two it gives the lamps that swing: first those on the deck of what moved
  (within 3 m over it), then the longest waiting. A lamp's range goes through her decks, and in
  the Titanic's lounge some 30 lamps wait at once, most of them over or under it.

## Consequences

- While things slide in the eye's rooms, up to 12 more shadow faces a frame, as when her lamps
  swing. The cost was not timed: the GPU was shared.
- With many lamps in reach a shadow follows some frames late, and stands right at rest.
- Bodies are not among what stirs a lamp.
