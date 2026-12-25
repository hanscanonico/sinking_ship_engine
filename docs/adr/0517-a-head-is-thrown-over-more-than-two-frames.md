# 0517 — A head is thrown over more than two frames

Status: accepted (2026-12-25)

Summary: A figure's stagger comes in over 0.3 s (was 0.1) and its recoil starts from rest and peaks at 0.16 s, the head's at 0.2 (were 0.08 and 0.13): thrown as far as before, a head no longer goes over 0.4 m in a 30th of a second but in the hardest shoves; drawn only

Changes: 0515 (a stagger's blend)

## Context

Traced over 90 s of five matches, a head moved over 0.4 m in a 30th of a second, its body's own way
taken off, 253 times: from bent forward to thrown fully back in two frames. Shoved at 11 m/s on the
run, it went at 19 m/s. Its clip alone throws it 0.9 m and came in within 0.1 s; the recoil, at its
fastest in its first frame, was added on top.

## Decision

1. **The stagger's clip comes in over 0.3 s**, arms, back and legs.
2. **The recoil starts from rest** (`figure_sway::pulse` squared) and peaks at 0.16 s, the head's at
   0.2 s, once the clip is on its way.
- Rejected: the recoil's start alone. It then peaked with the clip, and the head went faster.
- Rejected: a smaller recoil (0.6 of it). A shove from the side threw a head 0.78 m, not 0.83.

## Consequences

| 90 s of five matches, 357 staggers | Before | Now |
|---|---|---|
| Heads moved over 0.4 m in a frame | 253 | 50 |
| Feet moved over 0.4 m in a frame more than the body | 67 | 48 |
| Median throw of a head in all | 0.89 m | 0.87 m |

- Shoved at 11 m/s on the run, a head goes at 13 m/s at most; a test holds it under 14.
- A figure shows a shove about a 30th of a second later than it did. The sim, the sound, the
  hit-stop and the sparks are as they were.
