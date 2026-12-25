# 0509 — Shallow fast water whitens at walls

Status: accepted (2026-12-25); extended by 0541 (up to thin walls too)

Summary: Water whitens along a wall and climbs it in tongues from 4 cm deep, wholly at 16 (`WALLS_DEEP` in `ripples.wgsl`), where it had to be 12 and 45: a flood behind its front ran by her panelling and round her door posts in a clean line; 28 of 32 blind, at moments picked for the two builds differing

Changes: revises 0390 (how deep water climbs a wall) and 0408 (how deep it whitens along one)

## Context

Every reviewer of the last rounds named water that ends at a wall in a ruled line. Two things in the ripples' field
answer that, the white band (ADR 0408) and the tongues (ADR 0390), and both took their depth from `RAPID_DEEP`, how deep
water must be to be rough by itself. They were judged in a corridor hip deep. Fronts came later (ADR 0477 on), and what
runs behind one is fast and shallow: it got next to neither.

## Decision

- Walls have a depth of their own. Speeds, widths and how white are as they were, and so is all water away from walls.
- The froth painted at the wall itself (`wall_beaten` in `clear.wgsl`) keeps its depth: let into shallows, it hardly
  showed, as ADR 0408 found of it in the deep.

## How it was judged

Blind against main, two new reviewers, the bar set before: **28 of 32** (14 and 14), realism 5.7 against 5.1. The
corridor views not tuned on won 16 of 16; the squash court 2 of 6, mostly called close.

The pairs were taken where the two builds' pictures differ most. A hold's floor and a court waded through are the same
in both, and this says nothing of them.

## Consequences

- On the GPU nothing was measured: water took 6.0 and 5.8 ms, and 5.3, 5.3 and 7.1 in main's build, over a
  wave with no front. The ripples' own pass took no longer.
- Left to mend, by both reviewers' word: some white patches at a door post keep their shape and place, and end abruptly
  on dark water; where foam already lay thick, it is a little more even.
- The water is still a smooth mound that falls to the wall, with a thin pale outline where it touches.
