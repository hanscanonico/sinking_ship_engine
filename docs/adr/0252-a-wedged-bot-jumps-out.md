# 0252 — A wedged bot jumps out

Status: accepted (2026-12-19)

## Context

A shove can leave a body where it could not have walked: between two pieces and a wall, in a
slot narrower than a body. On the Titanic's E deck a bathroom's bath, its basin and its wall
leave such a slot, 0.6 m wide for a body of 0.8 m. A bot shoved into it (seed 7, seat 5, all
eight seats at a bonus in and round that bathroom) stayed there for over 5,000 ticks: its way
over the floor is searched with a body leaner than hers (ADR 0225 sends it to the nearest
open floor, through that same gap), and its stick turned a quarter each way moves it 4 cm. A
player there jumps: the bath is 0.6 m high and a jump 0.9 m. A bot never pressed Jump.

The soak that showed it was the pantry's (ADR 0248), though no piece of that change stood
near: its stuck findings on the Titanic rose from 25 to 36 over 64 matches as the matches
went other ways.

## Decision

1. A bot is wedged when it has got nowhere through two rounds of looking for another way
   (`BotHeadway::gets_nowhere`, 2 s) and no step a body's radius long, any of eight ways,
   leaves a body standing where it saw itself (`BotFloorWay::hemmed`). The place is the one
   it saw, not the one it reckons: held still, its reckoning may stand inside a wall.
2. Wedged, on its feet on a floor it grips, not charging, not lapsing and not exhausted, it
   jumps (`BotBrain::leaps`): Jump pressed alone and afresh until it leaves the floor, its
   stick held one way through the air, its shoves held back, for 1.5 s at most. Then its
   stick's turns and its shoves have 1.5 s before the next.
3. The way is read from her floor, not from where the bot was going (`leap_ways`): of
   sixteen ways, those where a body stands 0.8, 1 or 1.2 m off and nothing higher than 0.63 m
   (seven tenths of a jump) lies on the line there, a railing never crossed; the nearest
   landing first, then the nearest to its own way. Still wedged after a jump, the next best
   way has its turn. None such, it does not jump: never off her, never at a wall.
4. Past its grip angle it does not jump: a body in a lane on a deck heeled 51° (the trawler,
   quick soak, seed 4, where it jumped before this item) is the sinking's business.
5. Her data stay as they are: a shove finds such slots on every ship, and a player gets out
   of them the same way.

## Consequences

- Two tests stage the bathroom: a bot put in the slot is a metre off in one jump within 8 s,
  and one put at the end of the strip between the bath and the wall within 12 s. In the game
  a bot in the player's seat, put there, jumps 3.6 s later and walks out of the door.
- The match that showed it (Titanic, seed 7, 8 seats), played again alone: wedged at tick
  3399, seat 5 is out at tick 3958 after four jumps, the first three landing back with seats
  1 and 3 on the bathroom's only free floor; it had 9 stuck findings and has none. The
  match's stuck findings went from 12 to 5: what is left is the crowd, one seat in the
  bathroom's corner and two in the passage 1.03 m wide beside it, all at the same bonus.
- The bots' own goldens and the quick soak's 20 digests stand unchanged: no bot of theirs is
  wedged on a floor it grips.
- Not judged yet as ADR 0228 asks: the 960 matches of the five small ships, before and
  after, and the 64 of the Titanic were stopped by the machine's low memory at 640 and 27
  matches, before they wrote their reports. Their logs are of an earlier form (the bot's own
  way for item 3, no item 4): 32 of the 640 matches ended otherwise, matches with a stuck
  finding went from 29 to 27 and the findings from 83 to 72, with no hard finding.
- Not checked: a crowd of 64 seats; whether a player sees the jump as sense. A bot wedged
  under what a jump does not clear (a wardrobe on every side) stays where it is, and so does
  a crowd in a passage a body wide.
