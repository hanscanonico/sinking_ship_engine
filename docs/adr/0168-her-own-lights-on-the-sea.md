# 0168 — Her own lights on the sea

Status: accepted (2026-12-17); revised by 0662 (her long glow is a row of lamps)

Summary: Her own lights on the sea: the night's streaks lie under her real ports and windows (`drawing::side_lights`, summed along each side for the sea to blur), none where she is dark or under water

Changes: revises 0042 and 0167 (where her glow's streaks lie)

## Context

ADR 0167 broke her night glow into a streak under each port, but spaced them evenly along her. A
freighter's dark holds and a barque's bare side threw lights they do not have.

## Decision

1. **`drawing::side_lights` lists her ports and the windows on her sides**, with their places and
   their glass, off her openings (off her livery's rows where her data has no port).
2. **The sea reads them as a running sum along each side** (`HullAfloat::lights`, 512 steps a
   side), so the light over any width is two reads: sharp under her, run together far off.
3. **A light under the sea is left out**, each frame, as she settles.
4. The streaks are at most 5 times her mean light, where her lights crowd in one house.

## Consequences

- The water beside an unlit length of her is dark.
- Her glow's light in the haze and in the water's body is still one line along her (ADR 0042).
- Power lost in one room alone does not dim its streaks; her mains do.
- A second window of waves out to 128 m was built and taken out: at 60 m, through a 14° lens, it
  showed nothing round swimmers, and it took the foam off her waterline. The skirt of ADR 0048
  stays past 32 m.
