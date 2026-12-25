# 0403 — Deep fast water breaks its glints

Status: accepted (2026-12-23); revised by 0410 (its finest ripples are of noise); extended by 0506 (in shoals too)

Summary: Fast water over 20 to 45 cm deep near the eye has fine ripples nearly twice as steep and mirrors a little blurred (`DEEP_FINER`, `DEEP_LOST` in `clear.wgsl`), so the lamps' light on it lies in small glints and not in joined chrome ribbons; by depth, as over a shallow floor the same ripples are a comb's even lines; 25 of 32 blind, in the Titanic's corridor

Changes: extends 0363 and 0388 (the chop of deep fast water)

## Context

Bright, smooth, joined ribbons of light in the corridor's middle distance, "chrome" or "molten plastic",
were named by every reviewer of ADR 0397's last two rounds. The ripples stepped near the eye are 4 cm a
texel; water that runs is rough below that, and what stood for it was as fine on a brook as on a flood.

## Decision

- Fine ripples on fast water are 1.6 steeper by depth, from 20 cm to 45 (`DEEP_FINER` beside
  `FAST_FINER`), only where the water's own ripples are drawn.
- Its mirror is spread by a slope variance of 0.0028 more (`DEEP_LOST`). Spread alone, twice that, the
  ribbons were softer and as long: looked at, not reviewed.

## How it was judged

Blind against ADR 0397's water, two new reviewers a round:

1. **20 of 32**, at every depth: deep water won, and shallow water under a lamp lay in even parallel
   lines, "a fingerprint".
2. **25 of 32**, what is merged: 5.6 of ten for realism to 5.1.

## Consequences

- Both reviewers still saw a patch of even lines at the lower right in one or two moments, on deep water
  close to the eye: the fine ripples are a sum of a few waves, and near enough it shows.
- Left to do, as they named it: foam slides along whole and never tears, water is smooth rounded humps
  with a moulded edge at walls, and clear shallows turn to opaque green too soon.
