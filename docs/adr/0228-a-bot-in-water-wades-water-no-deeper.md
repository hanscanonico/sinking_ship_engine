# 0228 — A bot in water wades water no deeper

Status: accepted (2026-12-18)

Summary: A bot in water wades water no deeper: with its own feet wet, water ahead no deeper by 0.1 m (`BotFooting::DEEPER`) is no danger, so a bot on a deck awash follows its route and no longer pushes at the shallowest wall; a bot whose bonus is gone no longer panics; the soak's trace says each bot's goal and next leg; bot changes are held to distinct bots stuck over 960 matches

## Context

A bot takes water ahead for a danger and turns from it (`BotFooting::danger_toward`), unless
it wades out by a route its refuge gave it (`heed_water`). On the tug, a bot fallen to the
towing deck once the sea was over it had a right route, through the deckhouse's doorway and up
to the forecastle, and never took a step of it: every heading led into water, so it was
pushed to the shallowest one, up her slope, into the deckhouse's wall, until it drowned
(tug, seed 4, seat 4, from tick 8820). The soak's trace could not say so: it showed the stick
and not where the bot was going.

Counting bots stuck also showed the count itself to be noisy. One bot stuck two minutes is six
episodes, and the same code gave 36 episodes over seeds 1 to 64 and 44 over 65 to 128: the
numbers ADR 0225 was accepted on (48 to 36) were too few to say much.

The same runs found a panic older than both changes: a bot that had chosen to take a buoy or a
bonus, gone before it set its goal, read the first of no points (`BotBrain::set_goal`): three
matches in 2880, and a match played by a person against bots would end with it.

## Decision

1. A bot whose own feet are in water takes water ahead for no danger unless it is deeper than
   where it stands by more than 0.1 m (`BotFooting::DEEPER`). Dry, it turns from water as
   before; open edges are dangers as before.
2. A bot whose buoy or bonus is gone has no goal that think, and hunts in its place as `take`
   already does.
3. The soak's trace says each bot's goal, whether it climbs or wades, and its next leg
   (`BotBrain::routed`).
4. A change to the bots is held to distinct bots stuck over 960 matches (the five small ships,
   8 seats, seeds 1 to 192), not to episodes over fewer.

## Consequences

- Bots stuck over those 960 matches, and episodes: before ADR 0225, 120 and 194; with it, 99
  and 150; with this, 77 and 124. On the tug 31 to 11. ADR 0225 stands by this measure too.
- Tried and left out: sending a pinched bot to open floor only when a walk straight to its
  goal fails (107 and 177: worse than ADR 0225 alone).
- The Titanic and the freighter over seeds 1 to 8: 2 episodes before, 5 now, four of them one
  bot in one match; no hard finding, the tick's cost unchanged.
- The matches that panicked play to their end (barque, seed 142, was one). No test holds it:
  the soak's quick set has no such match.
- Still stuck: bots at a bonus in a wheelhouse or a cabin on the steamer and the trawler, and
  bots standing still in a flooded room.
- The bots' goldens and the soak's digests are rewritten (18 of 20): bots in water walk
  differently.
