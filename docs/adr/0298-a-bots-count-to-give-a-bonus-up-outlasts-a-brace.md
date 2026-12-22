# 0298 — A bot's count to give a bonus up outlasts a brace

Status: accepted (2026-12-21)

Summary: A bot's count to give a bonus up (ADR 0113) stops while it leaves off going for it and goes on after, where each brace or shove began it again: bots walked at a wall by a bonus for minutes; distinct bots stuck 245 to 119 over 1,920 matches

## Context

Main's bots got stuck more within a day: 174 distinct bots in 1,920 matches (five ships, 8
seats) at one main, 272 at a later one. The same 960 matches run on either side of ADR 0291
(a grab press waits a moment) gave 92 before it and 123 after: with it, 16% more bonuses
are dropped, and more of them lie where a bot cannot get to them.

That showed an older fault. Of the 245 stuck at main, 133 were going for a bonus and 58
were bracing by one: walking at a wall with the bonus behind it, for minutes. A bot gives a
bonus up after `bonus_give_up_s` (6 s) no nearer to it and lets it be for `bonus_forsake_s`
(ADR 0113). But the count began again each time the bot did anything else for a tick: a
brace at a windup, a shove, a stagger read as a turn away. Two bots at one wall brace at
each other every few seconds, and neither ever gave the bonus up.

## Decision

While a bot leaves off going for the bonus it was chasing, its count stops; when it goes
for it again, the count goes on from where it stopped (`paused_at`). It begins again only
with another bonus, or none.

## Consequences

- 1,920 matches against the same main: distinct bots stuck 245 to 119 (going for a bonus
  133 to 42, bracing 58 to 26; the barque 63 to 13, the steamer 136 to 67). Bonuses taken
  +3.3%, seats out the same, shoves landed -5.7%: fewer bots stand shoving each other at a
  wall.
- The bots' own goldens and 13 of the 20 soak digests move.
- ADR 0291 stands as it is: what it added is more loose bonuses, not the fault.
- Left: the 119. The largest groups are bots riding (20), climbing out (20) and still going
  for a bonus (42).
