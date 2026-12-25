# 0413 — Churned water glints in broken bits

Status: accepted (2026-12-23); extended by 0494 (foam shines)

Summary: What churned water mirrors at a low look is parted into small bright bits and dull between, which run with it and average the same light (`broken_glints` in `clear.wgsl`), where ADR 0411 left it smeared; past 9 to 15 m it mirrors whole again, so the corridor's far end is as pale as before 0411; 26 of 32 blind, in the Titanic's corridor

Changes: extends 0411 (the dimmed, blurred mirror of churned water)

## Context

ADR 0411 took the foil off the middle distance and left two faults, named by both its reviewers: that
water looked out of focus beside sharp foam, and the corridor's far end was a dark band. Both asked for
small, broken, short-lived glints with no closed loops.

## Decision

- **Bits.** The mirror and the lamps' light on it are multiplied by the product of two noises that drift
  apart, cut at 0.3 to 0.6: spots, not the loops a ripple's slope draws. 45 % of the light goes to them.
- **No light added.** The spots' mean, 0.144, was measured over two million points, and divides them.
- **Sized by the pixel's footprint**, from 4 cm: a finer one would shimmer. A low look lays them flat.
- **The far reach is spared** from 9 m, whole at 15: there the mirror was of the room's lit end.

With 75 % of the light in them they lay as tan dashes on the nearer water, the flakes ADR 0410 took
away: not reviewed.

## How it was judged

Blind against main's water, two new reviewers: **26 of 32** (13 and 13), 5.7 of ten for realism to 5.3.
Of the corridor's three films it won 12 of 12, 7 of 10 and 7 of 10. Both called most pairs close.

## Consequences

- The squash court's and the tug's films are the same, and so is the swimmer in the four frames of the
  corridor's `wade` film that were compared.
- One reviewer saw the far water near to "even, scratchy noise": it is as fine as it should go.
- Left to do, as they named it: foam is a flat picture that slides whole, the water is one moulded sheet
  with a clean edge at the walls, and its front thins to clear glass over dry planks.
- Seen by both on main as on this: a dark blue strip at the corridor's far end, under the lip of the
  far water, since the grand staircase of ADR 0404 changed the flood. Not looked into here.
