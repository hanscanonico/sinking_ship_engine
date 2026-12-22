# 0223 — Her water's murk is darker, and it mirrors less looked down on

Status: accepted (2026-12-18); revised by 0350 (in her machinery spaces), 0353 (the mirror of opaque water)

Summary: Her water's murk is darker, and it mirrors less looked down on: her inner water scattering half the light (`INNER_WATER`), its mirror cut to 0.4 looked down on as through a polarising filter (`POLARISED`); the pale veil over what is drowned was its murk under her lamps; the sheet by a door hunted and not mended

Changes: revises 0028 (the inner water's murk) and 0218 (what clouds a drowned body)

## Context

After ADR 0218 the fault reviewers named most was a body under water: "a pale ghost overlay", a
"grey-green veil" over the planks. The water's own light was drawn alone, a term to a band of
one frame (the mist before it, its murk under the room's light, its murk under her lamps, its
mirror). The veil was the murk under her lamps: the light her water scatters back, a dark teal
of 3 to 6 %, is as bright as dark planks seen through half a metre of it once a corridor's lamps
light it. The mirror of her white walls was the second share. Neither was the milk or the blur
that ADR 0218 cut.

Before that, the "dragged mesh" sheet by a door was hunted and not mended. It is the field's own
face surging through the doorway with foam drawn out along it; it was not a pour's froth, a
thrown sheet, a hand's push, the fast water's look or the milk (each switched off in turn).

## Decision

1. **Her inner water scatters half the light** (`INNER_WATER`'s `scatter`, half
   `Water::MURKY`'s). The eye under water keeps `Water::MURKY`: its murk is what it sees by.
2. **Looked down on, her water mirrors less** (`POLARISED` 0.4 from a cosine of 0.55, whole
   under 0.2), as a photograph through a polarising filter: what is drowned is seen, and water
   far along a corridor mirrors as it did.

## Consequences

- Blind, against ADR 0218's water in 22 stills, a reviewer found it better, marginally: nine
  for it (the swimmer sharp where a ghost outline wrapped them, boards and legs read through
  the water, far water no longer glowing teal against the lamps), eleven the same, two against.
- Against it: in the two stills of a film on dry planks more of the foam's lace showed; deep
  water "loses some depth colour and reads thinner"; drowned trousers still turn pale.
- One baseline shot moved, by 4 pixels (`freighter-flooding`). Nothing is added to a pixel's cost.
- Still no against a shipped game: a surge's front is a smooth mound with no crest, foam is a
  flat carpet, a body has no waterline or meniscus.
