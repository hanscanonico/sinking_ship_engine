# 0295 — A stair's rail is drawn from where it holds

Status: accepted (2026-12-20); extended by 0412 (a side rail a deck cuts off)

Summary: A stair's rail is drawn from where it holds: her data rails a stair's side down to 0.8 m short of its foot and her ways cross stair feet, so a body walked through the drawn rail's first post; the drawn rail now begins where her data's does (`stair_fittings::unrailed`), three steps up

## Context

A dressed stair's handrail was drawn from its foot to its head. Her data rails a stair's side
from its head down to about 0.8 m of run short of its foot, as the reference has it, and her
layouts count on that: bodies cross stair feet (the Titanic's after ladders, the stokehold's
way out). So over its lowest three steps a drawn rail held nobody, and a body crossing a
stair's foot walked through its first post and both bars: 87 of 162 stair sides on the six
smaller ships. Railing those feet in her data was tried three times and fails her ways (the
last time four behaviour tests, with the panels that bar another stair left out).

## Decision

Where her data rails a stair's side, the drawn rail's first post stands where that rail
begins (`stair_fittings::unrailed`), and its posts are spaced over what is left; under 0.4 m
of it, none is drawn. A side her data does not rail is drawn as before, foot to head: most
run along a wall.

## Consequences

- The steamer's bridge stairs: the rail begins three steps up. No body walks through a post.
- Nine looks move, by the rails of the stairs in them (steamer-deck, ferry-car-deck, the
  Titanic's from outside, barque-deck) and, in freighter-flooding, by a few pixels at its
  top corners, alike on three takes: that shot has moved with each change to what is drawn
  or cued, and what ADR 0294's commit said of its drip was a guess. Every ship's drawn
  digest and the steamer's fittings count move.
- Withdrawn (ADR 0296): 22 sides were said here to be railed nowhere and to hold nobody. The
  survey's seats swam there; in a match those rails hold.
- Not seen by the owner.
