# 0357 — Murky water is shaped by its waves

Status: accepted (2026-12-22); extends 0353

Summary: Murky water is shaped by its waves: the murk's light goes by the slope of the face over it, more on the side turned to the eye, by the cosine it is looked down on and at most 0.22 darker and 0.35 lighter (`MURK_SHAPED`), so that a wader's wake, there all along, is seen away from the lamp; 30 of 32 blind

Changes: extends 0353

## Context

Every reviewer of the fouled water named a wader who leaves no wake, and a brown that is a "soft smear"
away from the lamp's glints. Painted by its height, the water told otherwise: waves of a few
centimetres go out behind him in a V and reach the walls (ADR 0312, 0350). They were not seen. A wave
shows by what it mirrors, and away from the lamp and the door a dim room gives it one tone to
mirror; the murk under it was lit as though its face were flat.

Legs pushing 3.4 for 1.6 times as hard changed 0.3 to 0.5 % of the picture by over 24 and showed no more
of a wake. Taken back.

## Decision

**The murk's own light goes by the slope of the face over it** (`shaped` in `clear.wgsl`): the side of a
wave turned to the eye, and a little aside of it (`MURK_ASIDE`), shows more of it and the far side less.

- By the cosine it is looked down on: at a low look the mirror has the waves already, and the first try,
  as strong at all looks, was marble.
- At most 0.22 darker and 0.35 lighter (`MURK_SHAPED`).
- Only in water that loses 0.8 to 2.6 of its light a metre, as the stain of its foam (ADR 0355).

It is a painter's shading more than physics: a slope of murky water does turn more or less of its light
to the eye, but by less than this.

Held to main by a blind review as ADR 0253 asks, in the tug, sixteen pairs to each of two reviewers:
**30 of 32** (15 and 15), the bar being 24. Realism of ten, new and main: 5.5 and 4.8. Both lost the
same pair, for dark smudges on the steep waves under a lamp between her engines. The most it darkens
and lightens was then cut from 0.4 and 0.6, which softened them; that was looked at, not reviewed.

## Consequences

- A wader's waves, and all others, are seen over the whole floor.
- Named by the reviewers of it, and next: the relief should be crisper and come from what the water mirrors,
  the green of the walls on one side of each wave; foam as a flat picture; the line on the walls
  without a bright, moving edge.
- All 19 looks are the same. Calm water in the Titanic's boiler room 6 looks as it did.
- No frame was timed; the shader gains two cross products.
