# 0222 — The HUD keeps to the middle of a very wide screen

Status: accepted (2026-12-18)

Summary: The HUD keeps to the middle of a very wide screen: wider than 21:9, its corners are those of the middle 21:9 (`hud::area`), with no setting; what fills the screen still fills it

## Context

The HUD's parts stand in the screen's corners: the seats left and the room's name on the
left, the dials and the feed on the right. On a 32:9 screen that put them 1700 logical pixels
either side of where the player looks: stamina and warmth were read by turning the head. The
menus and plates are centred or of a fixed width and were already right there.

## Decision

1. On a screen wider than 21:9 the HUD's corners are those of its middle 21:9: `hud::area`
   narrows to the screen's height times 21/9, centred. At 21:9 and under, nothing changes.
2. No setting: the player with such a screen is not asked where the HUD should stand.
3. What fills the screen still fills it: the veil, the wedges at its edges, the frame
   counter in its corner.

## Consequences

- Checked by a test (16:9, 4:3 and 21:9 as before; 32:9 at 660 in from each edge) and on the
  GPU in a 2560 by 720 window beside a 1680 by 720 one: the HUD stands at the same places.
- Not checked: a real 32:9 or three-screen panel; whether a player there would rather choose.
