# 0519 — An arm stops at a wall

Status: accepted (2026-12-25)

Summary: A figure's hands are held short of a wall by a level move toward its body, 0.6 as far apart again, and its elbows bent out and down, or behind it where a wall is at its side (`people::hold_arms`, `eye_hold::limb_held`); fingers were in a wall in 4.4% of near figures' frames, up to 0.6 m deep, now in 19 of 44,436; drawn only

Changes: extends 0514 (a wall stops a back)

## Context

Her walls keep a body 0.4 m off, and a crown is held short of them (ADR 0514), but a shove, a
stagger or a running arm reaches 0.7 m. Traced over 90 s of five matches, a near figure's
fingertips were over 2 cm past a wall in 1,959 of 44,436 frames, its wrists in 1,275 and its
elbows in 473.

## Decision

1. **A hand is held short**, fingertips 2 cm and wrist 5 cm, along the level line from the body's
   middle, which her walls keep clear. Let go, it comes back at 2 m/s.
2. **Held back, hands go apart**, by 0.6 of it up to 0.18 m: drawn to the middle they met before
   the face.
3. **An elbow bends out and down** as its hand is held, all the way at 8 cm. If a wall is there, it
   goes behind and out, behind, under or ahead, whichever is clear first or least past.
4. Figures on their feet on her only. A seat's own arms have their own hold (ADR 0459), and a
   carried ring sets both hands after this.
- Rejected: an elbow moved off a wall toward the body's middle. The counts were as good, and the
  film showed both arms folded back through the neck: a test now holds arms off the back too.

## Consequences

| Over 2 cm past a wall, frames of 44,436 | Before | Now |
|---|---|---|
| Fingertips | 1,959 | 19 |
| Wrists | 1,275 | 0 |
| Elbows | 473 | 15 |
| Elbows moved over 0.3 m in a frame | 1,281 | 1,421 |
| Wrists moved over 0.3 m in a frame | 5,159 | 5,075 |

- An arm stopped by a wall folds fast: elbows jump 11% more often.
- Left: shoulders, past a wall in 106 frames; swimmers' arms; the hand keeps its clip's turn, so a
  palm is not laid flat on the wall.
