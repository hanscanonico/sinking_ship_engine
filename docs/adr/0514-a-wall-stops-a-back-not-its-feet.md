# 0514 — A wall stops a back, not its feet

Status: accepted (2026-12-25)

Summary: A figure bent at a wall or a railing is held by its back, not moved: in the pose about to be drawn, the spine straightens until the crown is this side of what blocks it (`people::hold_crown`), at once, and lets go at 2 m/s; only what an upright back still has past it moves the figure, from the same pose

Changes: revises 0094 (what gives way at a wall, and from which pose it is found; the crown, its 0.14 m and where it is asked stay)

## Context

Filmed through a bot's eyes on the steamer: it shoves a woman against a stair's railing, and she
folds over backwards, then slides half a metre at the camera, feet and all, and back again. ADR
0094 moved the whole figure by what its crown would pass a wall, which was written for a lunge and
served a body thrown back as well. It also took the crown as last posed, against this frame's
feet: a step or a new pose later the lean was gone, the move was still made, and it took a quarter
of a second to undo.

Counted over the first 90 s of that match, eight seats: 98 times a figure moved over 0.1 m in one
frame by this alone, nine of them over 0.3 m, the most 0.5 m.

## Decision

1. **The back gives way first.** After the bend and its limit (`hold_back`), the crown is asked of
   her walls as before (`eye_hold::crown_held`), and the spine turned the other way, shared down it,
   until the crown is there: never past upright. Hands, feet and hems are placed after it, so a
   shoving palm still lands where it did.
2. **From the pose being drawn**, not the last one: nothing is held for a lean that is over.
3. **What is left moves the figure**, as ADR 0094 had it.
4. Both are held at once and let go at `BACK_EASE` (2 m/s).

## Consequences

- The same 90 s: no figure moved over 0.1 m in a frame, the most 0.08 m. The woman at the railing is
  stopped by it upright, on her own feet.
- A lunge at a wall a step away is a straighter one.
- One sight line more for each figure posed close by, seven more for one that is held.
- Left as in ADR 0094: elbows pass a wall, and a swimmer's head is not held.
