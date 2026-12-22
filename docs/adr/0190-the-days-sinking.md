# 0190 — The day's sinking

Status: accepted (2026-12-18)

Summary: The day's sinking: one ship and one seed a day from the day's number alone (`shell::daily`), a button for it under Play, the day's best and the days running kept in the logbook, and a thirteenth honour for seven days running

## Context

The logbook (ADR 0184) gave a player something kept, but nothing to come back for tomorrow, and
no match two players could compare: every match is of a seed drawn for it.

## Decision

1. **Each day has one sinking** (`shell::daily`): a ship of the fleet and a seed, both from the
   day's number alone, so every player has the same that day. The day turns at the player's
   own midnight. The rest is as a new match has it: eight seats, the bots' usual tier, bonuses
   on, her sinking at its own pace; the time of day stays the player's setting.
2. **The menu has its button under Play**, saying her name, and the best place made of it once
   played: "Today's sinking · Freighter · best 2nd". It may be played as often as wished.
3. **The logbook keeps the best of the day** (the better place, then the longer dry) and counts
   the days played, the days running and the longest such run. Only the last day's best is
   kept. Its page says the days played and the longest run.
4. **A thirteenth honour, Seven tides**: the day's sinking played seven days running.
5. Play again after it is an ordinary match of a new seed, not the day's again.
6. **Its results say the day's standing** under her fate: "Today's sinking · best 3rd · 4th day
   running", the best made of the day so far and the days played running.

## Consequences

- No server knows of it: two players compare by saying so. A table of the day's results
  would need the server to keep them.
- A clock set forward plays tomorrow's; nothing is at stake but the player's own logbook.
- The fleet growing changes which ship a day has, for days to come and past alike.
