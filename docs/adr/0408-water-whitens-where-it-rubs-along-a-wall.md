# 0408 — Water whitens where it rubs along a wall

Status: accepted (2026-12-23); revised by 0509 (how deep it whitens); extended by 0541 (up to thin walls too)

Summary: Deep water running by a wall at 0.2 m/s and over is beaten white in the ripples' own field (`RUBS_*` in `ripples.wgsl`), in a ragged band 15 to 65 cm wide that the current carries off, fading toward the field's rim; the froth painted at the wall itself is hidden by the water's swell; foam is thinner still over whoever is in it (`FOAM_SPARES` 0.93); 30 of 32 blind, in the Titanic's corridor

Changes: extends 0335 (froth at walls), 0390 (its tongues at walls, how much foam a body is spared)

## Context

Every reviewer named how water met her walls: bare green to a clean, moulded edge, against dry wood.
ADR 0335 paints froth there, and none was seen. Painted by its parts, that froth was 14 cm wide at
most, and the swell before it hides about the last 15 from someone standing in the flood. At truer
speeds, and at 60 cm wide, it still hardly showed.

## Decision

- Foam is made in the field, where the current carries it and it is drawn as the rest is: from 0.2 m/s,
  whole at 0.7, by water as deep as `RAPID_DEEP` asks.
- One wall is enough for all of it. Foam under 0.4 in the field is drawn as next to none, so a level a
  little lower was not seen at all.
- It fades from 5.6 m to 1.2 m of the field's rim: past it no wall whitens, and it ended in a lump.
- Over a body foam is thinned by 0.93, not 0.8.

## How it was judged

Blind against main's water, two new reviewers: **30 of 32**, 5.8 of ten for realism to 5.1. Both lost
the same pair, over a hard white lump far down the wall. The fade at the rim, made after it, takes that
away; seen on film, not reviewed again.

A band 85 cm wide was whiter yet and half hid the swimmer by the wall: not reviewed, narrowed.

## Consequences

- The swimmer in the corridor's `wade` film is about as clear as before.
- The squash court's films are the same and the tug's to 0.1 %: this is for deep water that runs.
- Left to do, as they named it: water is smooth humps like gel or draped cloth, foam slides along whole,
  spray at the stair door is a clump of like specks, and the cloud ends too suddenly over the planks.
