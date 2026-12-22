# 0081 — A sparring bot's shove checked as the sim throws it

Status: accepted (2026-12-10); revised by 0107, 0356

Summary: A sparring bot's shove checked as the sim throws it: its look held through the windup, every way in the autoaim's cone probed, further down a deck that pulls, none past the stand limit

Changes: revises 0056 (how a bot spars: the line to the seat it saw was not the shove the sim threw)

## Context

The quick soak's matches all ended with nobody left, long before she had sunk. Every knockout of
its 20 matches was traced to its cause (152 seats; a throwaway probe, not kept):

- 71 (47%) went into the sea by a shove a bot threw while it was still sparring (ADR 0056: no
  shove that sends a seat at water, an open drop or a railing within the spar margin), at a
  median 28% of her sinking, a tenth of her under.
- 75 slid, fell or were flooded where they stood with nobody's shove: 71 of them on a deck
  past 23°, 57 past the stand limit (35°), where nobody stands. That is her sinking, not the
  bots: in 15 of the 20 matches seats went on a deck past 35°, and the match was over a median
  7% of her sinking after the first of them.

The sparring check was right about the line it checked and wrong about the shove:

1. The sim sends a shove where its thrower looks as the windup ends, three ticks after the
   press (more under a hit-stop). The bot went on turning its look, up to 24° a tick, at its
   walk or at a threat: 52 of the 71 shoves had turned over 20° since the press.
2. The sim then turns the shove on the nearest seat within the autoaim's cone (30°) of that
   look, and sends that way every seat within the shove's cone. The bot sees seats 7 ticks late
   and they are a body's width apart: between its view and the throw a seat moves half a metre
   (median), the bearing 15°. Carrying seats on at their seen velocity predicted it worse.
3. Past the grip angle a deck carries a shoved body further down it (5.3 m at 30°, 2.9 m
   level), and past the stand limit it does not stop.

## Decision

Sparring only; a bot that fights (no spar margin left) shoves as before.

1. **The look is held through the windup.** From a sparring press until its windup's ticks are
   through, the bot does not turn its look (`BotBrain::aims_until`).
2. **Every way the sim may send it is checked.** `BotTargeting::spares` takes the look, and for
   each seat within reach and within the shove's cone plus the autoaim's of it (as seen, and
   carried on by its seen velocity) probes for an edge within the spar margin along the look
   and along the autoaim's cone either side of it.
3. **Down a deck that pulls, by the carry there.** A probe's reach grows by how much further a
   shove carries down the slope (`carry_down`: through the stagger against the pull, then to a
   stop on its feet), by the share of the way that runs downhill.
4. **Past the stand limit, no shove.**

## Consequences

- Same seeds, before and after: seats out by a sparring shove 71 → 13 of 152 on the quick set,
  62 → 11 on seeds 5 to 8, 11 → 2 of 64 on the Titanic and the freighter. Seats still in at a
  quarter of her sinking 82% → 97%, at half 45% → 63%; median time out 0.47 → 0.55 of it.
- Matches are no longer: the seats spared go with the others when her deck passes the stand
  limit. Outlasting that is another matter (where the slope will pin a bot), not decided here.
- Fewer shoves land while they spar, most on narrow decks, where a railing is within the margin
  of some way in the cone: 12 669 → 10 795 on the quick set, the steamer's 2 716 → 1 182.
- A sparring bot no longer shoves a seat along a railing a metre off: the sim may turn that
  shove 30° into it (`intents::on_a_level_ship_a_bot_spars` stands its target 3 m inboard).
- The bots' goldens and the soak's digests moved (ADR 0059): `whole_matches`' three and all 20
  of `game/bots/soak_baseline.txt`. The rules' goldens did not.
