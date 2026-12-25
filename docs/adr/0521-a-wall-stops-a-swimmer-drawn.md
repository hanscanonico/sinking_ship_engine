# 0521 — A wall stops a swimmer as drawn

Status: accepted (2026-12-25)

Summary: A swimmer's figure is moved back whole so that its head stays this side of her walls and her side, and its hands and elbows are held as a seat's on its feet (`Stand::swims`, `people::hold_arms`); traced, heads were in a wall in 21 of 2,544 frames and are in 3, hands in 131 and are in 6; drawn only

Changes: extends 0514 and 0519 to swimmers

## Context

A swimmer laid out along the water has its head 0.7 m ahead of the middle of its body, which her
walls and her side (ADR 0461) keep 0.4 m off. ADR 0514 and 0519 hold heads and arms on her decks
only. Traced through 60 s of five matches at their wettest, a head was over 2 cm past a wall in 21
of 2,544 frames and a hand in 131; one swum at the steamer's side went into it to the chest.

## Decision

1. **The whole figure is moved back** by what its crown has past a wall, let go at 2 m/s as on
   deck. On its feet a back is straightened first; along the water there is none to straighten.
2. **Its arms are held** by ADR 0519's rule, unchanged.
3. Only square to her decks, by her first piece, swimming or treading: a seat climbing out reaches
   over the edge as before.

## Consequences

| Over 2 cm past a wall, frames of 2,544 | Before | Now |
|---|---|---|
| Head | 21 | 3 |
| Hands | 131 | 6 |
| Feet | 21 | 21 |

- Heads and hips jump as often as before, hands 170 times and not 165.
- Left: a swimmer's feet trail through a wall behind it, up to 0.9 m.
