# 0209 — The player's own brightness

Status: accepted (2026-12-18)

Summary: The player's own brightness: a slider in Settings → Graphics, a stop either way in tenths, added to the meter's compensation with its limits and the night's hold moved alike (`applied::exposure`), read each frame; at 0 nothing changes

## Context

The frame is exposed by a meter (ADR 0002), within limits each time of day sets (ADR 0042) and,
at night, under a hold on its highlights (ADR 0095). That is tuned on one screen in one room.
A night match stands at an exposure of -5 EV with a fifth of the frame black: on a dim laptop
panel, or in a sunlit room, her deck cannot be read, and the player had nothing to turn. Every
game sold has a brightness setting for that reason.

## Decision

1. **Settings → Graphics has Brightness**, a slider of tenths from -10 to +10, 0 by default.
   Its ends are a stop either way (`BRIGHTNESS_MOST`): half and twice the light. It is said as
   "+3", with no decimal mark to translate.
2. **It is the meter's own compensation** (`applied::exposure`), not a curve over the finished
   frame: the picture keeps its film, its blacks and its whites, and the HUD is not touched.
3. **The limits and the night's hold move with it.** A night frame stands at its limit, so the
   compensation alone would have changed nothing there; the hold would have stopped back down
   what the player had just asked for.
4. **Read each frame from the settings**, so the picture follows the slider as it is dragged.
   At 0 the exposure is what it was to the bit, so the looks' baseline holds.
5. **Saved as `brightness`**, in stops, kept to the nearest tenth within the range.

## Consequences

- Seen on the GPU on one night frame from one seed: -4, -5 and -6 EV at -10, 0 and +10, the
  share of the frame left black 33 %, 21 % and 9 %. At +10 her lit panes clip further (3 % of
  the frame white against 0.2 %): the cost of asking for more than she was tuned to.
- The regions exposed apart (ADR 0096, 0097) still work from middle grey, so a lit room is
  lowered a little more as the frame brightens.
- A photo (ADR 0186) is taken as the player sees it, their brightness in.
- No screen but this one has shown it: whether a stop is enough on a dim panel is not known.
