# 0332 — What holds a body puts it out a step a tick

Status: accepted (2026-12-22)

Summary: What takes hold of a body on its feet (a wall, a stair's rail, a prop, another body) puts it no more than 0.1 m a tick beyond its own way (`Movement::put_a_step`; ours only), the holding itself whole as before, so a body stepping up under a stair's rail is not put a radius aside at once; seats thrown 14,101 to 9,340 over 3,840 matches, those on their feet 5,091 to 216, the contact probe's findings 478 to 403

Changes: extends 0329

## Context

With two bodies in one another parting a step a tick (ADR 0329), 5,091 of the 14,101 seats
thrown over 3,840 matches were still on their feet, 3,668 of them on the trawler. Grouped by
place, by how the body stood and by what it stood on, nearly all her commonest were on her
stairs, each put 0.3 to 0.4 m across the stair and left on the one line, a body's radius off
its rail.

A body on the deck beside such a stair stands under its handrail, hung a head over the deck.
The stair's low end is under a step over that deck, so the body steps up onto it, and from
the tick its middle is on the stair the rail is one it ducks under no more (ADR 0292). It was
then held whole at once, up to its radius (0.4 m) in a tick.

ADR 0275, 0292 and 0309 each put one such place right by its shape. What they share is that
something of hers takes hold of a body already well within its reach.

## Decision

- **A body on its feet is put no more than `Movement::PART_STEP` (0.1 m) a tick beyond its
  own way** (`Movement::put_a_step`), whatever put it: a wall, a rail, a stair's side, a
  prop, another body. The rest follows at the next ticks. Its own way is measured as the
  soak's thrown are (ADR 0324): cut short or turned along a wall, it is still its own.
- **Holding stays whole.** The passes over walls, railings and bodies are as they were, and
  the cap comes after them. A body walking into what holds it goes no further in, and it is
  nearer to clear each tick.
- Ours only (`foot_round` over 0). In the air and swimming a body is put at once, as before.

## Consequences

- Over the same 3,840 matches (five ships, seeds 1 to 768, 8 seats), seats thrown fall from
  14,101 to 9,340:

  | | alone | by a seat |
  |---|---|---|
  | on its feet | 2,595 to 210 | 2,496 to 6 |
  | off its feet | 2,759 to 2,796 | 1,194 to 1,157 |
  | swimming | 2,630 to 2,888 | 433 to 445 |
  | into or out of a swim | 1,549 to 1,343 | 445 to 495 |

  The trawler's fall from 6,651 to 2,878. Bots stuck go from 72 to 78 and seats out from
  29,179 to 29,175, within what two sets of seeds differ by.
- Lone swimmers are up 10%, which the cap does not touch; ADR 0329 had them down 10%, with
  no cause found for either.
- The contact probe: 403 findings against 478.
- For up to four ticks a body may stand within a wall's or a rail's reach, where it was clear
  of it at once: a drawn rail may be seen in its side that long. The Titanic's doorways test
  allows a press that long and no longer.
- The bevels of ADR 0275 and 0309 stay: they say where a body is let in, this how fast it is
  put out.
- What is left is mostly off its feet or swimming.
