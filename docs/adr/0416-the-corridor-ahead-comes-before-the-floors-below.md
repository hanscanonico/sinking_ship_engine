# 0416 — The corridor ahead comes before the floors below

Status: accepted (2026-12-23)

Summary: Her water is run over the four nearest rooms (`ROOMS_MOST`), every floor of each, and no more over the four nearest floors; a metre along her counts for 10 cm up or down (`ALONG`, 20 before), so the eye's own floor comes first all the 26 m it reaches; the grand stair's room below had taken two places of four, and the corridor's water ahead stood in a step 13 m off, a hole or a fall hanging across it

Changes: revises 0159 (which decks' water is run), extends 0404 (whose landing is a floor of its own)

## Context

Reviewers of ADR 0413 saw a dark blue strip across the end of the Titanic's F deck corridor, on main as
well. Logged: her detailed water is run over four decks at most, the nearest the eye's feet. Since
ADR 0404 the room under the corridor is two decks, its floor and the grand stair's landing. From 23.4 m
along her they ranked third and fourth, and the corridor ahead, from 36.5 m, fifth.

So that length of it kept its flat sheet at the sim's level, up to half a metre over the water run up to
it. A pour's sheet hung across the corridor over the step for as long as one stood there. When the room
came back among the four, the sheet went before the step did: `cut_to_drawn` reads the mean of 28 m of
cabins and corridor, 0.24 m, where the corridor's own step was 0.48.

A second fault lay in it. A room's flat sheet is taken away once any floor of it is run (`covers`), so
one floor of two among the four left the other with no water drawn.

## Decision

- **Places go to rooms**, and a room brings all its floors.
- **A metre along her counts for 0.1 up or down**: 26 m of corridor come to 2.6, less than the 2.7
  between two floors.

Five rooms were tried and showed nothing more in the films: four are what it had before ADR 0404.

## Consequences

- On film the step, the hole and the fall across the corridor are gone. No blind review: it mends a
  hole, and changes no look of the water.
- Beside the grand stair five floors are run for four, the landing a small one. What that costs was
  not settled: timed among other sessions' builds, the same work swung by a quarter either way.
- Left to do: two rooms' faces are not joined where they meet, and a wave crossing opens a thin dark
  slit there. `cut_to_drawn` still reads a mean.
