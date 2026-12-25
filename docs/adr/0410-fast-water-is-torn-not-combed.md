# 0410 — Fast water is torn, not combed

Status: accepted (2026-12-23); revised by 0520 (beaten water too)

Summary: Fast water's finest ripples near the eye are of drifting noise and not a sum of straight waves, which lined up as a comb (`torn_ripples` in `clear.wgsl`); its chop is shorter and stronger with crests drawn up and troughs flattened (`peaked`, `RAPID_*` in `ripples.wgsl`); looked steeply down on, cloudy water mirrors 0.85 less of the frame, where looks met or not from ripple to ripple were hard tan flakes; whoever is under it is seen steadier; 26 of 32 blind, in the Titanic's corridor

Changes: revises 0403 (what its fine ripples are made of), extends 0363, 0388 (the chop of deep fast water), 0394 (what its mirror believes)

## Context

Reviewers of ADR 0406 and 0408 named the water's shape: smooth rounded humps, "gel", "draped cloth". A
wave stood as high as it dipped, and ADR 0403 had left a patch of even lines on deep water near the eye.

## Decision

- **Peaked.** A wave is drawn at `PEAKS (exp(h / PEAKS) - 1)`, 25 cm: 11 cm up is 14, 11 down is 9.
- **Shorter, stronger chop**: 22 cm wide for 30, its small chop pushed 3.0 for 2.2. Broader made larger
  smooth humps (ADR 0363).
- **Noise for the finest ripples**, by how fast the water runs, where the ripples' field holds. Still
  water keeps its waves: they are right there.
- **No hard flakes.** Painted by how much of the frame it mirrors, cloudy water near the eye went from
  all to none at a ripple's edge, tan wall to dark room. Looked down on it now mirrors little of either.
- **A body is seen 0.85 steadier** (`BODY_STEADY`), or the chop tore a swimmer to pieces.

## How it was judged

Blind against main's water, two new reviewers a round:

1. **15 of 32**: the chop alone, more sharply peaked (14 cm). Surest for it where swells were broken
   short; lost on a crest like a tent, comb lines and tan squiggles. The last two are main's own, which
   steeper chop showed the more.
2. **26 of 32**, what is merged: 5.8 of ten for realism to 5.2. Both were firmest where flakes had gone.

Peaked at 7 cm it was meringue, and was not reviewed.

## Consequences

- The swimmer in the corridor's `wade` film is about as clear as before; a scrap of them floats loose in
  a few frames, as on main.
- The squash court's films differ by 1.6 % of their pixels at most, the tug's by 0.1 %.
- Films of two builds are only to be compared from the same main: ADR 0405 moved where currents carry a
  body, and a first set of pairs was thrown away for it.
- Left to do, as they named it: foam is a printed sheet that slides whole, the middle distance is hard
  black and white like crumpled foil, and water meets her walls with little run-up, drip or wet band.
