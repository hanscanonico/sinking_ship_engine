# 0389 — A cornered body rests, however far it is thrown back

Status: accepted (2026-12-23)

Summary: `corner_rest` is 0.4 m (0.045 before): a body on its feet with no way along what holds it, put back against its way, stays where the tick began and stopped; walls beside a stair threw one back 0.2 to 0.4 m every fourth tick for as long as the stick was held; over 3,840 matches seats out are level, stuck bots 108 to 125, 48 of the 51 come untouched by the rest

Changes: revises 0374 (item: `corner_rest` is 0.045 m)

## Context

The contact probe held four strong shakes on the Titanic, all beside a stair: a body slides into a
place narrower than itself for three or four ticks, gathering speed, meets its end and is put back
0.1 m, stopped, and starts again. ADR 0374 tried `corner_rest` at 0.06 and 0.08 for these and won
one or two walks. What was missed is that `put_a_step` caps the way back after the rest is judged:
the walls ask for 0.2 to 0.4 m.

## Decision

- **`corner_rest` is 0.4 m.** At 2 m the probe answers the same, walk for walk. What keeps the
  rest from holding a body that could go on is not the length but its two other tests: the tick
  took it against its way, and no slide along what holds it is free.

## Consequences

- The contact probe goes from 365 findings to 360: buzz 48 to 43, the others level. Of the four
  strong shakes three are gone and one walks 0.50 m in its half second instead of 0.82.
- Over 3,840 matches each way (five ships, seeds 1 to 768) seats out go from 29,175 to 29,173 and
  bodies thrown from 351 to 362, all but one of them swimmers.
- Stuck bots go from 108 to 125: 74 in both, 34 gone, 51 come. Each of the 51 was played again
  with every rest over 0.045 m logged: 3 had one in the 20 s they were stuck, 48 had none, so
  theirs is another match, not the rest. The same log counts about 11 such rests a match.
- The rules' hash changes: replays from before play no more.
