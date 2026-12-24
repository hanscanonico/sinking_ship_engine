# 0476 — A swimmer holds itself off the wall it looks at

Status: accepted (2026-12-24)

Summary: A swimmer with no stick given, treading water or pinned by a current, has its own hands on the wall or side in reach that it looks at (`people::walked_at`); with a stick, only on what that is into, as before; a seat on its feet still stands by a wall with its hands down; the sim unchanged

Changes: ADR 0474, whose hands met a wall only with the stick into it

## Context

Filmed in the steamer's shaft tunnel, a 3.2 m/s current carries a seat up against her plating and
holds it there. With no key pressed its hands trod water inside the wall.

## Decision

- With no stick, a swimmer's way is where it looks; the rest is ADR 0474's: under 0.8 m/s, the
  wall within 0.55 m, and half of that way into it.
- Swimming off, or its back to the wall, it strokes.

## Consequences

- Presentation only: no digest, golden or replay changes.
- What holds a body short of a wall under the water, such as the shaft's casing, leaves the wall
  out of reach, and the hands tread water there.
