# 0329 — Two bodies in one another part a step a tick

Status: accepted (2026-12-22)

Summary: Two bodies in one another part at once by what their own speeds closed, and by 0.1 m a seat a tick (`Movement::PART_STEP`; ours only) for the rest, where the whole overlap parted in one tick; seats thrown 19,655 to 14,101 over 3,840 matches, those on their feet by a seat 6,485 to 2,496

Changes: extends 0324

## Context

ADR 0324 counted every seat thrown by its sort. The largest sort, a third of them all, was a
seat on its feet with another within 1.2 m: 6,485 of 19,655 over 3,840 matches.

Two seats whose bodies overlapped were moved apart in one tick by the whole of the overlap,
half each, however deep it was. Bodies come to stand deep in one another with no speed of
their own to answer for it: where a wall holds one back, where both come out of the water at
one place, where a third pushes them together. Each was then put up to a body's radius
(0.4 m) aside between two ticks.

## Decision

- **What their own speeds closed in the tick parts at once.** Two seats running into each
  other never go into one another further than before.
- **The rest of an overlap parts `Movement::PART_STEP`, 0.1 m a seat, a tick** (3 m/s), counted
  over all the bodies that seat is parted from in that tick, so a crowd moves it no faster.
- Ours only (`foot_round` over 0): under the reference's rules the overlap parts whole, as its
  goldens hold.

The exchange of speed between bodies that close, and what a shove or a throw does, are as
they were.

## Consequences

- Over the same 3,840 matches (five ships, seeds 1 to 768, 8 seats), seats thrown fall from
  19,655 to 14,101:

  | | alone | by a seat |
  |---|---|---|
  | on its feet | 2,879 to 2,595 | 6,485 to 2,496 |
  | off its feet | 2,820 to 2,759 | 1,511 to 1,194 |
  | swimming | 2,938 to 2,630 | 632 to 433 |
  | into or out of a swim | 1,694 to 1,549 | 696 to 445 |

  Every ship has fewer. Bots stuck go from 81 to 72, within what two sets of seeds differ by,
  and seats out from 29,176 to 29,179.
- Two bodies deep in one another are seen in one another for up to four ticks, where they were
  apart at the next.
- 2,017 of the 2,496 left on their feet by a seat are the trawler's.
- `game/sim/tests/squeezes.rs` holds the step; the bots' own goldens and the quick soak's
  digests are rewritten, as every match with a crowd in it moves.
