# 0538 — Shoulders and feet stop at her walls

Status: accepted (2026-12-25); extended by 0539 (a swimmer's too)

Summary: A figure on its feet is moved whole until both shoulders are 3 cm off a wall, and an ankle's goal is kept 8 cm off one that is there at its knee too (`people::Walls::hold_foot`), so a foot kicked up behind bends its leg instead of going through; sills and steps hold no foot; drawn only

## Context

Crowns, backs and arms were held at her walls, shoulders and feet were not. Over 90 s on each of
five ships, 44,436 frames of a figure near the eye, a shoulder was over 2 cm past a wall in 108
and an ankle over 10 cm in 117.

## Decision

1. **Shoulders** are held as the crown is, by the move of the whole figure (`backed`), after it.
2. **Feet** are held where they are planted: the goal of each ankle stops short of the wall and
   the leg reaches for it, before a skirt is hung and again after.
3. **A wall has to be there 0.4 m over the ankle too.** A stair's next step or a door's sill stops
   a line at the ankle, and a foot has to go over both.

## Consequences

| Five ships, 90 s each | Before | Now |
|---|---|---|
| Frames with a shoulder over 2 cm past a wall | 108 | 0 |
| Frames with an ankle over 5 cm past | 158 | 96 |
| Frames with an ankle over 10 cm past | 117 | 87 |
| Of those, the body at a deck's height (the rest are between decks, as on stairs) | 58 | 33 |
| Feet moved over 0.4 m in a frame | 44 | 44 |

- The measure counts a step or a sill as a wall; the hold does not, so the ankle's count cannot
  reach none. What is left was not looked at one by one.
