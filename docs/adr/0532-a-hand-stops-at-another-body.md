# 0532 — A hand stops at another body

Status: accepted (2026-12-25)

Summary: A drawn arm is held out of another's trunk and head as it is out of a wall: a hand or elbow in the round of its hips, neck and crown, as last drawn, goes back level toward its own body to the surface, at most 0.6 m (`people::out_of_body`, given to `hold_arms`); a hand was within 0.1 m of another's backbone in 245 cases over five matches, now 68; drawn only

Changes: extends 0519 (arms stop at walls)

## Context

Two bodies stand 0.8 m apart at the nearest and an arm reaches further: a shove at that range put
both hands through the chest and 0.35 m past its middle.

## Decision

1. **Another body is one more thing an arm stops at.** `hold_arms` is asked the same question of her
   walls and then of each seat within 2 m on its feet, so the elbow, the hands kept apart and the
   easing are the walls' own.
2. **The hand goes back the way it came**, toward its own feet, never out through the far side.
3. The other is taken as it was drawn the frame before, since figures are posed side by side.

## Consequences

| 90 s of five matches, 38,572 frames of two seats within 2 m | Before | Now |
|---|---|---|
| Hands within 0.1 m of another's backbone | 245 | 68 |
| Hands within 0.1 m of the middle of another's head | 36 | 24 |
| Hands moved over 0.45 m in a frame | 981 | 999 |

- Left: bodies that lean on each other faster than an arm is eased back.
- The arms of the seat looked out of are its own (`arms::Arms`) and are not held so.
