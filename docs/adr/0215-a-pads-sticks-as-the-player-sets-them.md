# 0215 — A pad's sticks as the player sets them

Status: accepted (2026-12-18)

Summary: A pad's sticks as the player sets them: a dead zone of 5 % to 50 % of a stick's reach (20 % as before) and the sticks swapped, in Settings → Controls; the engine reads a stick past the dead zone it is given (`Pad::left_past`), the game's in `applied::Sticks`; the menus keep the left stick; the hints name the stick that walks

Changes: revises 0164 (a dead zone of 0.2 for everyone)

## Context

A stick was dead under 0.2 of its reach, for everyone (ADR 0164 item 3), and the left walked
while the right looked. A worn pad drifts further than 0.2 and its seat creeps or its look
turns by itself; a tight new one could answer sooner. A left-handed player, or one with the
use of one hand, walks with the right stick: every game sold for a pad offers both settings.

## Decision

1. **Settings → Controls has "Stick dead zone"**, 5 % to 50 % of a stick's reach, 20 % by
   default (`stickDeadZone`): what was there, so nothing changes unasked.
2. **And "Swap sticks"** (`swapSticks`): the right walks and the left looks, in the match, as
   the ghost and in the free eye's flight.
3. **The engine reads a stick past any dead zone it is given** (`Pad::left_past`,
   `Pad::right_past`); its own 0.2 stays for whoever asks nothing. The game's settings are
   read into `applied::Sticks`, carried with the look's.
4. **The menus keep the left stick and the d-pad**, with the engine's own threshold: a menu
   is stepped, not steered, and a swapped hand still finds the d-pad.
5. **The hints name the stick that walks** ("Right stick" once swapped), and follow the
   setting as it is changed.

## Consequences

- ADR 0164 item 3's 0.2 is now the default, not the rule.
- Seen on the GPU by a script's pad, in French, swapped and at 40 %: the right stick walked
  the seat; the left held at 30 % for three seconds turned the look by nothing, and at its
  rim turned it. In two earlier runs the look moved 3.6° while the stick was inside its dead
  zone, and two runs made to find it again showed none. Its likely cause, found after: a
  script that played the seat by its keys or pad let the real mouse's movement through, so a
  hand on the owner's mouse turned the look. A scripted seat now leaves it out.
- No real pad was held, and no drifting one.
