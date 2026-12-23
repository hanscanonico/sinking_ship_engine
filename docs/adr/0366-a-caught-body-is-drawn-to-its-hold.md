# 0366 — A caught body is drawn to its hold

Status: accepted (2026-12-23)

Summary: A body that catches a railing or an edge is drawn to where it hangs 0.15 m a tick (`Movement::REACH_STEP`; ours only), no longer put there at once; the soak counts the thrown across the floor a body stands by and allows a climb its stride; seats thrown 1,191 to 487 over 3,840 matches, both counted so

Changes: extends 0106, 0359; revises 0324 (what the soak counts as thrown)

## Context

With every body put out a step a tick (ADR 0359), the soak still found 3,483 seats thrown over
3,840 matches. The steps of a tick, logged one by one, showed three things:

- Many were no throws. The soak measured across her deck's plan. For a body standing by another
  of her faces, on her side, that plan holds its up and down, so a fall or a rise read as a
  throw.
- The last tick of a climb moves a body its stride at a walk, with no speed said, and read as a
  throw too. The ticks before it were not looked at.
- The rest were mostly catches: hands that take a railing or an edge (ADR 0106) placed the body
  where it hangs in one tick, up to 0.8 m away.

## Decision

- **A body in the air that catches a hold is drawn to where it hangs**, no more than
  `Movement::REACH_STEP`, 0.15 m, a tick: five or six ticks for the longest reach. It holds from
  the tick it catches. On the way its speed is its hands' along the hold, so that let go of, it
  is not flung by the reach. Ours only (`foot_round` over 0): under the reference's rules it is
  placed at once.
- **The soak counts the thrown across the floor a body stands by**, its move and its speed both
  turned to its frame, and takes a walking stride off what a climb moves it, its last tick
  included. Every tick of a climb is now looked at.

## Consequences

- Over 3,840 matches played with and without the reach on one main (five ships, seeds 1 to 768,
  8 seats), both counted the new way, seats thrown fall from 1,191 to 487:

  | | alone | by a seat |
  |---|---|---|
  | on its feet | 19 to 21 | 2 to 1 |
  | off its feet | 588 to 70 | 94 to 20 |
  | swimming | 349 to 343 | 31 to 31 |
  | into or out of a swim | 94 to 1 | 14 to 0 |

  Bots stuck go from 106 to 107 and seats out from 29,173 to 29,174, within what two sets of
  seeds differ by.
- Counts of the thrown from before this ADR are not comparable with those after it.
- What is left is mostly swimmers: 374 of the 487.
- A body's move up or down in a tick is still counted by nothing.
