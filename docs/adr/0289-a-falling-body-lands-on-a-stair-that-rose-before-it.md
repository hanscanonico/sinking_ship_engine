# 0289 — A falling body lands on a stair that rose before it

Status: accepted (2026-12-20)

Summary: A falling body lands on a stair that rose before it: run off a ledge onto a stair rising the way it goes, it came over a part of the stair higher than its feet had been, fell under the steps and was put 0.4 m back down them; it now lands on a stair that was under its feet where it came from

Changes: builds on 0287

## Context

A falling body lands on the highest surface at or under where its feet were, read at where it
now is. A deck is as high there as it was a tick ago; a stair is not. A body run off a ledge
onto a stair that rises the way it goes came, in one tick, from over the stair to over a part
of it higher than its feet had been: no surface was "under where its feet were", it fell on
under the stair's steps, and the stair's body put it back down the stair until its feet met
them. On the steamer, off her forecastle into the well of the stair to her lower deck: 0.41 m
back in a tick.

## Decision

Under the round foot's rule (`foot_round` over 0), a falling body also lands on a stair that
is, at where it now is, no higher over where its feet were than the body went along her in
the tick, and that was under its feet where it came from.

## Consequences

- A test in `loose_furniture`: a seat run off a ledge onto a stair, the ledge's edge swept over
  1.4 m, is nowhere put 0.2 m by no speed of its own (0.22 m before).
- The probe: 520 findings against 522.
- What throws a body most is not a fall: of 125 throws the probe finds, 81 are bodies on their
  feet, a stair under them, met whole by what hangs over the stair (a deck's edge, a panel)
  the tick their head or feet reach it.
- Not seen by the owner.
