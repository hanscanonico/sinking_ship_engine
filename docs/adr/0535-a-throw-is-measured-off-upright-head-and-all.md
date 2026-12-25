# 0535 — A throw is measured off upright, head and all

Status: accepted (2026-12-25)

Summary: What a back is thrown is now its clip, the blow's recoil and the whole figure's lean off the world's upright, eased together from 14 degrees and never 28, and a head's the same from 22 and never 40 (`people::hold_back`, `figure_sway::head_goes_back`); a skirted seat shoved hard lay flat at the belt over a skirt that hung straight; drawn only

Changes: revises 0391 (the lean stayed on top, the head was free)

## Context

ADR 0391 stopped a back short of 28 degrees and left the whole body's lean, up to 14 more, on top.
Since feet are planted (ADR 0293, 0516) the legs do not lean with it, and a skirt hangs down the
world, so the lean showed as a crease at the belt. The head had no limit at all: over 90 s on the
tug it was 45 degrees back or more in 1,009 of 1,778 frames of a stagger, in its body's own space.

## Decision

1. **The lean is counted in the throw.** Leaning back by so much, a body bends by that much less.
   Leaning ahead allows it no more.
2. **A head goes back less and less past 22 degrees, never 40**, by the neck alone, after the back.
3. Bends forward are as they were.

## Consequences

| The tug, 90 s, six seats | Before | Now |
|---|---|---|
| Frames of a stagger with the head 45 degrees back or more | 1,009 of 1,778 | 0 |
| Heads moved over 0.3 m in a frame, of 8,143 | 134 | 92 |

- Someone looking up at a seat more than 40 degrees over it does not quite face it.
- Tried first: the head alone. The crease at the belt was still there.
