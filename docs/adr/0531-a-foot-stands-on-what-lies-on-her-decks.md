# 0531 — A foot stands on what lies on her decks, a skirted one too

Status: accepted (2026-12-25)

Summary: A drawn foot stands on the chain cables, rope coils and bitts lying on her decks (`drawing::underfoot`, over her floor's height), and a skirted figure's leg, once let down into the cloth, is planted on her floor again (`hang_skirt`'s `planted`, `drawn_in`); feet were in her chains in 2,198 of 2,968 and are in 174 of 2,985, and skirted feet up to 0.12 m under the deck; drawn only

Changes: extends 0293 (the floor a foot is planted on) and 0381 (a skirted leg let down)

## Context

The moorings are drawn only: no body meets them, so a foot went through them to the deck. Counting
those left once a foot stood on them showed another fault: nearly all were skirted figures'.
`skirt_hang::tuck` lets a leg down after `plant_feet` has planted it, and nothing planted it again.

## Decision

1. **What lies under a step's height is told by its own box** in its own frame, so a cable laid
   aslant is stood on where it is; a foot comes up over the last 0.12 m beside it. The body is not
   raised: her rules know nothing of it.
2. **A leg let down is planted again**, straight up onto her floor, and the foot comes in under the
   body by twice its lift as a share of the way (at most 0.3), or its knee stands out of the cloth.
3. The film's own people are planted again too.

## Consequences

| 90 s of five matches, 44,436 figures near the eye | Before | Now |
|---|---|---|
| Feet over 0.03 m into a cable, coil or bitts | 2,198 of 2,968 | 174 of 2,985 |
| Figures with an ankle under 0.03 m over their feet's height | 3,769 | 642 |
| Feet moved over 0.4 m in a frame | 48 | 44 |

- The 642 are on stairs, a foot on the step below.
- A wider skirt was tried for the knee and taken back: feet jumped more often.
- Left: squatting as it lands from a fall, a skirted figure's calf is out of the cloth by up to
  0.1 m. Its knees are then as high as its hips, and the cloth is a cone.
