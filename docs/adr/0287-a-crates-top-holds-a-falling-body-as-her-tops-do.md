# 0287 — A crate's top holds a falling body as her tops do

Status: accepted (2026-12-20)

Summary: A crate's top holds a falling body as her tops do: a stood prop's top meets a body off its feet by the round foot's reach, so walking off a crate no longer puts it 0.28 m out in a tick, and a falling body lands on a top a micron over where its feet were, a metre's fall ending a rounding under it

Changes: builds on 0271, 0280

## Context

A body off its feet meets her tops by a round foot (ADR 0271): past a ledge it slides off and
is not put a radius out in one tick. What stands on her decks alone, her cargo and since ADR
0280 her wares, was left out of it, and two things followed, both found on the steamer's
forecastle, whose edge is a metre over a crate's top.

- A seat walking off a crate's top was off its feet with its middle past the crate's edge and
  the rest of its body over it; a tick later its feet were under the top, and the crate's side
  put it out whole: 0.28 m in a tick at a slow walk.
- A fall is summed tick by tick, and a metre's fall ends a rounding under the crate's top. A
  body that came over the crate on the tick after its feet reached the top's height was taken
  to have been under the top already: it fell into the crate, and was put out of it by 0.4 m
  or pinched between it and a wall.

## Decision

Both hold under the round foot's rule (`foot_round` over 0), so the reference's rules are
untouched.

- A stood prop's top holds a body off its feet by the ball's reach, as a blocker's does.
- A falling body lands on a top no more than a micron over where its feet were
  (`Movement::LAND_HAIR`).

## Consequences

- The probe: 522 findings against 548, both with swimmers left out of it.
- Two tests in `loose_furniture`, each failing without its half.
- What is left on the steamer's forecastle is a body falling fast into the well of a stair
  and meeting the wall under the deck's edge: at 10 m/s it passes the ball's whole reach in
  one tick. Only what is drawn of it is eased (ADR 0279).
- Not seen by the owner.
