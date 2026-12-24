# 0472 — An eye leant at a wall leaves room for its hands

Status: accepted (2026-12-24)

Summary: On a listing ship an eye that leans at a wall is held 0.15 m off it at once, as before, and comes back to 0.32 m off it by 0.02 m a tick (`eye_hold::leans`, `leant`), so its own hands lie on the wall and not in it; the hold is drawn between ticks like the rest of the view; the sim unchanged

Changes: ADR 0459, whose hands on a wall were drawn inside it on a listing ship

## Context

The eye stands over its feet by the world's up, so 10° of list carries it 0.28 m toward the low
side. At a wall on that side it was held 0.15 m off: room for the camera, none for hands. The
steamer's engine room filmed so showed two cut-off sleeves and a wall filling the picture.

## Decision

- **At once**: never nearer than 0.15 m to what blocks sight, as before.
- **In time**: 0.32 m, less than the body's 0.4 m radius, so an upright eye never moves for it.
- **Between ticks** the hold is blended; it was the later tick's, whole.
- An eye that comes to another seat starts at that seat's own place, not eased from the last.

## Consequences

- Presentation only: no digest, golden or replay changes.
- A body's head (`crown_held`) keeps its own clearance.
