# 0453 — What is drawn nears its seat no faster than a body is put

Status: accepted (2026-12-24)

Summary: The ease after a throw or a lift (`view::ThrowEase`) closes on the seat by 3 m/s at most, the 0.1 m a tick the sim puts a body out by: a swimmer set a metre up reached 6 m/s on screen; presentation only

Changes: extends 0279 (the ease after a throw) and 0375 (the same, up and down)

## Context

Over 3,840 matches the soak counts 4,064 seats lifted, about one a match, nearly all swimmers set
onto a rail's top, a roof or a deck's edge in the one tick. The sim leaves them so (ADR 0375), and
what is drawn eases after them. That ease shares out what is left by a time of 0.15 s, so it goes
the faster the longer the move: 1.8 m/s for 0.3 m, 6 m/s for a metre. Nearly a third of the lifts are
of 0.8 m or more.

## Decision

- **What is drawn nears its seat by `THROW_SPEED` at most**: `Movement::PART_STEP` a tick, 3 m/s. A
  long move is taken evenly, and its last 0.45 m eases as before.
- A move under half a metre, and every step on her stairs, is drawn as it was.

## Consequences

- A swimmer set 1.05 m up is drawn there in about half a second, never faster than 3 m/s, at 30, 60
  and 240 frames a second (`a_swimmer_set_a_metre_up_is_drawn_no_faster_than_a_body_is_put`).
- For that half second its figure is drawn lower than its seat is, partly in the edge it goes over.
- No digest, golden or replay changes.
