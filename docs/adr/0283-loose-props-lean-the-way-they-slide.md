# 0283 — What is drawn of a loose prop leans the way it slides

Status: accepted (2026-12-20)

Summary: What is drawn of a loose prop leans the way it slides: her loose furniture and wares tip about their foot by their speed (0.03 rad a m/s over 0.2, 4 degrees at most), read from the frame's two snapshots, and stand upright at rest; the sim knows nothing of it

Changes: builds on 0255, 0280

## Context

Her loose furniture and wares (ADR 0255, 0280) are boxes and circles that never turn or tip:
shoved, a wardrobe or a barrel slid away bolt upright, as if on a rail. Tipping them in the
sim would change what holds a body, and her contacts must stay whole or nothing (ADR 0279).

## Decision

What is drawn of a loose prop on her deck leans about its foot the way it slides: 0.03 rad for
each metre a second over 0.2 m/s, 0.07 rad (4 degrees) at most. Its speed is read from the two
snapshots the frame lies between, so the lean rises and falls without a step, and friction
stands it upright again as it stops. Under 0.2 m/s it stands upright: what her list creeps
along does not nod. One afloat keeps its own lean. The sim knows nothing of it.

## Consequences

- `loose_view::furniture_moved` leans it (`slide_lean`); a test holds a chair upright at rest
  and crept, leaned 0.054 rad at 2 m/s and no further than 0.07, its foot where the match has it.
- On the GPU a seat run into the tug's forecastle barrel tips it away as it goes.
- The looks are the same, 19 of 19: nothing in them slides.
- Her cargo and what a seat holds are drawn as before; a prop still never turns about its
  height by more than ADR 0255's 0.16 rad, and never falls over.
- Not seen by the owner.
