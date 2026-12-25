# 0500 — A full perch is left to those who have it

Status: accepted (2026-12-25)

Summary: While bots spar, a perch holds one for each 4 m² (`SPAR_ROOM`), the lowest seats first, and the others go for the next highest that stands clear of the water (`BotBrain::with_room`, `WalkGraph::highest_but`); bots are told of a lurch only in its last 5 s, as players are (`ShipPose::lurch_soon`), and one held by a wall as it rides stands after 1 s, not 3

Changes: revises 0206 (the bots' warning was the whole of hers), 0299 (3 s to 1); extends 0056 (sparring)

## Context

Most of the steamer's stuck bots were on her bridge, 3 m square and her highest floor. Followed
tick by tick (seed 32), all eight seats climbed it in the first minute and stood there packed for
six of the match's nine and a half, shuffling, with hardly a shove. Two rules made it:

- A sparring bot throws no shove that would send a seat off an edge (ADR 0056, 0081). On 9 m² every
  shove would, so nobody ever did, and nobody ever left: each had the highest ground there is.
- Her lurch is warned from when she loses her stiffness, minutes before (ADR 0206). Any place on
  the bridge is by her low side, so they rode a lurch out all that time, which comes before leaving.

## Decision

- **Room to spar, not room to stand**: with two on the bridge they still meet there, and the rest
  fight over the deck below, where a shove can be thrown. Who has it is settled by seat number, so
  no two bots take turns leaving.
- **Only while they spar.** In earnest a full perch is fought over, as before. And only for a perch
  two body heights clear of the water: with none, they crowd the highest.
- **Bots know of a lurch what players know**: one rule sets the chip and the bots' riding.

## Consequences

- 3,840 matches before and after: stuck 140 to 50 (the steamer's 99 to 13), falls 82,809 to 74,891,
  shoves landed 1.93 to 1.97 million, bonuses taken 471,068 to 486,747, seats out the same.
- Seat time packed with nobody shoving, on eight of the steamer's matches: 43% at worst, now 1%.
- The eye within the near plane under a floor 31 to 53 times: the steamer's stairheads, walked more.
- The bots' own goldens and 12 of the soak's 20 digests move.
