# 0225 — A bot in a lane no square fits makes for open floor

Status: accepted (2026-12-18)

Summary: A bot in a lane no square fits makes for open floor: a search that settles its own square alone sends it to the nearest square with two beside it that a walk straight reaches, not at its goal through a railing (the trawler's galley, 42 s); the bots' goldens and the soak's digests rewritten

## Context

A bot's way over a floor is searched on squares a body stands on (`BotFloorWay`). Found none,
it walked straight at where it was going. In the trawler's galley the strip beside each
stairwell is a body wide, a railing on one side and the deckhouse's wall on the other: a body
slides along it, and no square fits it. A bot shoved into the strip found no way from there
and walked into the railing for 42 s, until the water came (quick soak, trawler, seed 3).
The same held wherever a shove, a climb or the sea left a bot between things.

## Decision

1. A search that settles the bot's own square and no other says it is in such a lane
   (`pinched`). Then it makes for the nearest square within 3 m that a body stands on with two
   of the four beside it, and that a walk straight reaches; none such, it walks at where it
   was going, as before.
2. A square under two squares off is left out: a bot on a pedestal would stand on it for good,
   where walking at its goal takes it off the edge.
3. In such a lane the search is asked again at every look: it settles one square and costs
   nothing, and the first look from open floor finds the way.
4. The trawler's data stay as they are: the strip is hers, and other ships have such lanes.

## Consequences

- The soak's stuck episodes, the five small ships at 8 seats over seeds 1 to 64 (320
  matches): 48 before, 36 now; the galley's strip 5 to none. The Titanic and the freighter
  over seeds 1 to 8: 9 before, 2 now. No hard finding in either. Bots stuck climbing out at a
  match's end, and at a bonus on the steamer's deck, are other faults and remain.
- Every match of bots plays otherwise from the first such look on: the quick soak's 20
  digests are accepted anew, and the bots' own goldens rewritten (ADR 0059): 66 of the floor
  ways' 750 cases, those that found no way from a square with none beside it, now aim at
  open floor.
- Not checked: crowd matches of 64 seats beyond the tests; whether a player sees a bot step
  back out of a lane as sense or as a twitch.
