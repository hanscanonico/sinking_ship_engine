# 0181 — A blow felt in the hands, and by its strength

Status: accepted (2026-12-17)

Summary: A blow felt in the hands, and by its strength: a pad's two motors shake for blows, falls, the strike and a held shove (`drawing::rumble`, `Ctx::rumble`), only with the pad in hand and the match under it, scaled in the settings; the view kicks up to 1.7 times further for a charged shove

Changes: revises 0060 (the kick's size) and 0164 (a pad that did not rumble)

## Context

A pad played the whole game and never shook. A tap and a shove charged to the full kicked the view
by the same angle, so only the distance slid told them apart.

## Decision

1. **A pad's two motors** (`drawing::rumble`): the strong one for a blow taken, a fall landed, the
   strike and her lurches; the weak one for a blow given and, rising as it fills, a shove held. A
   pulse fades, and a weaker one never cuts a stronger short. Worse to take than to give.
2. **The engine only turns the motors** (`shoal_app`, `Ctx::rumble`): what a frame asks holds until
   the next, so a frame that asks nothing stops them. Through `gilrs`, on the pad in hand.
3. **Only with the pad in hand and the match under it**: still in a menu, paused, with the window
   unfocused, on the keyboard, or watching another seat. Settings → Controls → Vibration scales it.
4. **The view kicks by the shove's charge** (`ViewKick`): up to 1.7 times a tap's angle, given or
   taken. The view kick setting still scales it, to nothing.

## Consequences

- `gilrs` tells a driver every 50 ms, so a pulse lasts 0.12 s at least.
- A pad with no motors, or whose driver refuses, plays on without.
- Tested without a pad: the pulses, and that asking a machine with no pads is safe. **Not yet held
  in a hand.**
- Nothing the match plays changes.
