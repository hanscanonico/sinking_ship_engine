# 0110 — Fine steps for fast bodies

Status: accepted (2026-12-12)

## Context

With every copy adding the whole (ADR 0104, 0109), a seat may hold twenty Sprints or twenty High
jumps (spec Q14), and move metres in a tick. Its body must never pass through a wall, a floor, a
ceiling or a railing. A tick's planar move was already cut into steps of at most one body radius,
each ending with walls having the last word, which holds a body out of any wall however thin.
Falls and ceilings, though, were met once a tick, from the feet at the tick's start: a fast slant
could cross a box's top inside one tick and be found under it.

## Decision

1. The planar steps stay as they were, so ordinary play is unchanged.
2. When a body's planar move or its rise in a tick is past `fast_radii` (2) body radii — 24 m/s,
   which nothing in the plain rules reaches — the tick goes **fine**: `ceil(move / (r ×
   fine_step))` steps, `fine_step` 0.25 radius, and every step meets ceilings and the ground from
   its own start, as a tick does: the feet before the step are the step's. Both are in
   `data/rules/brawl.json`.
3. The count follows the displacement, so a body twice as fast takes twice the steps, and an
   ordinary body none of them.
4. Climbers and seats hanging by a hold (ADR 0106) are out of the move, so out of its steps; a
   scramble is slow (at most `scramble_pace_low`) and never makes a tick fine by itself.

## Consequences

- Nothing in a match without such speeds changes: the goldens and digests that moved did so
  with ADR 0109's data, not with this.
- A body at 1200 m/s takes some 400 steps a tick: costly, but only for that body and tick.
- Tested in `game/sim/tests/fast_bodies.rs`: thin walls at 5 to 3000 m/s, twenty Sprints into a
  wall and a railing, twenty High jumps under a deck and in the open, and a fall at any speed
  landing on a top it crosses (which fails without the fine steps).
