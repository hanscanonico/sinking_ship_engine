# 0226 — Skin's own shallow shadow fades with depth

Status: accepted (2026-12-18)

## Context

A face lit from the side (ADR 0163's `faces_side`) carried a grey patch with a hard, lumpy
edge from the temple down the cheek to the jaw. The buffers (`view=`, new on the portraits)
showed it in no screen pass: occlusion, bent normals and contact were smooth. Lit with no sun
shadow at all, the face was right. The patch was the sun's shadow of the face on itself: where
the light grazes, a cheekbone stands a centimetre or two before the cheek behind it, and the
cascade's compare is all or nothing. ADR 0196's 2 cm filter softens an edge between a lit
texel and a shadowed one; it does nothing for a depth that crosses the compare everywhere in
the filter at once.

## Decision

On skin the sun's shadow is not a compare but a depth: each filter tap lets through
`exp(-under / SKIN_SHADOW_DEEP)`, `under` the metres the point lies under what the sun sees
first there, `SKIN_SHADOW_DEEP` 1.5 cm (`sun_shadow_deep`, `shade_shadow_deep`). Light
scattered under skin carries about that far, so a shadow a centimetre deep is a dimming and
one a hand's width deep is dark.

A thin part lit from behind (an ear) keeps its own lookup past its far face, and everything
that is not skin keeps the compare.

## Consequences

- A cheek in grazing light dims smoothly; a hat brim's shadow, 10 cm deep, is as dark as it was.
- Skin right under an edge of cloth (a neck at a collar) is dimmed over its first centimetres
  rather than cut.
- The filter's 16 taps on skin are loads of the depth, not the sampler's compare.
- The portraits take `view=NAME` (ADR 0136's buffers).
