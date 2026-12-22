# 0336 — The dial shows the rules' angles, and a gauge its true share

Status: accepted (2026-12-22)

Summary: The HUD's brass made again, warm and dark-lipped; the dial's zones are the rules' angles (amber from `grip_angle_deg`, red from `stand_limit_deg`), a test holding the picture to them; the hull is its needle, the steep ring in the bezel's groove; a gauge is a sight glass whose fill is its true share, its quarters marked; six bonuses' icons redrawn to read at 14 px

Changes: revises 0174

## Context

The owner asked for all the art made in Blender to be made better; this is the HUD's (ADR 0174).
Looked at where the game draws it, a dial 70 to 84 px across and a gauge 15 to 18 px high:

- The brass came out olive, for it mirrored a cold grey room, and the dial's glass greyed the sky
  behind the hull.
- The dial's scale was 34 fine ticks, the red ones from 30 degrees on: no angle of our rules, where
  feet slip past 14 and nobody stands past 35. Nothing on the hull pointed at the scale, and the
  amber ring of a steep deck was drawn over it.
- A gauge's fill was never shorter than it was high, so the last tenth of a seat's stamina or
  breath all looked the same.
- At 14 px four of the bonuses' icons said little (brace kick, heavy hands, undertow, and a dumbbell
  that read as two dots), and the sprint's boot was cut off at its toe.

## Decision

1. **The brass mirrors a warm saloon** (`tools/models/hud.py`): a graded room, light high to the
   left, a dark lip round the bezel to part it from a bright sky. Enamel throws nothing back itself;
   the window is `glass.png`'s alone, and smaller.
2. **The dial's zones are the rules' angles**, read from `data/rules/brawl.json` as it is rendered:
   amber from `grip_angle_deg` to `stand_limit_deg`, red from there to 60 degrees. A test holds the
   picture to the rules, so a change to either angle asks for the dial to be rendered again. They are
   the plain rules', on dry deck: a bonus or water under foot moves a seat's own.
3. **The hull is the needle.** Its pictures carry two points on her waterline, just short of the
   scale; it is drawn at 0.78 of the face for them, no larger than she was. The steep ring lies in
   the bezel's groove and leaves the scale bare.
4. **A gauge is a sight glass between two caps**, its quarters marked, its fill the true share of the
   glass from cap to cap (`hud::gauge_glass`, held to the picture by a test), with a bright end. It
   is 20 units high, from 18.
5. **An icon is judged at 14 px.** Brace kick, heavy hands, undertow, strong arms, sprint and sure
   footing are redrawn; breath's smallest bubble is filled.

## Consequences

- Left as they were, for they read well: the keycap, ribbon, smoke, wedge, and the icons of anchor,
  heart, jump, finder, slide tackle, seats, stamina and warmth.
- Every look with a HUD in it changes at the dials and the gauges.
- `python tools/hud_art.py` still makes every picture again, from nothing but the scripts and the
  rules' file.
