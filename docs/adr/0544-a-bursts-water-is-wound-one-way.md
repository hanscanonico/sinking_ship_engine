# 0544 — A burst's water is wound one way

Status: accepted (2026-12-25)

Summary: The thick body of water thrown in by a burst (`pour_body`) has all its faces wound one way round; each was turned by the normal of one of its corners, which in the creases between its lumps turned up to 2 % of them inside out, and undrawn they left a row of teeth along its lower side; a repair, not held to the 24 of 32

Changes: extends 0322 (its water is one thick body)

## Context

In the freighter's hold a burst's sheet showed a saw-toothed lower edge for a few frames at a time, a tooth to
each of its rings. It passed for the water below cutting it, but its faces, painted by whether they look at the eye,
showed the sheet going on past every tooth: the teeth were faces of its own that looked away.

`outward` turned a face over when it disagreed with its first corner's normal, which is a mean over the faces about
that corner. In a sharp crease the two disagree though the face is right.

## Decision

- `outward` is gone. Rings of corners about a line, each further or nearer, can only be wound one way.
- A test holds every face of it to look away from its middle, over two seconds of its lumps riding by, for three
  bodies. Before, 0.7 to 2.1 % of them did not; every one of those had been turned.

## Consequences

- The teeth are gone in the frames that had them. No face is added, so it costs nothing.
- Not blind reviewed: it is a hole mended.
