# 0372 — Her water throws froth where it breaks

Status: accepted (2026-12-23); extends 0331; revised by 0443 (the lumps' size and rise, and room for them), 0482 (finer near the eye)

Summary: Her water throws froth, white lumps torn off it, where it strikes a wall and where a crest already white breaks (`flood_spray`, `froth_picture`), beside the clear drops it threw; its rise goes with the blow, it fades near the eye and as it lands; none over dark or shallow water, along a wall it only runs by, or all drawn out one way; 27 of 32 blind, in the Titanic's corridor

Changes: extends 0331

## Context

Every reviewer of the last rounds named the same thing in both versions: her fast water is one smooth
skin that rounds a door frame like jelly, its foam a picture with no thickness. Foam's own detail
(lost twice), its shadow on the floor (hardly seen on wet boards) and water raised at walls (it read
as glass lumps, lost) did not move them. ADR 0331 threw drops at a blow, but clear ones a few
millimetres wide: nothing white ever left the water.

## Decision

**What breaks throws froth** (`drawing::flood_spray`): lumps of 1 to 6 cm, white, lit as all thrown water
is, coming apart over a flight of a few tenths of a second (`drawing::froth_picture`, baked at load).

- **Where it strikes a wall**, up to eight lumps go with each drop; **at a crest**, only as many as the
  field's foam there is white (`WHITE`) and its water deep (`FROTHS`, from 15 cm to 30). Over dark water a
  few lumps hang as scraps of paper; off the court's few centimetres they lay on the floor as petals.
- **As hard as the blow** (`LUMP_RISES`), some barely leaving: all as fast, they fly off as one band. They
  start 2.5 cm under the field's level, as the ripples drawn may lie below it.
- **Drawn out along their flight, and thrown aside each its own way** (`LUMP_STREAK`, `LUMP_ASIDE`). All
  one way they are a comb; not drawn out they are round and alike, and read as snow.
- **Faint near the eye** (`LUMP_NEAR`, whole from 2.1 m) and as they land: close, each is a flake.
- A struck wall bursts twice as often with half the drops, so there are as many drops as before.
- Tried and taken back: froth along a wall the water only runs by, which was crumbs on a bare floor.

Froth is a word of its own in `GLOSSARY.md`: the veil lies on her water, froth flies.

## How it was judged

Blind, as ADR 0253 asks, sixteen moments evenly spaced over three views of the Titanic's corridor,
to two reviewers a round, new ones each time. Four rounds, as the froth was changed after each of the
first three: **26, 23, 26, then 27 of 32** for what is merged, the bar being 24. The second was the same
froth smaller and rounder; the last holds it to deep water. Several goes at a bar are easier than one:
over the four it was preferred 102 times of 128. Realism of ten, new and main: 5.8 and 4.9. Nobody took
either for footage.

## Consequences

- Only hard water shows it: the wave's few seconds in the corridor. The court's films differ by 0.4 % of
  their pixels at most, the tug's by 0.1 % before the froth was held to deep water, and a swimmer is
  seen as well as before.
- Named still, on both sides: the water's body one smooth skin; froth all of one size and one white, with
  no mist and no strings between the lumps and the drops; the corridor's far hill.
- About 0.7 ms of a 20 ms frame, with the graphics card to itself: four runs of each build held at the
  wave's worst second, before froth was held to deep water: the medians 1.2, 0.6 and 1.2 ms slower and once 0.4 faster. Other sessions were
  building, so the slowest frames say little: the one in a hundred was 0 to 42 ms longer.
- All 19 looks are the same: none of them holds hard water near the eye.
