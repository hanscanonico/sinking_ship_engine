# 0482 — Thrown froth is finer near the eye

Status: accepted (2026-12-24)

Summary: Within 2 to 4.5 m of the eye a lump of thrown froth is down to half as wide and there are up to twice as many (`LUMP_FINE`, `FINE_OFF` in `flood_spray.rs`); no two hold as much air, each is darker under than over, and a lamp glints on it (`froth_color` in `sprites.wgsl`); 27 of 32 blind, on spray at fronts and doors

Changes: extends 0372 (froth where her water breaks) and 0477 (a flood's front tumbles)

## Context

Reviewers call the lumps near the eye "confetti", "popcorn" and "torn paper": matt, one grey all over and all
much the same size.

## How it was judged

Blind, two new reviewers, 16 pairs each against main, windows at the film's own size on spray: 27 of 32 (14 and
13), realism 5.5 to 5.0. At the doors 20 of 22 with the corridor's first front, 7 of 10 at the second front.

## Consequences

- The sum that thins splashes when the grains run out (0443) does not count the lumps near the eye double. Made
  to, it thinned every splash more (0.83 of what was asked kept, for 0.91 as before) for no gain: a step fills a
  quarter of the room at most, so twice as much still fits; 28,700 of 60,000 lumps were in the air at most.
- The glint hardly shows. Drops drawn out together over a front read as bright wire scribbles, as before.
- Still no strings or sheets join the drops to the water.
- It costs some 0.4 ms of the `clear` pass where a flood runs at the eye: 7.24, 6.54 and 6.38 ms with it, 6.24,
  6.06 and 6.57 without; runs of one build differ by up to 1 ms.
