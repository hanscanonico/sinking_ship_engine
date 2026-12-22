# 0083 — A bounce ray brings back no more than a lit wall

Status: accepted (2026-12-10)

Summary: A bounce ray brings back no more than a lit wall: `GI_BRIGHTEST` (four times white) caps what one ray of the screen's bounce (ADR 0036) reads, so a lamp's glass no longer blotches the wall, planks and boats round it at night

Changes: revises 0036 (what one ray of the bounce may bring back)

## Context

At night the Titanic's boat deck was blotched round her door lamps: blocky pale patches on
the deckhouse wall under each lamp, and a mottle of lit squares on the planks and on a
lifeboat's hull some metres off, both still while the eye stood still and different from
every place it stood. The lamps' own light was not at fault (their highlight turned off, the
blotches stayed), nor the fog (its lamps summed over each froxel's depth in closed form, the
blotches stayed).

It was the bounce (ADR 0036). A pixel sends a few cosine rays and reads the last frame where
each one lands. A lamp's glass is a speck drawn hundreds of times brighter than white so the
bloom takes it; of a 4x4 block's rays one or two land on it, and those pixels alone got a
share of it that the half-size blur spread into squares. By day the sun's light drowns it; in
a room the walls return as much from every side.

## Decision

A bounce ray brings back at most `GI_BRIGHTEST` (4, pre-exposed: four times white) in its
brightest channel, its colour kept (`ssgi.wgsl`). What a lamp's glass would have sent is not
lost: the lamp is a light of its own, and lights the same planks directly.

Not chosen: more rays (the speck is under a pixel of the cone's mip; a hundred rays would
still be noise), accumulation over frames (ADR 0036 has none, and the TAA's history is not
its to use), reading a coarser mip for bright hits (the glass, averaged, is still tens of
times white over a patch a ray seldom meets).

## Consequences

- The blotches are gone from her wall, planks and boats at night; a faint halo stays on the
  wall just under a lamp, which is the lamp's light there.
- Whatever is brighter than four times white on screen (a lamp's glass, a lit window seen
  from the dark, the sun's glitter) bounces as if it were that bright and no more. Sunlit
  decks and lit rooms are under it and bounce as before.
- Looks moved: `titanic-night` (her upper works round their lamps, 1669 px) and
  `ferry-car-deck` (the wall beside her ceiling lamps, 265 px), retaken.
