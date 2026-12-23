# 0397 — Foam lies in pale water

Status: accepted (2026-12-23)

Summary: Near the eye foam lies in water pale with fine bubbles, which gathers round each raft and fades out (`HALO_MOST` and the rest in `clear.wgsl`, read from a coarse level of the ripples' own foam), so a patch no longer ends against dark water with black holes in it; thin between the rafts, shaded by the waves' lean, hardly any in fouled water, thinned over whoever swims there; 26 of 32 blind, in the Titanic's corridor

Changes: extends 0316 (the milk under foam), 0378 and 0394 (water cloudy with air)

## Context

Foam a flat picture laid on the water, with round dark holes, was the first fault named in every round.
Enlarged, it has bubbles, streaks and torn edges. What it lacked was a body: the pale water under it
(`MILK`) was a quarter at most and lay only under the densest of it, so white stopped dead against green
or black. Two rounds on the foam's own detail had been lost before.

## Decision

- The foam about a point is read from the ripples' texture at its 16 cm level, one more look-up, and
  makes the water up to 0.38 pale (`HALO_MOST`), from 0.15 of foam to 0.7.
- It follows the rafts foam is drawn in, down to a fifth between them (`HALO_BARE`).
- It is shaded by the waves' lean, half as much as the air is (`HALO_SHAPED`).
- In fouled water it is all but none (`HALO_FOULED`): there it lit up round a wading man as a lamp would.
- It is thinned over whoever is seen through it, as foam and air are (`FOAM_SPARES`).

## How it was judged

Blind against ADR 0394's water, two new reviewers a round, three rounds:

1. **27 of 32**, not shaded and wherever foam was about: waves went flat as paint where it was thick.
2. **23 of 32**, shaded in full: it was fog over near water where no foam is drawn.
3. **26 of 32**, what is merged: 5.6 of ten for realism to 5.1.

The first passed and was not merged: both reviewers had named the same fault in it. The third scores no
higher; it was kept for what it mends, and as the tug's glow, which no reviewer saw, is gone from it.

## Consequences

- The tug's films are the same, the squash court's to 0.4 % of their pixels. The swimmer in the
  corridor's `wade` film shows as before.
- Both reviewers still lost it two moments: a grey haze over shallow water by a wall, and a doorway's
  splash washed out.
- Left to do, as they named it: foam slides along whole and never tears or renews itself, water is
  smooth rounded humps with wiry glints, and it meets walls in a clean line.
