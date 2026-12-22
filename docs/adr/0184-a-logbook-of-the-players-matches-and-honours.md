# 0184 — A logbook of the player's matches, and honours to earn

Status: accepted (2026-12-18)

Summary: A logbook of the player's matches, and honours to earn: `logbook.json` beside the settings counts each match once the seat played has its place, by ship and in all (`shell::logbook`); twelve honours earned once; Main menu → Logbook on the credits' page, new honours said on the results

## Context

Nothing outlasted a match but its replay. A win, a long stand on a sinking deck, fifty matches
played: none of it was kept, and nothing was left to play for once a match was won.

## Decision

1. **A logbook** (`shell::logbook`), kept as `logbook.json` beside the settings: matches played
   and won, places in the first three, the longest run of wins, knockouts, shoves landed, time
   dry and the longest dry; and for each ship, played, won, best place, longest dry.
2. **A match is entered once the seat played has its place**: out, or at the result. Leaving after
   going over still counts it. A seat played here or online is entered; a match watched, a
   replay, or the bots' show is not.
3. **Twelve honours**, each earned once by what it says: a win, five minutes dry, three knockouts,
   a win without a shove, at night, among eight or more, online, three running, aboard every
   ship, ten wins, fifty matches, fifty wins. Their codes in the file never change.
4. **Main menu → Logbook** shows it, on the credits' page under its own title: the service, the
   ships, the honours earned and those still to earn. Honours a match earned are said on its
   results, under her fate.

5. **The menu's five quiet buttons are each as wide as their words**, in the largest of three
   sizes that leaves them room: five like columns cut "Paramètres" and "Repeticiones" short.

6. **A counted honour still to earn says how far along it is**: "Old salt — Win ten matches.
   (9 / 10)". The days running of the day's sinking (ADR 0190) count as none once a day is
   missed.

## Consequences

- A playtest keeps its own (its settings folder), never the player's.
- The file is read loosely: one that does not read is an empty logbook, an honour unknown is
  dropped, a number missing is nothing.
- Translated (es, fr); a test holds every word of it to both.
- Nothing the match plays changes.
