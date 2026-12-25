# 0541 — Water is white up to a thin wall

Status: accepted (2026-12-25); extended by 0542 (foam goes on to the wall)

Summary: Fast water whitens right up to a partition thinner than its column too: a wall was looked for at one place, 15 to 65 cm off, which from close by lay past a thin one, so its white stood off it as a stripe with bare dark water at the wall; the look goes there in steps of 10 cm (`WALLS_THIN` in `ripples.wgsl`); 27 of 32 blind

Changes: extends 0408 (the white along walls) and 0509 (how shallow it goes)

## Context

Reviewers had long named the line where water meets her walls: clean, and with dark water at it. In review 144 it was a
bathroom's tiled wall. With foam painted wherever `by_a_wall` said a wall was near, thick walls had it up to their
face, and thin ones a stripe 30 cm off and nothing nearer.

## Decision

- `by_a_wall` looks along its whole reach in steps no longer than a thin wall is thick.
- Speeds, depths, widths and how white are as they were. Tongues that climb a wall look 10 cm off, one step, so they
  are as they were too.

## How it was judged

27 of 32 blind (13 and 14), 7 of 10 in views not opened while it was made; the bar, set before, was 24 and 6. Realism 5.8 of
10 to main's 4.9. Moments were picked for the two builds differing, and five or so pairs were near the same picture.
Both were surest where foam went on to the wall. The two pairs beside a swimmer were 1 of 4, close calls.

Tried and dropped: white by how churned water is as well as by how fast it goes. In the tug's still engine room someone
wading left flat strips of foam along the stairs and walls.

## Consequences

- The freighter's hold is the same to the pixel, and the tug nearly so.
- The ripples' pass on the GPU: 0.53 ms, main's 0.48 and 0.51 over the same wave.
- The bathroom's wall is still mostly bare along its right half. Why was not found: its water may run too slowly.
