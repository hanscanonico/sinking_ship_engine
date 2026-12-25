# 0507 — Room to turn in at a stair's head

Status: accepted (2026-12-25)

Summary: Where a wall stands a body's width past a stair's head, the railings round its well begin a step down the stair (0.4 m), not at the head: the trawler's stores stair and the steamer's two after stairs; a stair's drawn handrail ends where its well's railing does (`stair_fittings::unrailed_head`)

Changes: extends 0295 (the drawn rail begins where her data's does, at the foot)

## Context

Most of the trawler's stuck bots, 13 to 20 in 768 matches, stood at one place: the head of the stair
from her crew mess down to her fore stores. Its landing is 0.8 m from the wall's face to the ends of
the well's railings, exactly a body's width, so it was passed only on a perfect line. From the
stair a body could not turn out, and the strip on its far side was a trap. The steamer's two after
stairs stop bots the same way, their railings' ends on the line of the head.

## Decision

- **The railings begin a step down**: over the first 0.4 m of the stair the floor has dropped by no
  more than a step (`step_height`), so there is nothing there to be kept from, and the landing gains
  that much. The deck, the stair and the walls stay.
- **Only where bodies stick.** Every head on the three small ships with 0.9 m or less was tried: the
  contact probe found 24 more bodies sunk in a stair's side for a tick or two, at heads where no
  bot stuck. With these three it finds 4 more, all on the steamer.
- **The drawn handrail follows**: it stood from the head, now outside the well's railing and in the
  way walked. It ends where the railing does, at most 0.5 m down; six of the Titanic's crew stairs,
  railed short in her data already, are drawn so too.

## Consequences

- 1,536 matches of the two ships before and after: stuck 32 to 9 (the trawler's 20 to 1, the
  steamer's 12 to 8), shoves landed 835,908 to 845,627, falls 56,952 to 56,460, seats out the same.
- Her data changes, so replays recorded on these two ships no longer play.
- The bots' own goldens and 5 of the soak's 20 digests move.
