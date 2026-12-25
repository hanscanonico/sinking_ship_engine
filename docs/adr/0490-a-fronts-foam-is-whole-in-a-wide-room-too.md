# 0490 — A front's foam is whole in a wide room too

Status: accepted (2026-12-24)

Summary: The column that leads a flood's front takes the mark of the one behind it, however thin and slow it is (`FloodMesher::stand`), and foam's bare gaps between its rafts close over a front (`lace_carried` in `clear.wgsl`); 32 of 32 blind, half in the freighter's hold, half in a corridor

Changes: extends 0484 (a front is foam to its edge)

## Context

0484 won 32 of 32 on two fronts in corridors, the two it was tuned on. In the freighter's hold, a wide room, both
reviewers of another change saw foam stop short of the edge in main and in the change alike: bare green water, then
a see-through brown band. Printed through the front, the hold's columns read (mm deep, m/s) 0, 15 at 0.9, 43 at
1.4, 60 at 1.6: the column that leads was marked about 0.4 where the one behind it was marked 1, and one slower than
0.5 m/s was not marked at all. The metre-wide gaps between foam's rafts opened over the front as well.

## Decision

- A marked column hands its mark on to the next one along its flow, if that one is wet: a front is as strong at its
  edge as just behind it.
- Over a front there are no rafts: its foam is whole. Behind it they part as before.
- The spray reads `flood_spray::front` as it did: no more is thrown than was.

## Tried and lost

Foam that runs on ahead of its water and is new each 0.4 s, to make the front roll (branch `attempt/front-rolls`):
20, 23, 22 and 30 of 32 over four versions on the two corridors, then 14 of 32 in the hold, which it was not tuned
on. So a change to the water's look is confirmed on a flood it was not tuned on, with the bar set beforehand.

## How it was judged

Blind, two new reviewers, 16 pairs each against main: 32 of 32 (16 and 16). Half the pairs are the hold's front,
where the fault was found, half a corridor not looked at with this change until its pairs were made; it won all in
both. Realism 6.2 against 4.9. Pairs 5, 7, 8 and 11 were called close, by one or both.

## Consequences

- With fewer gaps the front can read as an even white roll, a carpet's edge, and as throwing less spray.
- Foam still slides along as a picture, and nothing in the front curls over.
