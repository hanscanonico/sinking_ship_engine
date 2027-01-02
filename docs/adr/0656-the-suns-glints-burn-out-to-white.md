# 0656 — The sun's glints burn out to white

Status: accepted (2027-01-02)

Summary: the sun on the sea is thin lines and points blown out to white, with dark water between, by day and at dusk: TAA filters and blends the sea 40 times less compressed (`SEA_RANGE` in `taa.wgsl`), as squashed like the rest no glint could come out brighter than foam; it still rejects old pictures in the tight space; the sun's highlight on each ripple is narrower (`SUN_KEEN` in `ocean.wgsl`) and the sparks are slivers, a few of them strong and most faint

Changes: revises 0037 (how TAA weighs the sea), 0614 (the sparks' shape, strength and share), 0655 (how the sea is filtered)

## Context

Both reviewers of ADR 0655's sea called the sun's path a dull, even grit of beige, duller than the sea before had it. In
five views across it hardly a pixel passed level 235. Stills of the same moments, which average in plain light, held real
flashes, so what is drawn was right and what TAA makes of it was not.

- TAA weighs every pixel by `c / (1 + c)`, so that one bright pixel does not flicker the rest. The filter spreads a pixel
  over its neighbours in that space: a flash one pixel wide comes out at 2.6 at most, however strong it is, which is the
  white of foam.
- The first frame after a cut is dull too, so it is not the blend with what was there, which was my first guess.

## Decision

1. **The sea is filtered and blended 40 times less compressed.** More than that is hardly seen: 12 gives half of the gain,
   150 a few more pixels.
2. **Its filter is sharper**, `exp(-4.5 d²)` and not `exp(-2.29 d²)`. What a strong glint spilled on its four neighbours was
   white as well, and every glint a disc three pixels wide.
3. **What is stale is still rejected in the tight space.** In the wide one a single spark stretches the box so far that
   nothing near it is rejected, and the glints that came and went stood there as a beige haze.
4. **The sun's highlight is narrower on each ripple**, by 0.15 of the roughness, out to where the sparks run together. The
   ripples then give the glints their shape: lines that follow a face, with dark water beside them.
5. **Sparks are slivers** that lie more or less along the crests and fade from a peak. Each has a strength of its own, so a
   few flash among many faint ones. They are three quarters of the glitter where they were 0.85, as the ripples do more.
6. **The intro film keeps its sea**, as in ADR 0655.

## Consequences

- Two blind reviews against the build of ADR 0655, two reviewers each, 16 new pairs toward the sun from a rail, from high
  up, low and by a swimmer's eye, by day and at dusk; the bar of 24 of 32 set beforehand:
  - 90, the wide space and strengths that differ, no more: **27 of 32**, realism 6.00 for 5.53. Every pick at dusk, 11 of
    16 by day. What lost was named alike by both: round dots of one size, like confetti.
  - 91, this: **32 of 32**, 6.02 for 5.03.
- **Dust is as wrong as grit.** With nearly all of the glitter in sparks (0.97) the water between was dark as it should be,
  but from 13 m up the sun's path was specks strewn on it. Strengths spread wider still changed nothing to speak of.
- The sparks' mean is still 1, within 1% for shares from 0.04 to 0.5.
- **The cost** is 0.02 ms, in TAA's pass, at 1920x1080, `--alone`, four runs of each in both orders.
- **It twinkles**: with each block of 12 pixels matched to where it went, 13% more change is left from frame to frame over
  36 scenes, 0.290 of the contrast where it was 0.273. A flash lasts: from a rail 88% are still bright one frame later and
  55% five frames later.
- Five looks change, by 80 pixels of 1.44 million at most: a still was never blended in the tight space, and had its
  glints. The night and the film are as they were.
- **What both reviewers of 91 still name**: glints that are too much of one size, in patches with a hard edge; one scale of
  ripple everywhere, like hammered metal at dusk; foam a flat decal; water that hardly meets her side or the ice; a body of
  one navy, with little light through its crests.
