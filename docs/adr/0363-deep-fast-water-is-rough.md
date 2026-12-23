# 0363 — Deep fast water is rough

Status: accepted (2026-12-22); extends 0312; revised by 0388

Summary: Deep fast water is rough: near the eye, water from 1 to 3 m/s and 12 to 45 cm deep pushes its own face about in short chop that breaks white (`rapid` in `ripples.wgsl`), where only the field's stir did; short, as a broad push made larger smooth humps; 24 of 32 blind, in the Titanic's corridor

Changes: extends 0312

## Context

Reviewers of four rounds named the Titanic's corridor, half a metre of water at 2 to 5 m/s: a smooth
draped cloth with foam painted on it. Near the eye the ripples (ADR 0312) are pushed about by the
field's stir alone. How fast the water runs had no part in it, so a race had little more chop than
a pond.

## Decision

**Water that is deep and fast pushes its own face about** (`rapid` in `ripples.wgsl`): from 1 m/s, wholly
at 3, and from 12 cm of depth, wholly at 45.

- The short chop there is pushed as hard as by a stir of over one (`RAPID_STIRS`), and a wider one, of
  30 cm, 3.5 times a second, is added (`RAPID_CHOPS`). What stands too steep breaks and whitens, as ever.
- **Short, not broad.** Pushed 50 cm wide and harder, it made larger smooth humps: more of the fault.
- The cap on a wave's height (`HIGHEST`, 11 cm) is as it was. It is held twice, in `carry` and in
  `advance`: raised in the first alone it does nothing.

Held to main by a blind review as ADR 0253 asks, fifteen pairs of the corridor from three views and one
of the court, to each of two reviewers: **24 of 32** (12 and 12), the bar being 24. Neither saw a
difference in five pairs: six of the 24 are coin tosses, and where one was seen it won 18 of 22.
Upstream it won 12 of 12; it lost two pairs of a swimmer, where its foam closes into a smooth white
mound. Realism of ten, new and main: 5.6 and 5.0.

## Consequences

- Seen in one corridor in one minute of her flood: other fast water is not judged. The tug's films are
  the same, and the court's differ by 0.2 % of their pixels at most.
- Not reached: past the ripples' window near the eye the corridor's far hill is smooth as before.
- A swimmer is seen as well as before until foam covers him, which hides him a little more.
- Named, and next: foam without thickness; the jelly edge where water rounds a door frame.
- All 19 looks are the same: none of them holds deep fast water near the eye.
- No frame was timed; a texel of deep fast water costs one noise more a step.
