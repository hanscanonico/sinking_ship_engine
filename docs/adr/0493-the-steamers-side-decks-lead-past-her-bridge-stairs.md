# 0493 — The steamer's side decks lead past her bridge stairs

Status: accepted (2026-12-24)

Summary: The steamer's two stairs to her boat deck are 1.05 m wide, not 1.4, so 0.86 m of side deck is left between each and the railed steps down to her hold's wings, where 0.5 m shut the deck to every body and wedged bots; and the netted shelves over the stows of her holds, the freighter's and the Titanic's are solids of `stows` too, so a head from the top of a low stack stops under one

Changes: 0486 (its shelves were drawn only)

## Context

Bots pressed into the gap beside those stairs and stayed (31 of 768 matches after ADR 0485, 20
before it): 0.5 m between the stair's side and a railing's end, on what looks an open deck. Players
met the same: either side deck ended there. Most of her other stairs are 1.1 m wide.

## Decision

- **The stairs are narrower** at their outer side, their stepped side rails with them. Moving the
  railed steps outboard was left: they stand in her hold's wing and her deck's openings.
- **The shelves** (`hold_fittings::RACK`) are laid by the `stows` example after her stows, boxes as
  modelled: 1.8 m by 0.55 m, 1.87 to 2.31 m over the floor, so a body walks under one.

## Consequences

- 768 matches on the steamer: stuck 99 (129), none beside those stairs; shaken 140 (149), an eye in
  a solid 17 (29), thrown 2 (0). Most of what is stuck now is a crowd on her top deck.
- 62 shelves: 48 of the freighter's, 12 of the steamer's, 2 of the Titanic's.
