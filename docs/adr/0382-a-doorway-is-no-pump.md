# 0382 — A doorway is no pump

Status: accepted (2026-12-23); extended by 0383

Summary: Water passing from one cell's field into the next takes the slower water behind it along (`flood_field::through`), so a doorway runs no faster than its drop pays for, and an opening lets water in at the speed of its drop onto the water already standing there (`pour_in`): the hill of water that stood metres over the level in the Titanic's corridor is gone; 26 of 32 blind

Changes: revises 0159 (the speed at which water enters, and passes from cell to cell)

## Context

Every blind review of the water since ADR 0347 named the same fault first: in the Titanic's F deck
corridor the flood stood as a smooth hill that never broke, never moved, and ended in a moulded lip
at each door. It had been taken for a fault of how the water is drawn, and shading, foam, froth and
waves were each changed for it.

The heights themselves, printed along the corridor, said otherwise. At the doorway between two of
her cells the water stood at -8.6 m on the side it came from and at -7.6 m, a metre higher, on the
side it ran to, with 5 m/s (`FASTEST`) through the doorway between them. The sim had the far side at
-8.2 m. The field was pumping water uphill, by two faults:

- Between two columns of one deck the speed is worked out with the momentum of what follows
  (`Pool::speed`). Between two decks (`join`) it was not: the slope pushed the doorway's water every
  step, only the floor's drag held it, and it ran at the limit.
- An opening let water in at the speed of the whole depth outside over its foot, up to 4 m/s,
  however deep the water already stood inside.

## Decision

1. **A doorway's water takes along what follows it** (`through`): slower water coming up to it slows
   it, as between two columns. Its speed settles at what its drop and the speed it came with pay
   for, `v² = came² + 2 g drop`, held by a test both ways through.
2. **Water let in is driven by its drop onto the water inside**, or onto the opening's foot where
   that is higher. An opening under water on both sides pushes only by the difference.

Nothing of the sim changes: the field is still eased to its volumes, and is presentation only.

## Consequences

- The corridor's water lies within some 0.4 m of the sim's level, along her list, and runs at 1 to
  2.3 m/s. It still stands 0.3 m higher past the doorway than before it: what the sim lets into the
  far cell is added there. A swimmer in it is seen better.
- Two blind reviewers took it over main in 26 of 32 pairs (realism 5.9 to 4.8 of 10): all 12 of the
  view down the corridor, 9 of 10 along its right side, 5 of 10 along its left, where main's water
  broke white at a bathroom's door as this does not. The white water there was paid for by the hill.
- Left to do, as they named it: surf where a real drop makes it, water that runs up a wall and wets
  it, foam with thickness.
