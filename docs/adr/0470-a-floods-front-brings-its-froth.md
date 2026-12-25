# 0470 — A flood's front brings its froth

Status: accepted (2026-12-24); revised by 0477 (it tumbles); revised by 0484 (it is foam to its edge); extended by 0503 (it trails its foam)

Summary: What fills a column of the field brings the foam and the stir of the columns it came from (`FILLED` in `Pool::froth`), and a fast front froths near the eye in a thirtieth of a second (`FRONT_COMES`, `FRONT_FAST` in `ripples.wgsl`), so a flood running over a dry floor is white to its edge; 29 of 32 blind

Changes: extends 0466 (racing shallows break up white)

## Context

A flood ran down the corridor behind half a metre of clear film, a loose strip of foam lying in it. Printed from
inside the filmed run, its edge comes on at 2.8 m/s and the water in it at 1.5: foam carried at the water's own
pace never reached the columns just wetted, which began clear and unstirred. The front's own froth (`front_at`)
took a quarter of a second to come, and the edge is past in a twentieth.

## Decision

- Past 15% of a column's water come within a frame it is a front's, and is mixed by what came; under it foam is
  carried as before, with its error taken off.
- The froth at once is for fronts from 0.5 to 1.2 m/s: a slow sheet creeps out over a floor as it did.
- The last centimetres stay clear (`LIP_BARE`): white to the very edge read as paper laid on the floor.

## How it was judged

Blind, two new reviewers, 16 pairs each against main: 29 of 32 (14 and 15), realism 6.0 to 5.2. Half were
windows on the front, all 16 won; half whole frames later in the films, 13 of 16, most of them called too close
to call.

## Consequences

- The front has no body yet: no rolled lip, no drops thrown ahead of it, no shadow under it.
- Foil-like glints of the lamps lie at the middle of its edge, as before.
- The wall by a front is slapped some frames sooner: a dark hump with white specks shows there earlier.
- No cost seen over the noise: the `clear` pass took 5.99 and 5.55 ms with it, 5.43, 5.48 and 5.70 without; the
  ripples 0.52 and 0.51, 0.71 in main's one run. What `froth` adds on the processor was not timed apart.
