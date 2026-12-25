# 0503 — A front trails its foam

Status: accepted (2026-12-25)

Summary: A flood's tumbling front beats foam into the six columns (1.5 m) behind it, thinner the further back (`TRAILS`, `Pool::trail` in `flood_pool.rs`), so its white thins out in rags that drift and tear where it stopped at once before calm dark water; 29 of 32 blind, 19 of 22 in views not opened

Changes: extends 0484 (a front is foam to its edge) and 0470 (it brings its froth)

## Context

A front's white was drawn where the mesh marks its columns, and the water behind it had none of its own: a white band
with a sharp back edge, then smooth dark water. Reviewers named that step round after round.

## Decision

- The front gives foam to the field, not to the picture alone: it is carried, torn and lost as all other foam is.
- Never past a sill higher than the water, nor behind water too slow to tumble.

## How it was judged

One build against main, on two views used to tune (up the corridor, and down it) and three not opened (by the corridor's
wall, a second run, the freighter's hold): 29 of 32 (15 and 14), realism 5.9 against 5.1. By view: 6 of 6 and 4 of 4,
then 8 of 8, 8 of 8, and 3 of 6 in the hold, whose sheet was white all over already: both reviewers called it a toss.

## Consequences

- It costs the processor 46 us a deck at the median and 0.3 ms at worst while a front runs. What more foam costs the
  GPU is not timed: the timed scene has no front.
- The trail's own back edge is still rather sharp in places, as a second front would be.
- Foam still slides as one picture, and the front is still a thick round lip.
